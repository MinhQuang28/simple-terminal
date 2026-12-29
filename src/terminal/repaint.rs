use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener};
use eframe::egui;

use crate::tab_title::{WORKING_GLYPHS, is_working};
use crate::window_activity;

/// Output-driven repaints of the pane the user is typing in are capped at this rate; the PTY
/// reader already batches bytes, but a streaming program still wakes the UI far more often than
/// a display can show. 120 Hz matches ProMotion displays, where a 60 Hz cap showed every other
/// frame of a scrolling agent pane.
const FOCUSED_REPAINT_INTERVAL: Duration = Duration::from_micros(1_000_000 / 120);
/// Other panes on screen are watched less closely; each frame repaints the whole window, so they
/// settle for half the rate.
const VISIBLE_REPAINT_INTERVAL: Duration = Duration::from_micros(1_000_000 / 60);
/// While the user is in another app, every pane on screen: smooth enough at the side of the eye,
/// or as a thumbnail in Stage Manager, which macOS counts as on screen too.
const BACKGROUND_REPAINT_INTERVAL: Duration = Duration::from_micros(1_000_000 / 20);
/// Panes that aren't on screen only need their sidebar spinner and title refreshed now and then.
const HIDDEN_REPAINT_INTERVAL: Duration = Duration::from_secs(1);

/// How closely the user is watching a pane, which decides how eagerly its output repaints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Presence {
    Hidden = 0,
    Visible = 1,
    /// On screen with keyboard focus in a focused window.
    Focused = 2,
}

impl Presence {
    pub(super) fn load(cell: &AtomicU8) -> Self {
        match cell.load(Ordering::Relaxed) {
            0 => Self::Hidden,
            1 => Self::Visible,
            _ => Self::Focused,
        }
    }
}

/// Leading-and-trailing-edge repaint throttle shared by every session, so many busy panes
/// together still wake the window at most once per interval: the first wakeup repaints at
/// once, later ones within the interval schedule a single repaint at its end, so the final
/// update is never lost. Hidden panes share a separate, slower lane.
///
/// Each lane holds when it last repainted or, in the future, when it is due to.
#[derive(Default)]
pub struct RepaintGate {
    focused: Mutex<Option<Instant>>,
    visible: Mutex<Option<Instant>>,
    hidden: Mutex<Option<Instant>>,
}

impl RepaintGate {
    fn request(&self, ctx: &egui::Context, presence: Presence) {
        self.request_at(Instant::now(), ctx, presence, window_activity::is_active());
    }

    fn request_at(&self, now: Instant, ctx: &egui::Context, presence: Presence, active: bool) {
        let (lane, interval) = match presence {
            Presence::Hidden => (&self.hidden, HIDDEN_REPAINT_INTERVAL),
            _ if !active => (&self.visible, BACKGROUND_REPAINT_INTERVAL),
            Presence::Visible => (&self.visible, VISIBLE_REPAINT_INTERVAL),
            Presence::Focused => (&self.focused, FOCUSED_REPAINT_INTERVAL),
        };
        let Ok(mut last) = lane.lock() else { return };
        match *last {
            // A trailing repaint is already scheduled; it will show this output too.
            Some(at) if at > now => {}
            Some(at) if now - at < interval => {
                ctx.request_repaint_after(at + interval - now);
                *last = Some(at + interval);
            }
            // Nobody waits for the first letter, and egui draws twice for a repaint at once.
            Some(_) | None if !active => {
                ctx.request_repaint_after(interval);
                *last = Some(now + interval);
            }
            Some(_) | None => {
                *last = Some(now);
                ctx.request_repaint();
            }
        }
    }

    /// Notes that a frame starts now, whatever asked for it. It shows all output so far, and with
    /// it goes a repaint scheduled for later, as eframe keeps only the earliest: output from here
    /// on has to schedule its own, or it would stay unseen until something else draws.
    pub fn frame_started(&self) {
        self.frame_started_at(Instant::now());
    }

    fn frame_started_at(&self, now: Instant) {
        for lane in [&self.focused, &self.visible, &self.hidden] {
            if let Ok(mut last) = lane.lock()
                && last.is_some_and(|at| at > now)
            {
                *last = Some(now);
            }
        }
    }
}

/// Receives terminal events on the PTY thread and forwards them to the session.
#[derive(Clone)]
pub struct EventProxy {
    pub(super) tx: mpsc::Sender<Event>,
    pub(super) ctx: egui::Context,
    pub(super) repaint: Arc<RepaintGate>,
    pub(super) presence: Arc<AtomicU8>,
    /// The last title as it shows, so spinner frames alone don't repaint the window.
    pub(super) shown_title: Arc<Mutex<Option<String>>>,
}

impl EventProxy {
    /// Whether `title` would show differently from the last one: Claude Code steps a spinner
    /// glyph through its title several times a second, which changes neither the tab's text nor
    /// whether it reads as working.
    fn title_changed(&self, title: Option<&str>) -> bool {
        let shown = title.map(|t| {
            let working = if is_working(t) { "w" } else { "" };
            format!(
                "{working}{}",
                t.trim_start_matches(|c: char| WORKING_GLYPHS.contains(&c) || c.is_whitespace())
            )
        });
        let Ok(mut last) = self.shown_title.lock() else { return true };
        if *last == shown {
            return false;
        }
        *last = shown;
        true
    }
}

impl EventListener for EventProxy {
    fn send_event(&self, event: Event) {
        // Replies are written from the UI thread, and programs block on them (Claude Code probes
        // the terminal at startup), so queries skip the throttle; a hidden pane's lane would
        // otherwise hold each reply for up to a second.
        let query = matches!(event, Event::PtyWrite(_) | Event::ColorRequest(..));
        let quiet = match &event {
            Event::Title(title) => !self.title_changed(Some(title)),
            Event::ResetTitle => !self.title_changed(None),
            _ => false,
        };
        let _ = self.tx.send(event);
        if query {
            self.ctx.request_repaint();
        } else if !quiet {
            self.repaint.request(&self.ctx, Presence::load(&self.presence));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gate, and the repaints it asked of egui: how long after the asking each was due.
    fn gate() -> (RepaintGate, egui::Context, Arc<Mutex<Vec<Duration>>>) {
        let (ctx, asked) = (egui::Context::default(), Arc::<Mutex<Vec<Duration>>>::default());
        // Past the frames egui draws at its start.
        for _ in 0..3 {
            ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        }
        let log = asked.clone();
        ctx.set_request_repaint_callback(move |info| log.lock().unwrap().push(info.delay));
        (RepaintGate::default(), ctx, asked)
    }

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn output_in_the_background_waits_for_the_slower_rate() {
        let (gate, ctx, asked) = gate();
        let start = Instant::now();
        // The pane may still count as focused until it is drawn again.
        gate.request_at(start, &ctx, Presence::Focused, false);
        gate.request_at(start + 10 * MS, &ctx, Presence::Visible, false);
        assert_eq!(*asked.lock().unwrap(), [BACKGROUND_REPAINT_INTERVAL], "one frame shows both");
        let (gate, ctx, asked) = self::gate();
        gate.request_at(start, &ctx, Presence::Focused, true);
        assert_eq!(*asked.lock().unwrap(), [Duration::ZERO], "in front it shows at once");
    }

    #[test]
    fn output_after_a_frame_that_came_early_is_still_shown() {
        let (gate, ctx, asked) = gate();
        let start = Instant::now();
        gate.request_at(start, &ctx, Presence::Visible, false);
        // Something else, such as the pointer, draws a frame before the scheduled one.
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        gate.frame_started_at(start + 20 * MS);
        gate.request_at(start + 30 * MS, &ctx, Presence::Visible, false);
        assert_eq!(asked.lock().unwrap().last(), Some(&(40 * MS)), "50 ms after that frame");
        assert_eq!(asked.lock().unwrap().len(), 2);
    }

    #[test]
    fn spinner_frames_in_the_title_are_not_a_change() {
        let (tx, _rx) = mpsc::channel();
        let proxy = EventProxy {
            tx,
            ctx: egui::Context::default(),
            repaint: Arc::default(),
            presence: Arc::default(),
            shown_title: Arc::default(),
        };
        assert!(proxy.title_changed(Some("◐ Fix login")));
        assert!(!proxy.title_changed(Some("◑ Fix login")), "only the spinner glyph stepped");
        assert!(proxy.title_changed(Some("✳ Fix login")), "working → idle shows differently");
        assert!(proxy.title_changed(Some("✳ Fix logout")));
        assert!(proxy.title_changed(None));
        assert!(!proxy.title_changed(None));
    }
}

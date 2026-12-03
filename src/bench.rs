//! Drawing counters for comparing builds. With `REPODECK_BENCH=<file>` set, a thread appends one
//! JSON line per second to that file: window frames, terminal paints, terminal rows laid out
//! (rather than replayed from the cache), the time `ui` took (layout and painting commands,
//! before eframe tessellates and presents) and the time `logic` took (pane bookkeeping). Run the same workload against each build and compare.
//! Without the variable every counter call is a relaxed load of a flag.

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static ENABLED: AtomicBool = AtomicBool::new(false);
static FRAMES: AtomicU64 = AtomicU64::new(0);
static PAINTS: AtomicU64 = AtomicU64::new(0);
static ROWS: AtomicU64 = AtomicU64::new(0);
static UI_MICROS: AtomicU64 = AtomicU64::new(0);
static UI_MICROS_MAX: AtomicU64 = AtomicU64::new(0);
static LOGIC_MICROS: AtomicU64 = AtomicU64::new(0);
static LOGIC_MICROS_MAX: AtomicU64 = AtomicU64::new(0);
static LOGIC_PASSES: AtomicU64 = AtomicU64::new(0);

/// Why frames were drawn: "file:line" of the repaint request, and how often, this second.
fn causes() -> &'static Mutex<HashMap<String, u64>> {
    static CAUSES: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();
    CAUSES.get_or_init(Default::default)
}

/// Starts the reporter when `REPODECK_BENCH` names a file.
pub fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    let Some(path) = std::env::var_os("REPODECK_BENCH") else { return };
    STARTED.get_or_init(|| {
        ENABLED.store(true, Ordering::Relaxed);
        let spawned = std::thread::Builder::new().name("bench".into()).spawn(move || report(path.into()));
        if let Err(err) = spawned {
            log::error!("Failed to start the bench reporter: {err}");
        }
    });
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Records one window frame whose `ui` began at `started`, and what asked for it.
pub fn frame(started: Instant, ctx: &eframe::egui::Context) {
    if !enabled() {
        return;
    }
    if let Ok(mut causes) = causes().lock() {
        for cause in ctx.repaint_causes() {
            let file = cause.file.rsplit('/').next().unwrap_or(cause.file);
            *causes.entry(format!("{file}:{} {}", cause.line, cause.reason)).or_default() += 1;
        }
    }
    let micros = started.elapsed().as_micros() as u64;
    FRAMES.fetch_add(1, Ordering::Relaxed);
    UI_MICROS.fetch_add(micros, Ordering::Relaxed);
    UI_MICROS_MAX.fetch_max(micros, Ordering::Relaxed);
}

/// Records one `logic` pass (pane bookkeeping, every frame and also while the window is hidden)
/// that began at `started`.
pub fn logic(started: Instant) {
    if !enabled() {
        return;
    }
    let micros = started.elapsed().as_micros() as u64;
    LOGIC_PASSES.fetch_add(1, Ordering::Relaxed);
    LOGIC_MICROS.fetch_add(micros, Ordering::Relaxed);
    LOGIC_MICROS_MAX.fetch_max(micros, Ordering::Relaxed);
}

/// Records one terminal paint that laid out `rows` rows.
pub fn paint(rows: usize) {
    if enabled() {
        PAINTS.fetch_add(1, Ordering::Relaxed);
        ROWS.fetch_add(rows as u64, Ordering::Relaxed);
    }
}

fn report(path: std::path::PathBuf) {
    let mut file = match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        Ok(file) => file,
        Err(err) => {
            log::error!("Bench output {}: {err}", path.display());
            return;
        }
    };
    let start = Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let frames = FRAMES.swap(0, Ordering::Relaxed);
        let micros = UI_MICROS.swap(0, Ordering::Relaxed);
        let passes = LOGIC_PASSES.swap(0, Ordering::Relaxed);
        let logic = LOGIC_MICROS.swap(0, Ordering::Relaxed);
        let line = serde_json::json!({
            "t": start.elapsed().as_secs(),
            "frames": frames,
            "terminal_paints": PAINTS.swap(0, Ordering::Relaxed),
            "rows_laid_out": ROWS.swap(0, Ordering::Relaxed),
            "ui_us_avg": micros.checked_div(frames).unwrap_or(0),
            "ui_us_max": UI_MICROS_MAX.swap(0, Ordering::Relaxed),
            "logic_passes": passes,
            "logic_us_avg": logic.checked_div(passes).unwrap_or(0),
            "logic_us_max": LOGIC_MICROS_MAX.swap(0, Ordering::Relaxed),
            "repaint_causes": top_causes(),
        });
        if writeln!(file, "{line}").is_err() {
            return;
        }
    }
}

/// The five most frequent repaint causes since the last report, then forgets them.
fn top_causes() -> Vec<(String, u64)> {
    let Ok(mut causes) = causes().lock() else { return Vec::new() };
    let mut top: Vec<(String, u64)> = causes.drain().collect();
    top.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    top.truncate(5);
    top
}

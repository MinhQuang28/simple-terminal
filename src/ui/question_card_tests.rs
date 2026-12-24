use eframe::egui::epaint::Shape;
use eframe::egui::{Event, FontDefinitions, FontFamily, PointerButton, Pos2, RawInput, Rect, pos2};

use super::*;
use crate::agent_question::Push;
use crate::font_catalog::UI_MEDIUM_FAMILY;

fn asks(asked_at: u64, question: &str) -> Waiting {
    let push = Push {
        branch: "feature/bundle-v2-rounding".into(),
        named: "Có, commit push feature/bundle-v2-rounding".into(),
        short: "Có, commit push".into(),
    };
    Waiting {
        pane: Uuid::from_u128(asked_at.into()),
        repo: "shop".into(),
        session: "Fix rounding".into(),
        question: question.into(),
        asked_at,
        replies: Some(Replies { yes: "Có", push: Some(push) }),
    }
}

/// A sidebar with nothing in it but the card.
struct Sidebar {
    ctx: Context,
    width: f32,
}

impl Sidebar {
    fn new(width: f32) -> Self {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        let regular = fonts.families[&FontFamily::Proportional].clone();
        fonts.families.insert(FontFamily::Name(UI_MEDIUM_FAMILY.into()), regular);
        ctx.set_fonts(fonts);
        // Nothing waits at first, as in the app, so the card slides in.
        let sidebar = Self { ctx, width };
        sidebar.frame(0.0, &[], vec![]);
        sidebar
    }

    /// One frame at `time`: what was clicked, and every text drawn with its middle.
    fn frame(
        &self,
        time: f64,
        waiting: &[Waiting],
        events: Vec<Event>,
    ) -> (Vec<Action>, Vec<(String, Pos2)>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(self.width, 600.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut actions = Vec::new();
        let mut output = self.ctx.run_ui(input, |ui| show(ui, waiting, &mut actions));
        output.textures_delta.clear();
        let texts = output.shapes.iter().filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((text.galley.text().to_string(), text.visual_bounding_rect().center())),
            _ => None,
        });
        (actions, texts.collect())
    }

    /// Lets the card slide in, then clicks the text `label` at `time`.
    fn click(&self, time: f64, waiting: &[Waiting], label: &str) -> Vec<Action> {
        let texts = self.frame(time, waiting, vec![]).1;
        let at =
            texts.iter().find(|(text, _)| text == label).unwrap_or_else(|| panic!("no {label}: {texts:?}")).1;
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(time, waiting, vec![Event::PointerMoved(at)]);
        let mut actions = self.frame(time, waiting, vec![button(true)]).0;
        actions.extend(self.frame(time, waiting, vec![button(false)]).0);
        actions
    }

    fn settle(&self, from: f64, waiting: &[Waiting]) -> Vec<String> {
        for step in 0..=10 {
            self.frame(from + SETTLE * f64::from(step) / 10.0, waiting, vec![]);
        }
        self.frame(from + SETTLE + 0.1, waiting, vec![]).1.into_iter().map(|(text, _)| text).collect()
    }
}

#[test]
fn a_reply_is_sent_only_once_the_question_has_been_up_for_a_moment() {
    let sidebar = Sidebar::new(260.0);
    let waiting = [asks(100, "Bạn có muốn tôi commit không?")];
    for time in [1.0, 1.1, 1.2, 1.3] {
        sidebar.frame(time, &waiting, vec![]);
    }
    assert!(sidebar.click(1.4, &waiting, "Có").is_empty(), "aimed at what was there before");
    assert_eq!(yes_on_offer(&sidebar.ctx), None);

    let actions = sidebar.click(3.0, &waiting, "Có");
    let [Action::ReplyToAgent { pane, asked_at: 100, text }] = &actions[..] else { panic!("no reply") };
    assert_eq!((*pane, text.as_str()), (waiting[0].pane, "Có"));
    assert_eq!(yes_on_offer(&sidebar.ctx), Some((waiting[0].pane, 100, "Có")));

    assert!(matches!(sidebar.click(3.1, &waiting, "Open")[..], [Action::GoToPane(_)]));
    assert!(matches!(sidebar.click(3.2, &waiting, "×")[..], [Action::DismissQuestion(_)]));
    sidebar.settle(4.0, &[]);
    assert_eq!(yes_on_offer(&sidebar.ctx), None, "answered, so nothing to say yes to");
}

#[test]
fn a_question_that_does_not_fit_only_opens() {
    let sidebar = Sidebar::new(260.0);
    let long = "Một đoạn rất dài về nhiều việc khác nhau. ".repeat(12);
    let waiting = [asks(100, &format!("{long}Bạn có muốn làm hết không?"))];
    let texts = sidebar.settle(1.0, &waiting);
    assert!(texts.iter().any(|t| t == "Open"));
    assert!(texts.iter().any(|t| t == "… Bạn có muốn làm hết không?"), "what it comes down to: {texts:?}");
    assert!(!texts.iter().any(|t| t.starts_with("Có")), "{texts:?}");
    assert_eq!(yes_on_offer(&sidebar.ctx), None);
}

#[test]
fn the_branch_is_named_where_it_fits() {
    let waiting = [asks(100, "Bạn có muốn tôi làm tiếp không?")];
    let push = |width: f32| {
        let texts = Sidebar::new(width).settle(1.0, &waiting);
        texts.into_iter().find(|t| t.starts_with("Có, ")).unwrap()
    };
    assert_eq!(push(260.0), "Có, commit push");
    assert_eq!(push(600.0), "Có, commit push feature/bundle-v2-rounding");
}

#[test]
fn the_question_on_screen_stays_until_it_is_dealt_with() {
    let sidebar = Sidebar::new(260.0);
    let (older, newer) = (asks(100, "Older không?"), asks(200, "Newer không?"));
    assert!(sidebar.settle(1.0, std::slice::from_ref(&newer)).contains(&"Newer không?".into()));
    let texts = sidebar.settle(2.0, &[older.clone(), newer]);
    assert!(texts.contains(&"Newer không?".into()), "nothing changes under the pointer: {texts:?}");
    assert!(texts.contains(&"+1".into()));

    sidebar.frame(3.0, std::slice::from_ref(&older), vec![]);
    assert_eq!(yes_on_offer(&sidebar.ctx), None, "the next one has to settle as well");
    assert!(sidebar.settle(3.0, &[older]).contains(&"Older không?".into()));
}

#[test]
fn a_question_can_be_left_for_later() {
    let sidebar = Sidebar::new(260.0);
    let waiting = [asks(100, "First không?"), asks(200, "Second không?")];
    let shows = |time: f64, text: &str| {
        let texts = sidebar.settle(time, &waiting);
        assert!(texts.iter().any(|t| t == text), "{text}: {texts:?}");
    };
    shows(1.0, "First không?");
    assert!(sidebar.click(2.0, &waiting, "+1").is_empty(), "nothing is answered or put away");
    assert_eq!(yes_on_offer(&sidebar.ctx), None);
    shows(2.0, "Second không?");
    sidebar.click(3.0, &waiting, "+1");
    shows(3.0, "First không?");
}

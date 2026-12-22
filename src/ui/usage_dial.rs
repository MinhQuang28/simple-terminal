//! The dial and the bars of the usage card. Both fill to the share left and carry a mark where an
//! even pace would have it now.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2,
    vec2,
};

use super::design::{self, TEXT_BODY, TEXT_SECONDARY, medium, space};
use super::widgets::muted;

const RADIUS: f32 = 88.0;
const STROKE: f32 = 9.0;
/// The dial opens downwards: it runs from lower left, over the top, to lower right.
const START: f32 = 160.0;
const SWEEP: f32 = 220.0;
/// Half the gap in the dial around its mark, as a share of the sweep.
const DIAL_GAP: f32 = 0.009;
const NUMBER: f32 = 44.0;
/// How far letters reach below the baseline, as a share of the text size.
const DESCENT: f32 = 0.21;
const BAR_HEIGHT: f32 = 4.0;
/// Half the gap in a bar around its mark.
const BAR_GAP: f32 = 2.5;
const ROW_HEIGHT: f32 = 68.0;
/// How far a row's fill reaches past its text, which lines up with the rest of the card.
const ROW_BLEED: f32 = space::S;
const EASE: f32 = 0.25;

/// What the dial or a bar shows.
pub struct Reading {
    /// In percent.
    pub left: f64,
    pub color: Color32,
    /// What an even pace would leave, in percent.
    pub expected: Option<f64>,
}

/// A row's texts: the limit's name and what it covers, then the note under the bar at each end.
pub struct RowText {
    pub name: String,
    pub scope: Option<String>,
    pub note: String,
    pub note_end: String,
}

fn on_dial(center: Pos2, radius: f32, share: f32) -> Pos2 {
    let angle = (START + SWEEP * share).to_radians();
    center + radius * vec2(angle.cos(), angle.sin())
}

/// `reading` as an arc with the number and `caption` in its middle.
pub fn dial(ui: &mut Ui, reading: &Reading, caption: &str) {
    // Its ends hang below the center by the sine of what the sweep exceeds a half turn.
    let drop = RADIUS * ((SWEEP - 180.0) / 2.0).to_radians().sin();
    let height = RADIUS + drop + STROKE;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let center = pos2(rect.center().x, rect.top() + RADIUS + STROKE / 2.0);
    let ease = |name: &str, value: f64| {
        ui.ctx().animate_value_with_time(ui.scope_id().with(name), (value / 100.0) as f32, EASE)
    };
    let share = ease("dial-left", reading.left);
    let mark = reading.expected.map(|expected| ease("dial-mark", expected));
    let painter = ui.painter();
    let arc = |to: f32, color: Color32| {
        let spans = match mark {
            Some(mark) => [(0.0, to.min(mark - DIAL_GAP)), (mark + DIAL_GAP, to)],
            None => [(0.0, to), (1.0, 0.0)],
        };
        for (from, to) in spans.into_iter().filter(|(from, to)| to > from) {
            let steps = (64.0 * (to - from)).ceil().max(1.0) as usize;
            let point = |i: usize| on_dial(center, RADIUS, from + (to - from) * i as f32 / steps as f32);
            painter.add(Shape::line((0..=steps).map(point).collect(), Stroke::new(STROKE, color)));
        }
        // A line's ends are square, so a dot at each end rounds them; those at the mark stay cut.
        let cut = |at: f32| mark.is_some_and(|mark| (at - mark).abs() < 3.0 * DIAL_GAP);
        for at in [0.0, to].into_iter().filter(|at| !cut(*at)) {
            painter.circle_filled(on_dial(center, RADIUS, at), STROKE / 2.0, color);
        }
    };
    // Opaque, or the dots at the ends would show darker through the line.
    let visuals = ui.visuals();
    arc(1.0, visuals.window_fill.lerp_to_gamma(visuals.text_color(), 0.14));
    if share > 0.0 {
        arc(share, reading.color);
    }
    if let Some(mark) = mark {
        let reach = STROKE / 2.0 + 1.0;
        let ends = [on_dial(center, RADIUS - reach, mark), on_dial(center, RADIUS + reach, mark)];
        painter.line_segment(ends, Stroke::new(1.0, muted(ui)));
    }

    let (ink, faint) = (visuals.strong_text_color(), muted(ui));
    let number = painter.layout_no_wrap(format!("{:.0}", reading.left), medium(NUMBER), ink);
    let sign = painter.layout_no_wrap("%".into(), medium(NUMBER / 2.0), faint);
    let at = center - vec2((number.size().x + sign.size().x) / 2.0, number.size().y * 0.62);
    // Both stand on one baseline, which lies above the bottom of the text by its descent.
    let rise = DESCENT * NUMBER / 2.0;
    let sign_at = at + vec2(number.size().x + 2.0, number.size().y - sign.size().y - rise);
    painter.galley(at, number, ink);
    painter.galley(sign_at, sign, faint);
    let font = FontId::proportional(TEXT_SECONDARY);
    painter.text(center + vec2(0.0, drop - 2.0), Align2::CENTER_CENTER, caption, font, muted(ui));
}

/// `verdict` in the reading's color and `outlook` beside it, centered.
pub fn verdict(ui: &mut Ui, color: Color32, (verdict, outlook): (&str, &str)) {
    let mut line = LayoutJob::default();
    line.append(verdict, 0.0, TextFormat::simple(medium(TEXT_BODY), color));
    line.append(outlook, space::S, TextFormat::simple(FontId::proportional(TEXT_BODY), muted(ui)));
    let line = ui.painter().layout_job(line);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), line.size().y), Sense::hover());
    ui.painter().galley(rect.center() - line.size() / 2.0, line, color);
}

/// A limit: its name and share left, a bar, and the notes. With `selected` it can be picked, and
/// is filled while it is.
pub fn row(ui: &mut Ui, reading: &Reading, text: &RowText, selected: Option<bool>) -> Response {
    let sense = if selected.is_some() { Sense::click() } else { Sense::hover() };
    let (rect, mut response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), sense);
    if selected.is_some() {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    let fill = match selected {
        Some(true) => reading.color.gamma_multiply(0.12),
        Some(false) if response.hovered() => ui.visuals().widgets.hovered.weak_bg_fill,
        _ => Color32::TRANSPARENT,
    };
    let painter = ui.painter();
    let radius = CornerRadius::same(design::RADIUS_ROW + 2);
    painter.rect_filled(rect.expand2(vec2(ROW_BLEED, 0.0)), radius, fill);

    let (ink, strong) = (muted(ui), ui.visuals().strong_text_color());
    let body = |text: &str, color| painter.layout_no_wrap(text.into(), FontId::proportional(TEXT_BODY), color);
    let y = rect.top() + 18.0;
    let name = painter.layout_no_wrap(text.name.clone(), medium(TEXT_BODY), strong);
    let scope_x = rect.left() + name.size().x + space::S;
    painter.galley(pos2(rect.left(), y - name.size().y / 2.0), name, strong);
    if let Some(scope) = &text.scope {
        let scope = body(scope, ink);
        painter.galley(pos2(scope_x, y - scope.size().y / 2.0), scope, ink);
    }
    let amount = format!("{:.0}% left", reading.left);
    painter.text(pos2(rect.right(), y), Align2::RIGHT_CENTER, amount, medium(TEXT_BODY), strong);

    let bar = Rect::from_center_size(pos2(rect.center().x, rect.top() + 34.0), vec2(rect.width(), BAR_HEIGHT));
    paint_bar(ui, bar, reading);

    let y = rect.top() + 51.0;
    let font = FontId::proportional(TEXT_SECONDARY);
    painter.text(pos2(rect.left(), y), Align2::LEFT_CENTER, &text.note, font.clone(), ink);
    painter.text(pos2(rect.right(), y), Align2::RIGHT_CENTER, &text.note_end, font, ink);
    response
}

fn paint_bar(ui: &Ui, bar: Rect, reading: &Reading) {
    let at = |percent: f64| bar.left() + bar.width() * (percent / 100.0) as f32;
    let mark = reading.expected.map(at);
    let track = ui.visuals().text_color().gamma_multiply(0.12);
    // Cut in two at the mark, so it stands in a gap whatever is behind the bar.
    let clips = match mark {
        Some(x) => [bar.with_max_x(x - BAR_GAP), bar.with_min_x(x + BAR_GAP)],
        None => [bar, Rect::NOTHING],
    };
    for clip in clips.into_iter().filter(|clip| clip.is_positive()) {
        let painter = ui.painter().with_clip_rect(clip.intersect(ui.clip_rect()));
        painter.rect_filled(bar, CornerRadius::same(2), track);
        if reading.left > 0.0 {
            painter.rect_filled(bar.with_max_x(at(reading.left)), CornerRadius::same(2), reading.color);
        }
    }
    if let Some(x) = mark {
        ui.painter().vline(x, bar.expand(2.5).y_range(), Stroke::new(1.0, muted(ui)));
    }
}

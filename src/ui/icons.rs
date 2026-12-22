//! Lucide icons (assets/icons/lucide, ISC) for the menus and, standing in for the SF Symbols Git
//! Plus draws, the Git view, tinted to any colour; and Git Plus's `IconButton`: a 22-point square
//! that lights up under the pointer.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use eframe::egui::load::TexturePoll;
use eframe::egui::{Color32, Image, Rect, Response, Sense, Ui, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Plus,
    Minus,
    ChevronDown,
    ChevronUp,
    Close,
    Tag,
    UserPlus,
    Fetch,
    Pull,
    Push,
    Clean,
    Error,
    EyeOff,
    Settings,
    CloudOff,
    Diverged,
    Folder,
    More,
    Search,
    Copy,
    Branch,
    Merge,
    Cloud,
    Check,
    Rename,
    Terminal,
    Agent,
    BranchPlus,
    Worktree,
    Wrench,
    SplitRight,
    SplitDown,
    PullRequest,
    NewPullRequest,
    Launch,
    Shield,
    FolderOpen,
    Trash,
    FolderPlus,
    Pin,
    Unpin,
    Eye,
    Queue,
    Brief,
    Layout,
    MoveTo,
    Settle,
    Unsettle,
    Zoom,
    Paste,
    SelectAll,
    Eraser,
    Restart,
    File,
    External,
    Compare,
    Fix,
    Undo,
    CherryPick,
    Diff,
    Play,
    Palette,
    Type,
    Keyboard,
    Bell,
    Edit,
    Attach,
}

impl Icon {
    fn source(self) -> (&'static str, &'static [u8]) {
        macro_rules! svg {
            ($name:literal) => {
                ($name, include_bytes!(concat!("../../assets/icons/lucide/", $name, ".svg")))
            };
        }
        match self {
            Self::Plus => svg!("circle-plus"),
            Self::Minus => svg!("circle-minus"),
            Self::ChevronDown => svg!("chevron-down"),
            Self::ChevronUp => svg!("chevron-up"),
            Self::Close => svg!("x"),
            Self::Tag => svg!("tag"),
            Self::UserPlus => svg!("user-plus"),
            Self::Fetch => svg!("refresh-cw"),
            Self::Pull => svg!("circle-arrow-down"),
            Self::Push => svg!("circle-arrow-up"),
            Self::Clean => svg!("badge-check"),
            Self::Error => svg!("octagon-x"),
            Self::EyeOff => svg!("eye-off"),
            Self::Settings => svg!("settings"),
            Self::CloudOff => svg!("cloud-off"),
            Self::Diverged => svg!("arrow-up-down"),
            Self::Folder => svg!("folder"),
            Self::More => svg!("ellipsis"),
            Self::Search => svg!("search"),
            Self::Copy => svg!("copy"),
            Self::Branch => svg!("split"),
            Self::Merge => svg!("git-merge"),
            Self::Cloud => svg!("cloud"),
            Self::Check => svg!("check"),
            Self::Rename => svg!("pencil"),
            Self::Terminal => svg!("square-terminal"),
            Self::Agent => svg!("bot"),
            Self::BranchPlus => svg!("git-branch-plus"),
            Self::Worktree => svg!("folder-git-2"),
            Self::Wrench => svg!("wrench"),
            Self::SplitRight => svg!("columns-2"),
            Self::SplitDown => svg!("rows-2"),
            Self::PullRequest => svg!("git-pull-request"),
            Self::NewPullRequest => svg!("git-pull-request-create-arrow"),
            Self::Launch => svg!("rocket"),
            Self::Shield => svg!("shield-check"),
            Self::FolderOpen => svg!("folder-open"),
            Self::Trash => svg!("trash"),
            Self::FolderPlus => svg!("folder-plus"),
            Self::Pin => svg!("pin"),
            Self::Unpin => svg!("pin-off"),
            Self::Eye => svg!("eye"),
            Self::Queue => svg!("list-plus"),
            Self::Brief => svg!("clipboard-list"),
            Self::Layout => svg!("layout-template"),
            Self::MoveTo => svg!("folder-input"),
            Self::Settle => svg!("archive"),
            Self::Unsettle => svg!("archive-arrow-up"),
            Self::Zoom => svg!("maximize-2"),
            Self::Paste => svg!("clipboard-paste"),
            Self::SelectAll => svg!("square-dashed-text"),
            Self::Eraser => svg!("eraser"),
            Self::Restart => svg!("rotate-cw"),
            Self::File => svg!("file"),
            Self::External => svg!("external-link"),
            Self::Compare => svg!("scale"),
            Self::Fix => svg!("hammer"),
            Self::Undo => svg!("undo-2"),
            Self::CherryPick => svg!("cherry"),
            Self::Diff => svg!("file-diff"),
            Self::Play => svg!("play"),
            Self::Palette => svg!("palette"),
            Self::Type => svg!("type"),
            Self::Keyboard => svg!("keyboard"),
            Self::Bell => svg!("bell"),
            Self::Edit => svg!("square-pen"),
            Self::Attach => svg!("paperclip"),
        }
    }
}

/// Paints `icon` filling `rect`, in `color`. Strokes are drawn white and tinted, so one texture
/// serves every colour.
pub fn paint(ui: &Ui, rect: Rect, icon: Icon, color: Color32) {
    let (name, white) = prepared(icon);
    let image = Image::from_bytes(format!("bytes://lucide/{name}.svg"), white);
    let size = rect.size() * ui.pixels_per_point();
    let Ok(TexturePoll::Ready { texture }) = image.load_for_size(ui.ctx(), size) else { return };
    ui.painter().image(texture.id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
}

/// `icon` as a white image `size` points square, to tint and put in a widget.
pub fn image(icon: Icon, size: f32) -> Image<'static> {
    let (name, white) = prepared(icon);
    Image::from_bytes(format!("bytes://lucide/{name}.svg"), white).fit_to_exact_size(vec2(size, size))
}

/// The icon's SVG with white, slightly thinner strokes; made once per icon.
fn prepared(icon: Icon) -> (&'static str, &'static [u8]) {
    static PREPARED: OnceLock<Mutex<HashMap<&'static str, &'static [u8]>>> = OnceLock::new();
    let (name, svg) = icon.source();
    let mut cache = PREPARED.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    let bytes = *cache.entry(name).or_insert_with(|| {
        let text = String::from_utf8_lossy(svg).replace("currentColor", "#ffffff");
        Box::leak(text.replace("stroke-width=\"2\"", "stroke-width=\"1.8\"").into_bytes().into_boxed_slice())
    });
    (name, bytes)
}

/// [`paint`] turned by `angle` radians about its centre, for a spinning icon.
pub fn paint_rotated(ui: &Ui, rect: Rect, icon: Icon, color: Color32, angle: f32) {
    let (name, white) = prepared(icon);
    Image::from_bytes(format!("bytes://lucide/{name}.svg"), white)
        .tint(color)
        .rotate(angle, vec2(0.5, 0.5))
        .paint_at(ui, rect);
}

/// Allocates `size` and paints `icon` centred in it.
pub fn show(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint(ui, rect, icon, color);
    response
}

/// Git Plus's `IconButton`: secondary-coloured icon in a 22-point square, a faint fill on hover.
pub fn button(ui: &mut Ui, icon: Icon, help: &str) -> Response {
    tinted_button(ui, icon, help, super::git_view::colors::secondary(ui), 1.0)
}

/// [`button`] in `color`, at `opacity` until hovered (Git Plus dims stage buttons that way).
pub fn tinted_button(ui: &mut Ui, icon: Icon, help: &str, color: Color32, opacity: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    let hovered = response.hovered();
    if hovered {
        ui.painter().rect_filled(rect, 5.0, super::git_view::colors::bar_hover(ui));
    }
    let tint = if hovered { color } else { color.gamma_multiply(opacity) };
    paint(ui, Rect::from_center_size(rect.center(), vec2(14.0, 14.0)), icon, tint);
    response.on_hover_text(help)
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Context, RawInput, Vec2};

    use super::*;

    #[test]
    fn every_icon_loads() {
        let ctx = Context::default();
        egui_extras::install_image_loaders(&ctx);
        ctx.begin_pass(RawInput::default());
        let all = [
            Icon::Plus,
            Icon::Minus,
            Icon::ChevronDown,
            Icon::ChevronUp,
            Icon::Close,
            Icon::Tag,
            Icon::UserPlus,
            Icon::Fetch,
            Icon::Pull,
            Icon::Push,
            Icon::Clean,
            Icon::Error,
            Icon::EyeOff,
            Icon::Settings,
            Icon::CloudOff,
            Icon::Diverged,
            Icon::Folder,
            Icon::More,
            Icon::Search,
            Icon::Copy,
            Icon::Branch,
            Icon::Merge,
            Icon::Cloud,
            Icon::Check,
            Icon::Rename,
            Icon::Terminal,
            Icon::Agent,
            Icon::BranchPlus,
            Icon::Worktree,
            Icon::Wrench,
            Icon::SplitRight,
            Icon::SplitDown,
            Icon::PullRequest,
            Icon::NewPullRequest,
            Icon::Launch,
            Icon::Shield,
            Icon::FolderOpen,
            Icon::Trash,
            Icon::FolderPlus,
            Icon::Pin,
            Icon::Unpin,
            Icon::Eye,
            Icon::Queue,
            Icon::Brief,
            Icon::Layout,
            Icon::MoveTo,
            Icon::Settle,
            Icon::Unsettle,
            Icon::Zoom,
            Icon::Paste,
            Icon::SelectAll,
            Icon::Eraser,
            Icon::Restart,
            Icon::File,
            Icon::External,
            Icon::Compare,
            Icon::Fix,
            Icon::Undo,
            Icon::CherryPick,
            Icon::Diff,
            Icon::Play,
            Icon::Palette,
            Icon::Type,
            Icon::Keyboard,
            Icon::Bell,
            Icon::Edit,
            Icon::Attach,
        ];
        for icon in all {
            let (name, svg) = icon.source();
            let image = Image::from_bytes(format!("bytes://lucide-test/{name}.svg"), svg);
            let ready = matches!(image.load_for_size(&ctx, Vec2::splat(14.0)), Ok(TexturePoll::Ready { .. }));
            assert!(ready, "{name}");
        }
        ctx.end_pass().textures_delta.clear();
    }
}

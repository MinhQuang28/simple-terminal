//! What the settings pages hold, noted down as they draw themselves: the sections of the page on
//! screen for the navigation, and every row for the search, which so never lists what isn't there.

use eframe::egui::{Align, Context, Id, Ui};

use super::Page;

/// A section of a page, or a row in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub page: Page,
    pub section: String,
    pub title: Option<String>,
}

#[derive(Clone, Default)]
struct Notes {
    page: Page,
    section: String,
    entries: Vec<Entry>,
    /// Sections of the page on screen, as of the last frame.
    sections: Vec<String>,
    /// What to scroll to once it is drawn.
    target: Option<Entry>,
}

fn notes<R>(ctx: &Context, change: impl FnOnce(&mut Notes) -> R) -> R {
    ctx.data_mut(|d| change(d.get_temp_mut_or_default(Id::unique("settings-index"))))
}

/// Notes what `draw` shows of `page`.
pub fn collect(ui: &mut Ui, page: Page, draw: impl FnOnce(&mut Ui)) -> Vec<Entry> {
    let ctx = ui.ctx().clone();
    notes(&ctx, |n| (n.page, n.entries) = (page, Vec::new()));
    draw(ui);
    notes(&ctx, |n| std::mem::take(&mut n.entries))
}

/// Draws the page on screen with `draw`, scrolling to what [`go_to`] asked for.
pub fn on_screen(ui: &mut Ui, page: Page, draw: impl FnOnce(&mut Ui)) {
    let entries = collect(ui, page, draw);
    let sections = entries.into_iter().filter(|e| e.title.is_none()).map(|e| e.section).collect();
    let changed = notes(ui.ctx(), |n| {
        // Gone from the page meanwhile, a target mustn't scroll it later.
        n.target = None;
        std::mem::replace(&mut n.sections, sections) != n.sections
    });
    if changed {
        ui.ctx().request_repaint();
    }
}

/// The sections of the page on screen.
pub fn sections(ctx: &Context) -> Vec<String> {
    notes(ctx, |n| n.sections.clone())
}

/// Scrolls to `entry` when its page draws it.
pub fn go_to(ctx: &Context, entry: Entry) {
    notes(ctx, |n| n.target = Some(entry));
}

/// The title of the row about to be scrolled to.
pub fn wanted(ctx: &Context) -> Option<String> {
    notes(ctx, |n| n.target.as_ref()?.title.clone())
}

/// A section starts at the cursor.
pub fn section(ui: &Ui, name: &str) {
    notes(ui.ctx(), |n| n.section = name.into());
    note(ui, None, Align::TOP);
}

/// A row starts at the cursor.
pub fn row(ui: &Ui, title: &str) {
    note(ui, Some(title.into()), Align::Center);
}

fn note(ui: &Ui, title: Option<String>, align: Align) {
    let wanted = notes(ui.ctx(), |n| {
        let entry = Entry { page: n.page, section: n.section.clone(), title };
        let wanted = n.target.as_ref() == Some(&entry);
        n.entries.push(entry);
        wanted
    });
    if wanted {
        ui.scroll_to_cursor(Some(align));
    }
}

/// The rows of `entries` that hold every word of `query`, those with it in their title first.
pub fn search<'a>(entries: &'a [Entry], query: &str) -> Vec<&'a Entry> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let has = |text: &str| words.iter().all(|word| text.contains(word));
    let title = |e: &Entry| e.title.as_deref().unwrap_or(&e.section).to_lowercase();
    let mut found: Vec<&Entry> = entries
        .iter()
        .filter(|e| has(&format!("{} {} {}", title(e), e.section, e.page.title()).to_lowercase()))
        .collect();
    found.sort_by_key(|e| (!has(&title(e)), e.title.is_none()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(page: Page, section: &str, title: &str) -> Entry {
        let title = (!title.is_empty()).then(|| title.to_string());
        Entry { page, section: section.into(), title }
    }

    #[test]
    fn searching_finds_rows_by_title_section_or_page() {
        let entries = [
            entry(Page::Terminal, "Cursor", ""),
            entry(Page::Terminal, "Cursor", "Blinking"),
            entry(Page::Appearance, "Colors", "Cursor"),
            entry(Page::Git, "Default commit message", "Summary"),
        ];
        let titles = |query: &str| -> Vec<(Page, Option<String>)> {
            search(&entries, query).into_iter().map(|e| (e.page, e.title.clone())).collect()
        };
        assert_eq!(titles("CURSOR")[0], (Page::Appearance, Some("Cursor".into())));
        assert_eq!(titles("cursor").len(), 3);
        assert_eq!(titles("git summ"), [(Page::Git, Some("Summary".into()))]);
        assert!(titles("nothing").is_empty());
    }
}

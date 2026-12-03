//! Saved tab layouts: the split tree of a tab with what each pane runs, kept in Settings and
//! opened again as a new tab with fresh panes, e.g. "dev server | agent / shell".

use serde::{Deserialize, Serialize};

use crate::model::{Pane, PaneKind, SplitDir, Tab};
use crate::pane_layout::PaneLayout;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutPreset {
    pub name: String,
    pub root: Cell,
}

/// A pane of a saved layout, or a split of several.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Cell {
    Pane {
        agent: bool,
        /// What the pane runs: an agent's command, or a terminal's start-up command. Empty for a
        /// plain shell or the agent from Settings.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        command: String,
    },
    Split {
        dir: SplitDir,
        sizes: Vec<f32>,
        children: Vec<Cell>,
    },
}

impl Default for Cell {
    fn default() -> Self {
        Cell::Pane { agent: false, command: String::new() }
    }
}

impl Cell {
    pub fn panes(&self) -> usize {
        match self {
            Cell::Pane { .. } => 1,
            Cell::Split { children, .. } => children.iter().map(Cell::panes).sum(),
        }
    }

    pub fn agents(&self) -> usize {
        match self {
            Cell::Pane { agent, .. } => usize::from(*agent),
            Cell::Split { children, .. } => children.iter().map(Cell::agents).sum(),
        }
    }
}

/// `tab`'s split tree with what each of its panes runs.
pub fn capture(tab: &Tab) -> Cell {
    fn cell(layout: &PaneLayout, tab: &Tab) -> Cell {
        match layout {
            PaneLayout::Leaf(id) => {
                let pane = tab.panes.iter().find(|p| p.id == *id);
                let agent = pane.is_some_and(|p| p.kind == PaneKind::Agent);
                let command = pane.and_then(|p| p.command.clone()).unwrap_or_default();
                Cell::Pane { agent, command }
            }
            PaneLayout::Split { dir, children, sizes } => Cell::Split {
                dir: *dir,
                sizes: sizes.clone(),
                children: children.iter().map(|c| cell(c, tab)).collect(),
            },
        }
    }
    cell(&tab.layout(), tab)
}

/// A new tab laid out as `root`, its panes fresh; the first agent pane (or the first pane) is
/// the active one.
pub fn build(root: &Cell, title: &str) -> Tab {
    fn layout(cell: &Cell, panes: &mut Vec<Pane>) -> PaneLayout {
        match cell {
            Cell::Pane { agent, command } => {
                let kind = if *agent { PaneKind::Agent } else { PaneKind::Shell };
                let mut pane = Tab::new(kind).panes.remove(0);
                pane.command = Some(command.trim().to_string()).filter(|c| !c.is_empty());
                let id = pane.id;
                panes.push(pane);
                PaneLayout::Leaf(id)
            }
            Cell::Split { dir, sizes, children } => {
                let children: Vec<PaneLayout> = children.iter().map(|c| layout(c, panes)).collect();
                let even = vec![1.0 / children.len().max(1) as f32; children.len()];
                let sizes = if sizes.len() == children.len() { sizes.clone() } else { even };
                PaneLayout::Split { dir: *dir, children, sizes }
            }
        }
    }
    let mut tab = Tab::new(PaneKind::Shell);
    let mut panes = Vec::new();
    let tree = layout(root, &mut panes);
    tab.active_pane = panes.iter().find(|p| p.kind == PaneKind::Agent).or(panes.first()).map(|p| p.id);
    tab.panes = panes;
    tab.layout = Some(tree);
    tab.title = title.to_string();
    tab
}

/// The pane ids of `tab` in layout order, for tests.
#[cfg(test)]
fn ids(tab: &Tab) -> Vec<uuid::Uuid> {
    tab.layout().leaves()
}

#[cfg(test)]
#[path = "layout_preset_tests.rs"]
mod tests;

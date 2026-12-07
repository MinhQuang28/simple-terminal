//! Lanes for drawing a commit graph beside a date-ordered list, ported from Git Plus's
//! `CommitGraph`. Each row's segments run inside that row: `top` from the top edge (lane
//! `from`) to the node's middle (lane `to`), `bottom` from the middle to the bottom edge.

use super::history::Commit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphRow {
    pub node: usize,
    pub top: Vec<Segment>,
    pub bottom: Vec<Segment>,
    /// Lanes this row needs.
    pub width: usize,
    pub merge: bool,
}

/// Keeps the open lanes, so another page of history lays out only the new commits.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    lanes: Vec<Option<String>>,
}

impl Graph {
    /// `commits` newest first, children before parents (`git log --date-order`).
    pub fn append(&mut self, commits: &[Commit]) -> Vec<GraphRow> {
        let mut rows = Vec::with_capacity(commits.len());
        for commit in commits {
            let node = match self.lanes.iter().position(|l| l.as_deref() == Some(&commit.hash)) {
                Some(i) => i,
                None => self.free_slot(),
            };
            let mut top = Vec::new();
            for (i, lane) in self.lanes.iter().enumerate() {
                if let Some(hash) = lane {
                    top.push(Segment { from: i, to: if *hash == commit.hash { node } else { i } });
                }
            }
            for lane in self.lanes.iter_mut() {
                if lane.as_deref() == Some(&commit.hash) {
                    *lane = None;
                }
            }
            // Lanes that only pass through this row.
            let mut bottom: Vec<Segment> = (0..self.lanes.len())
                .filter(|&i| self.lanes[i].is_some())
                .map(|i| Segment { from: i, to: i })
                .collect();
            for (k, parent) in commit.parents.iter().enumerate() {
                let existing = self.lanes.iter().position(|l| l.as_ref() == Some(parent));
                match existing {
                    // Pull the parent's lane left into this node's, so the main line stays leftmost.
                    Some(at) if k == 0 && at > node && self.lanes[node].is_none() => {
                        self.lanes[node] = Some(parent.clone());
                        self.lanes[at] = None;
                        bottom.retain(|s| *s != Segment { from: at, to: at });
                        bottom.push(Segment { from: at, to: node });
                        bottom.push(Segment { from: node, to: node });
                    }
                    Some(at) => bottom.push(Segment { from: node, to: at }),
                    None => {
                        // The first parent continues straight down in the node's own lane.
                        let slot = if k == 0 && self.lanes[node].is_none() { node } else { self.free_slot() };
                        self.lanes[slot] = Some(parent.clone());
                        bottom.push(Segment { from: node, to: slot });
                    }
                }
            }
            while self.lanes.last().is_some_and(Option::is_none) {
                self.lanes.pop();
            }
            let used =
                top.iter().chain(&bottom).flat_map(|s| [s.from, s.to]).chain([node]).max().unwrap_or(0);
            rows.push(GraphRow { node, top, bottom, width: used + 1, merge: commit.parents.len() > 1 });
        }
        rows
    }

    fn free_slot(&mut self) -> usize {
        if let Some(i) = self.lanes.iter().position(Option::is_none) {
            return i;
        }
        self.lanes.push(None);
        self.lanes.len() - 1
    }
}

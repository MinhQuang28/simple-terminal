use super::*;

/// "dev server | agent", the right half split again below into a shell.
fn sample() -> Cell {
    Cell::Split {
        dir: SplitDir::Right,
        sizes: vec![0.4, 0.6],
        children: vec![
            Cell::Pane { agent: false, command: "npm run dev".into() },
            Cell::Split {
                dir: SplitDir::Down,
                sizes: vec![0.7, 0.3],
                children: vec![Cell::Pane { agent: true, command: String::new() }, Cell::default()],
            },
        ],
    }
}

#[test]
fn a_built_tab_saves_back_to_the_same_layout() {
    let tab = build(&sample(), "Dev");
    assert_eq!(tab.panes.len(), 3);
    assert_eq!(ids(&tab).len(), 3);
    assert_eq!(capture(&tab), sample());
    assert_eq!(tab.title, "Dev");
}

#[test]
fn each_pane_runs_what_the_layout_says_and_the_agent_has_focus() {
    let tab = build(&sample(), "Dev");
    let commands: Vec<Option<&str>> = tab.panes.iter().map(|p| p.command.as_deref()).collect();
    assert_eq!(commands, [Some("npm run dev"), None, None]);
    let agent = tab.panes.iter().find(|p| p.kind == PaneKind::Agent).unwrap().id;
    assert_eq!(tab.active_pane, Some(agent));
    assert_eq!((sample().panes(), sample().agents()), (3, 1));
}

#[test]
fn a_saved_layout_reads_back_from_settings_json() {
    let preset = LayoutPreset { name: "Dev".into(), root: sample() };
    let json = serde_json::to_string(&preset).unwrap();
    assert_eq!(serde_json::from_str::<LayoutPreset>(&json).unwrap(), preset);
    let bad_sizes = Cell::Split {
        dir: SplitDir::Right,
        sizes: vec![1.0],
        children: vec![Cell::default(), Cell::default()],
    };
    let tab = build(&bad_sizes, "x");
    assert!(matches!(tab.layout(), PaneLayout::Split { sizes, .. } if sizes == [0.5, 0.5]));
}

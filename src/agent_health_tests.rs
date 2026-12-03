use std::time::Duration;

use super::*;

fn mins(m: u64) -> Duration {
    Duration::from_secs(m * 60)
}

fn labels(facts: Facts) -> Vec<String> {
    check(&facts).into_iter().map(|i| i.label).collect()
}

#[test]
fn a_healthy_agent_has_no_issues() {
    let working = Facts {
        status: Some(AgentStatus::Working),
        quiet: mins(1),
        context: Some(40.0),
        ..Default::default()
    };
    assert!(check(&working).is_empty());
    let idle = Facts { status: Some(AgentStatus::Idle), quiet: mins(90), ..Default::default() };
    assert!(check(&idle).is_empty(), "a quiet idle agent is just idle");
}

#[test]
fn working_without_output_for_long_looks_stuck() {
    let facts = Facts { status: Some(AgentStatus::Working), quiet: mins(12), ..Default::default() };
    assert_eq!(labels(facts), ["Quiet 12m"]);
}

#[test]
fn waiting_long_on_the_user_is_flagged() {
    let soon = Facts { status: Some(AgentStatus::NeedsApproval), in_status: mins(2), ..Default::default() };
    assert!(check(&soon).is_empty());
    let long = Facts { status: Some(AgentStatus::NeedsApproval), in_status: mins(7), ..Default::default() };
    assert_eq!(labels(long), ["Waiting 7m"]);
}

#[test]
fn context_warns_then_turns_serious() {
    let warn = check(&Facts { context: Some(83.0), ..Default::default() });
    assert_eq!(warn[0].severity, Severity::Warn);
    let danger = check(&Facts { context: Some(95.4), ..Default::default() });
    assert_eq!((danger[0].severity, danger[0].label.as_str()), (Severity::Danger, "Context 95%"));
}

#[test]
fn serious_issues_come_first() {
    let facts =
        Facts { status: Some(AgentStatus::Error), context: Some(85.0), queued: 2, ..Default::default() };
    assert_eq!(labels(facts), ["Failed", "Context 85%", "2 queued, paused"]);
}

#[test]
fn durations_read_short() {
    assert_eq!(duration(Duration::from_secs(45)), "45s");
    assert_eq!(duration(mins(12)), "12m");
    assert_eq!(duration(mins(120)), "2h");
    assert_eq!(duration(mins(65)), "1h 5m");
}

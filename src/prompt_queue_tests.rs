use super::*;

fn queue(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn each_finish_sends_the_next_prompt_in_order() {
    let mut q = queue(&["one", "two"]);
    assert_eq!(on_status(&mut q, AgentStatus::Done).as_deref(), Some("one"));
    assert_eq!(on_status(&mut q, AgentStatus::Working), None);
    assert_eq!(on_status(&mut q, AgentStatus::Done).as_deref(), Some("two"));
    assert_eq!(on_status(&mut q, AgentStatus::Done), None);
}

#[test]
fn a_queue_waits_while_the_agent_needs_the_user() {
    let mut q = queue(&["next"]);
    for status in [AgentStatus::Error, AgentStatus::NeedsApproval, AgentStatus::NeedsInput] {
        assert_eq!(on_status(&mut q, status), None);
        assert!(paused(&q, Some(status)));
    }
    assert!(!paused(&q, Some(AgentStatus::Working)));
    assert!(!paused(&[], Some(AgentStatus::Error)));
    assert_eq!(q, ["next"]);
}

#[test]
fn a_prompt_goes_out_at_once_only_when_nothing_is_ahead_and_the_agent_is_free() {
    let mut q = Vec::new();
    assert_eq!(submit(&mut q, Some(AgentStatus::Done), "a".into()), (Submitted::Sent, Some("a".into())));
    assert_eq!(submit(&mut q, Some(AgentStatus::Working), "b".into()), (Submitted::Queued, None));
    assert_eq!(submit(&mut q, Some(AgentStatus::Done), "c".into()), (Submitted::Queued, None), "b is ahead");
    assert_eq!(q, ["b", "c"]);
    assert_eq!(submit(&mut Vec::new(), None, "shell".into()).0, Submitted::Sent);
    assert_eq!(submit(&mut Vec::new(), Some(AgentStatus::NeedsApproval), "x".into()).0, Submitted::Queued);
}

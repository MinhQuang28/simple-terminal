use super::*;

fn asked(reply: &str) -> Option<String> {
    Question::in_reply(reply, None).map(|q| q.text)
}

fn on_branch(branch: &str, changed: u32, ahead: u32) -> GitStatus {
    GitStatus { branch: branch.into(), changed, ahead, upstream: true, ..Default::default() }
}

#[test]
fn a_question_is_read_from_the_last_paragraph_as_plain_text() {
    let reply = "Đã sửa xong **3 file**.\n\nBạn có muốn tôi chạy `npm test` rồi\npush lên [develop](https://x.y/z?a=1) không?\n";
    assert_eq!(asked(reply).as_deref(), Some("Bạn có muốn tôi chạy npm test rồi push lên develop không?"));
    assert_eq!(asked("Tests pass. Want me to commit?").as_deref(), Some("Tests pass. Want me to commit?"));
    assert_eq!(asked("> Commit\nit?\n- now\n2. later\n").as_deref(), Some("Commit it?\n• now\n2. later"));
}

#[test]
fn a_long_question_comes_down_to_its_last_sentence() {
    let text = "Có 3 việc: A, B và C. Làm cả ba được không? Bạn muốn làm luôn không (khoảng 5 phút)?";
    assert_eq!(last_question(text), "Bạn muốn làm luôn không (khoảng 5 phút)?");
    assert_eq!(last_question("Xong. Commit nhé? Mình chờ."), "Commit nhé? Mình chờ.");
}

#[test]
fn a_reply_that_ends_on_anything_else_asks_nothing() {
    assert_eq!(asked("Commit it?\n\nDone: pushed to develop."), None, "dealt with further down");
    assert_eq!(asked("See https://x.y/search?q=1 and a?.b for more."), None);
    assert_eq!(asked("Run this:\n\n```\ncurl \"https://x.y/?\" \n```"), None);
    assert_eq!(asked("  \n\n"), None);
}

#[test]
fn a_yes_is_offered_in_the_language_of_a_question_it_answers() {
    let yes = |question: &str| yes_to(question);
    assert_eq!(yes("Bạn có muốn tôi commit và push lên develop không?"), Some("Có"));
    assert_eq!(yes("Bạn có muốn mình merge nhánh đó ở máy không (chưa push)?"), Some("Có"));
    assert_eq!(yes("Có hai cách, A hoặc B. Tôi làm cách A nhé?"), Some("Có"), "the choice is settled");
    assert_eq!(yes("Bạn có muốn xóa file đó hay không?"), Some("Có"));
    assert_eq!(yes("All tests pass. Want me to commit this?"), Some("Yes"));
    assert_eq!(yes("One thing left: should I open the pull request, or not?"), Some("Yes"));
}

#[test]
fn a_choice_an_open_question_or_several_get_no_yes() {
    for question in [
        "Bạn muốn giữ như hiện tại, hay chuyển sang loại mới?",
        "Bạn có muốn mình sửa câu chữ đó không, hay làm A/B test?",
        "Bạn muốn làm mục nào trước?",
        "Bạn chọn bản nào (A–E)?",
        "Tôi sửa luôn không? Và có commit không?",
        "Should I use npm or pnpm?",
        "Which one do you want?",
    ] {
        assert_eq!(yes_to(question), None, "{question}");
    }
}

#[test]
fn commit_and_push_is_offered_while_there_is_something_to_push() {
    let push = |question: &str, git: &GitStatus| replies(question, Some(git)).unwrap().push;
    let ask = "Bạn có muốn tôi làm tiếp không?";
    let offered = push(ask, &on_branch("develop", 2, 0)).unwrap();
    assert_eq!(
        (offered.named.as_str(), offered.short.as_str()),
        ("Có, commit push develop", "Có, commit push")
    );
    let offered = push("Want me to go on?", &on_branch("lop", 0, 1)).unwrap();
    assert_eq!(offered.named, "Yes, commit and push to lop");
    assert_eq!(push(ask, &on_branch("develop", 0, 0)), None, "nothing to push");
    assert_eq!(push(ask, &on_branch("main", 2, 0)), None, "it ships");
    assert_eq!(push("Tôi push lên develop nhé?", &on_branch("develop", 2, 0)), None, "yes says it all");
    let no_remote = GitStatus { upstream: false, ..on_branch("develop", 2, 0) };
    assert_eq!(push(ask, &no_remote), None);
    let unpublished = GitStatus { publish_to: Some("origin".into()), ..no_remote };
    assert!(push(ask, &unpublished).is_some());
    assert_eq!(replies(ask, None), Some(Replies { yes: "Có", push: None }));
}

#[test]
fn a_question_left_unanswered_comes_back_a_while_after_it_was_seen() {
    let mut question = Question::in_reply("Commit it?", None).unwrap();
    assert_eq!(question.returns_in(), None, "never seen: right away");
    question.note_seen();
    assert!(question.returns_in().is_some_and(|left| left <= RETURNS_AFTER));
    question.seen = Instant::now().checked_sub(RETURNS_AFTER);
    assert_eq!(question.returns_in(), None);
}

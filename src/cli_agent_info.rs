//! The CLI verbs for what an agent did and is meant to do: `turn` (the files its last turn
//! changed) and `brief` (its goal and acceptance criteria, which it can tick off itself).

use std::time::{Duration, Instant};

use crate::cli::{clean, take_flag, take_value, this_pane};
use crate::cli_commands::Request;
use crate::socket_api;

const BRIEF_USAGE: &str = "usage: repodeck brief [--pane <id>] [--goal <text> | --add <text> | --check <n> | \
                           --uncheck <n> | --remove <n> | --clear | --send] [--json]";

pub fn build(verb: &str, args: &mut Vec<String>) -> Option<Result<Request, String>> {
    let pane = take_value(args, "--pane").unwrap_or_else(this_pane);
    let json = if take_flag(args, "--json") { "json" } else { "" };
    match verb {
        "turn" => Some(Ok(Request::Send(format!("turn\t{}\t\t{json}", clean(&pane))))),
        "brief" => Some(brief(args, &pane, json)),
        _ => None,
    }
}

fn brief(args: &mut Vec<String>, pane: &str, json: &str) -> Result<Request, String> {
    let with_value = ["goal", "add", "check", "uncheck", "remove"];
    let mut change = with_value.iter().find_map(|op| take_value(args, &format!("--{op}")).map(|v| (*op, v)));
    for op in ["clear", "send"] {
        if change.is_none() && take_flag(args, &format!("--{op}")) {
            change = Some((op, String::new()));
        }
    }
    if !args.is_empty() {
        return Err(BRIEF_USAGE.into());
    }
    let (op, value) = change.unwrap_or(("show", String::new()));
    Ok(Request::Send(format!("brief\t{}\t{op}\t{}\t{json}", clean(pane), clean(&value))))
}

/// After `wait` saw a turn end: what the turn changed, once the app has compared it (a few
/// seconds at most). Prints nothing when the repo isn't a git repo or the summary doesn't come.
pub fn print_turn(pane: &str, since: u64) {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        match socket_api::send(&format!("turn\t{pane}\t{since}\t")) {
            Ok(reply) if reply.starts_with("error: pending") => {
                std::thread::sleep(Duration::from_millis(300))
            }
            Ok(reply) if !reply.starts_with("error:") => return println!("{reply}"),
            _ => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(verb: &str, args: &[&str]) -> Result<String, String> {
        let mut args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        match build(verb, &mut args).unwrap()? {
            Request::Send(command) => Ok(command),
            Request::Print(text) => Ok(text),
        }
    }

    #[test]
    fn brief_takes_one_change() {
        assert_eq!(request("brief", &["--pane", "p"]).unwrap(), "brief\tp\tshow\t\t");
        assert_eq!(request("brief", &["--pane", "p", "--check", "2"]).unwrap(), "brief\tp\tcheck\t2\t");
        assert_eq!(
            request("brief", &["--pane", "p", "--add", "Tests\tpass", "--json"]).unwrap(),
            "brief\tp\tadd\tTests pass\tjson"
        );
        assert_eq!(request("brief", &["--pane", "p", "--send"]).unwrap(), "brief\tp\tsend\t\t");
        assert!(request("brief", &["--pane", "p", "stray"]).is_err());
    }

    #[test]
    fn turn_asks_for_the_last_one() {
        assert_eq!(request("turn", &["--pane", "p", "--json"]).unwrap(), "turn\tp\t\tjson");
    }
}

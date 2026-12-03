//! Local server addresses a pane printed ("Local: http://localhost:5173/"), so its tab can offer
//! to open the one that is up. Recent output is looked over now and then, not every frame.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use regex::Regex;

use super::session::TerminalSession;

/// Rows at the end of the output looked over each time.
const SCAN_ROWS: i32 = 200;
const SCAN_EVERY: Duration = Duration::from_millis(1500);
/// Addresses kept per pane, the newest first.
const KEEP: usize = 3;

#[derive(Default)]
pub struct DevUrls {
    found: Vec<(String, u16)>,
    scanned_at: Option<Instant>,
    /// `last_output` when last scanned; nothing new, nothing to look at.
    output_seen: Option<Instant>,
}

impl TerminalSession {
    /// Looks over recent output for local server addresses, when there is new output and the
    /// last look is a while ago; skips a turn rather than wait on the terminal's lock.
    pub fn scan_dev_urls(&mut self) {
        let urls = &self.dev_urls;
        if urls.output_seen == Some(self.last_output)
            || urls.scanned_at.is_some_and(|at| at.elapsed() < SCAN_EVERY)
        {
            return;
        }
        let Some(term) = self.term.try_lock_unfair() else { return };
        let bottom = term.screen_lines() as i32 - 1;
        let top = (bottom - SCAN_ROWS + 1).max(-(term.grid().history_size() as i32));
        let last = Column(term.columns().saturating_sub(1));
        let text = term.bounds_to_string(Point::new(Line(top), Column(0)), Point::new(Line(bottom), last));
        drop(term);
        let urls = &mut self.dev_urls;
        urls.scanned_at = Some(Instant::now());
        urls.output_seen = Some(self.last_output);
        // Later in the output is newer; each address found moves to the front.
        for found in find_urls(&text) {
            urls.found.retain(|(_, port)| *port != found.1);
            urls.found.insert(0, found);
        }
        urls.found.truncate(KEEP);
    }

    /// The addresses found whose server is up, the newest first.
    pub fn dev_urls(&self) -> Vec<&(String, u16)> {
        self.dev_urls.found.iter().filter(|(_, port)| crate::port_probe::listening(*port)).collect()
    }

    pub(super) fn forget_dev_urls(&mut self) {
        self.dev_urls = DevUrls::default();
    }
}

/// The local server addresses in `text`, in order, as `http://localhost:PORT/…` with the port.
/// `0.0.0.0` and `[::]` (listening everywhere) open as localhost.
pub fn find_urls(text: &str) -> Vec<(String, u16)> {
    static URL: OnceLock<Regex> = OnceLock::new();
    let url = URL.get_or_init(|| {
        Regex::new(r"(https?)://(localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1?\]):(\d{2,5})(/[^\s'\x22<>)\]]*)?")
            .expect("valid address pattern")
    });
    url.captures_iter(text)
        .filter_map(|c| {
            let port: u16 = c[3].parse().ok().filter(|p| *p > 0)?;
            let host = match &c[2] {
                "0.0.0.0" | "[::]" => "localhost",
                host => host,
            };
            let path = c.get(4).map_or("/", |p| p.as_str()).trim_end_matches(['.', ',', ';', ':']);
            Some((format!("{}://{host}:{port}{path}", &c[1]), port))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::find_urls;

    fn ports(text: &str) -> Vec<String> {
        find_urls(text).into_iter().map(|(url, _)| url).collect()
    }

    #[test]
    fn reads_what_common_dev_servers_print() {
        assert_eq!(
            ports("  ➜  Local:   http://localhost:5173/\n  ➜  Network: use --host"),
            ["http://localhost:5173/"]
        );
        assert_eq!(ports("   - Local:        http://localhost:3000"), ["http://localhost:3000/"]);
        assert_eq!(
            ports("Serving HTTP on 0.0.0.0 port 8000 (http://0.0.0.0:8000/) ..."),
            ["http://localhost:8000/"]
        );
        assert_eq!(ports("Serving HTTP on :: port 8000 (http://[::]:8000/) ..."), ["http://localhost:8000/"]);
        assert_eq!(ports("* Listening on http://127.0.0.1:3000"), ["http://127.0.0.1:3000/"]);
        assert_eq!(ports("listening on http://[::1]:8080/api."), ["http://[::1]:8080/api"]);
    }

    #[test]
    fn leaves_other_hosts_alone() {
        assert!(ports("see https://github.com:443/x and http://example.com:8080").is_empty());
        assert!(ports("localhost:3000 without a scheme").is_empty());
        assert!(ports("http://localhost:0/").is_empty());
    }
}

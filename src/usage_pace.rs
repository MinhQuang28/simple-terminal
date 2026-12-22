//! How a usage limit holds up against the time left until it resets: used evenly, the share left
//! would shrink in step with that time.

use crate::claude_status_line::{Window, duration};

const HOUR: u64 = 3_600;
const DAY: u64 = 24 * HOUR;
/// Share of a window that has to pass before its pace says anything.
const SETTLED: f64 = 0.03;
/// Points either way that still count as on pace.
const ON_PACE: f64 = 3.0;
/// Share left at which a limit is low, and at which it is nearly gone.
const LOW: f64 = 40.0;
const CRITICAL: f64 = 15.0;
const EMPTY: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Good,
    Low,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// What would be left now had the limit been used evenly, in percent.
    pub expected_left: f64,
    /// Points left beyond that; negative when it is used up faster.
    pub reserve: f64,
    /// Seconds until nothing is left at the rate so far, when that comes before the reset.
    pub runs_out_in: Option<u64>,
}

/// The share of `window` left now, in percent.
pub fn left(window: &Window, now: u64) -> f64 {
    (100.0 - window.limit.used_at(now)).clamp(0.0, 100.0)
}

/// `None` for a window of unknown length, or one that has only just started.
pub fn pace(window: &Window, now: u64) -> Option<Pace> {
    let length = length(&window.key)?;
    let remaining = window.limit.resets_at.checked_sub(now).filter(|r| (1..=length).contains(r))?;
    let elapsed = length - remaining;
    if (elapsed as f64) < SETTLED * length as f64 {
        return None;
    }
    let left = left(window, now);
    let expected_left = remaining as f64 / length as f64 * 100.0;
    let reserve = left - expected_left;
    let runs_out_in = (reserve < 0.0).then(|| (left / (100.0 - left) * elapsed as f64) as u64);
    Some(Pace { expected_left, reserve, runs_out_in })
}

/// Length of the window reported under `key`, in seconds.
fn length(key: &str) -> Option<u64> {
    if key.starts_with("five_hour") {
        return Some(5 * HOUR);
    }
    if key.starts_with("seven_day") {
        return Some(7 * DAY);
    }
    key.strip_suffix("_day")?.parse::<u64>().ok().filter(|days| *days > 0).map(|days| days * DAY)
}

/// How pressing `left` percent is: little is fine right before a reset, and much isn't when it goes
/// too fast. Without a pace only the amount counts.
pub fn level(left: f64, pace: Option<Pace>) -> Level {
    let short = pace.map_or(left <= LOW, |p| p.reserve <= -ON_PACE);
    if left <= EMPTY || (short && left <= CRITICAL) {
        Level::Critical
    } else if short {
        Level::Low
    } else {
        Level::Good
    }
}

impl Pace {
    /// The verdict, e.g. "25% in reserve", and what it means for the reset.
    pub fn words(&self) -> (String, String) {
        let lasts = || "Lasts until reset".to_string();
        if self.reserve >= ON_PACE {
            return (format!("{:.0}% in reserve", self.reserve), lasts());
        }
        let outlook = match self.runs_out_in {
            Some(0) => "Used up".into(),
            Some(secs) => format!("Runs out in {}", duration(secs)),
            None => lasts(),
        };
        if self.reserve > -ON_PACE {
            return ("On pace".into(), outlook);
        }
        (format!("{:.0}% over pace", -self.reserve), outlook)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude_status_line::Limit;

    const NOW: u64 = 1_000_000_000;

    fn window(key: &str, used_percent: f64, resets_in: u64) -> Window {
        Window { key: key.into(), limit: Limit { used_percent, resets_at: NOW + resets_in } }
    }

    #[test]
    fn what_is_left_beyond_an_even_pace_is_in_reserve() {
        let pace = pace(&window("seven_day", 42.0, 2 * DAY + 8 * HOUR), NOW).unwrap();
        assert_eq!(pace.expected_left.round(), 33.0);
        assert_eq!(pace.words(), ("25% in reserve".into(), "Lasts until reset".into()));
        assert_eq!(level(58.0, Some(pace)), Level::Good);
    }

    #[test]
    fn a_limit_used_too_fast_says_when_it_runs_out() {
        // 60% in two hours leaves 40%, good for another 80 minutes.
        let pace = pace(&window("five_hour", 60.0, 3 * HOUR), NOW).unwrap();
        assert_eq!(pace.words(), ("20% over pace".into(), "Runs out in 1h 20m".into()));
        assert_eq!(level(40.0, Some(pace)), Level::Low);
        assert_eq!(level(10.0, Some(pace)), Level::Critical);
        let gone = super::pace(&window("five_hour", 100.0, HOUR), NOW).unwrap();
        assert_eq!(gone.words().1, "Used up");
    }

    #[test]
    fn little_left_is_fine_right_before_the_reset() {
        let pace = pace(&window("seven_day_fable", 88.0, 6 * HOUR), NOW);
        assert_eq!(level(12.0, pace), Level::Good);
        assert_eq!(level(4.0, pace), Level::Critical);
        assert_eq!(level(12.0, None), Level::Critical);
    }

    #[test]
    fn a_pace_needs_a_known_window_under_way() {
        assert_eq!(pace(&window("five_hour", 1.0, 5 * HOUR - 60), NOW), None, "just started");
        assert_eq!(pace(&window("monthly", 50.0, DAY), NOW), None);
        assert!(pace(&window("3_day", 50.0, DAY), NOW).is_some());
        let over = Window { key: "five_hour".into(), limit: Limit { used_percent: 90.0, resets_at: NOW } };
        assert_eq!((pace(&over, NOW), left(&over, NOW)), (None, 100.0));
    }
}

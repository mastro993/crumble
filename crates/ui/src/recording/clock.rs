//! A Recording's time: how long it has run and how it is written. Uses no Rune.

use chrono::{DateTime, Utc};
use std::time::{Duration, SystemTime};

/// How long a Recording that began at `started_at` has run at `now`; zero before it began, as
/// after the clock moved back.
pub(crate) fn elapsed(started_at: DateTime<Utc>, now: SystemTime) -> Duration {
    now.duration_since(started_at.into()).unwrap_or_default()
}

/// When the elapsed time next shows a whole second more than at `now`.
pub(crate) fn next_second(started_at: DateTime<Utc>, now: SystemTime) -> SystemTime {
    let seconds = elapsed(started_at, now).as_secs();
    SystemTime::from(started_at) + Duration::from_secs(seconds + 1)
}

/// `0:07`, `12:03`, or `1:02:03`.
pub(crate) fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::{clock, elapsed, next_second};
    use chrono::{DateTime, Utc};
    use std::time::{Duration, SystemTime};

    fn start() -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 250_000_000).unwrap_or_default()
    }

    #[test]
    fn elapsed_runs_from_the_start_and_is_zero_before_it() {
        let began = SystemTime::from(start());
        assert_eq!(
            elapsed(start(), began + Duration::from_millis(7_900)),
            Duration::from_millis(7_900)
        );
        assert_eq!(
            elapsed(start(), began - Duration::from_secs(5)),
            Duration::ZERO
        );
    }

    #[test]
    fn the_next_second_is_a_whole_second_after_the_start_not_after_the_wall_clock() {
        let began = SystemTime::from(start());
        let next = next_second(start(), began + Duration::from_millis(1_900));
        assert_eq!(next, began + Duration::from_secs(2));
        assert_eq!(next_second(start(), began), began + Duration::from_secs(1));
    }

    #[test]
    fn clock_shows_minutes_and_seconds_then_hours() {
        assert_eq!(clock(Duration::ZERO), "0:00");
        assert_eq!(clock(Duration::from_millis(7_900)), "0:07");
        assert_eq!(clock(Duration::from_secs(12 * 60 + 3)), "12:03");
        assert_eq!(clock(Duration::from_secs(3600 + 2 * 60 + 3)), "1:02:03");
    }
}

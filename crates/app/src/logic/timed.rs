//! Minutes and countdown of timed mode.

const STEPS: [u32; 7] = [5, 10, 15, 20, 30, 45, 60];

/// Minute choices for the start dialog: up to three steps below `max`, then `max` itself.
pub fn minute_options(max: u32) -> Vec<u32> {
    let below: Vec<u32> = STEPS.into_iter().filter(|m| *m < max).collect();
    let mut options = below[below.len().saturating_sub(3)..].to_vec();
    options.push(max);
    options
}

/// Seconds a student considers "almost out of time".
// The countdown arrives with the exercise screen (Task 12).
#[allow(dead_code)]
pub const URGENT_SECONDS: u64 = 5 * 60;

/// Seconds left of a `limit_minutes` attempt started at `started_at` (ms).
/// Computed from timestamps, not ticks, so a sleeping window does not drift.
#[allow(dead_code)]
pub fn remaining_seconds(started_at: u64, limit_minutes: u32, now: u64) -> u64 {
    (u64::from(limit_minutes) * 60).saturating_sub(now.saturating_sub(started_at) / 1000)
}

/// `mm:ss`; minutes keep growing past 59 (`75:00`).
#[allow(dead_code)]
pub fn format_clock(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_up_to_three_steps_below_the_max_then_the_max() {
        assert_eq!(minute_options(30), [10, 15, 20, 30]);
        assert_eq!(minute_options(45), [15, 20, 30, 45]);
        assert_eq!(minute_options(90), [30, 45, 60, 90]);
    }

    #[test]
    fn short_max_has_fewer_options() {
        assert_eq!(minute_options(10), [5, 10]);
        assert_eq!(minute_options(5), [5]);
        assert_eq!(minute_options(1), [1]);
    }

    #[test]
    fn remaining_seconds_counts_down_from_the_start_and_stops_at_zero() {
        let start = 1_000_000;
        assert_eq!(remaining_seconds(start, 30, start), 1800);
        assert_eq!(remaining_seconds(start, 30, start + 999), 1800);
        assert_eq!(remaining_seconds(start, 30, start + 61_000), 1739);
        assert_eq!(remaining_seconds(start, 30, start + 1_800_000), 0);
        assert_eq!(remaining_seconds(start, 30, start + 9_999_000), 0);
    }

    #[test]
    fn formats_the_clock_as_mm_ss() {
        assert_eq!(format_clock(0), "00:00");
        assert_eq!(format_clock(462), "07:42");
        assert_eq!(format_clock(1800), "30:00");
        assert_eq!(format_clock(4500), "75:00");
    }
}

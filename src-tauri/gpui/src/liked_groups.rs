//! Liked track grouping, ported from `src/lib/likedGroups.ts`.

use chrono::{DateTime, Datelike, TimeZone};
use somafm_core::liked::LikedTrack;

#[derive(Debug, PartialEq)]
pub struct LikedGroup {
    /// Stable key for keyed rendering.
    pub key: String,
    pub label: String,
    /// Rows show only the time of day (recent groups) rather than the day and month.
    pub time_only: bool,
    pub items: Vec<LikedTrack>,
}

/// Groups newest-first tracks by local day relative to `now_ms` (injected): Today, Yesterday,
/// This week (2-6 days ago), then by month. Days are the zone's calendar days.
pub fn group_liked<Tz: TimeZone>(tracks: &[LikedTrack], now_ms: i64, tz: &Tz) -> Vec<LikedGroup> {
    let local = |ms: i64| -> DateTime<Tz> {
        tz.timestamp_millis_opt(ms)
            .single()
            .unwrap_or_else(|| tz.timestamp_millis_opt(0).unwrap())
    };
    let today = local(now_ms).date_naive();
    let mut groups: Vec<LikedGroup> = Vec::new();
    for t in tracks {
        let d = local(t.liked_at as i64);
        let days = (today - d.date_naive()).num_days();
        let (key, label, time_only) = match days {
            ..=0 => ("today".to_string(), "Today".to_string(), true),
            1 => ("yesterday".into(), "Yesterday".into(), true),
            2..=6 => ("week".into(), "This week".into(), true),
            _ => (
                format!("{}-{}", d.year(), d.month0()),
                d.naive_local().format("%B %Y").to_string(),
                false,
            ),
        };
        match groups.last_mut() {
            Some(last) if last.key == key => last.items.push(t.clone()),
            _ => groups.push(LikedGroup {
                key,
                label,
                time_only,
                items: vec![t.clone()],
            }),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    /// October 2026 (or `month`), UTC, as Unix milliseconds.
    fn at(month: u32, day: u32, h: u32, m: u32) -> i64 {
        Utc.with_ymd_and_hms(2026, month, day, h, m, 0)
            .unwrap()
            .timestamp_millis()
    }

    fn liked(raw: &str, liked_at: i64) -> LikedTrack {
        LikedTrack {
            raw: raw.into(),
            station_id: "a".into(),
            liked_at: liked_at as u64,
        }
    }

    fn labels(groups: &[LikedGroup]) -> Vec<&str> {
        groups.iter().map(|g| g.label.as_str()).collect()
    }

    #[test]
    fn groups_newest_first_tracks_into_today_yesterday_this_week_and_months() {
        let now = at(10, 21, 15, 0);
        let tracks = [
            liked("a", at(10, 21, 9, 0)),
            liked("b", at(10, 20, 23, 0)),
            liked("c", at(10, 18, 12, 0)),
            liked("d", at(10, 15, 12, 0)),
            liked("e", at(10, 14, 12, 0)),
            liked("f", at(9, 30, 12, 0)),
            liked(
                "g",
                Utc.with_ymd_and_hms(2025, 12, 1, 0, 0, 0)
                    .unwrap()
                    .timestamp_millis(),
            ),
        ];
        let groups = group_liked(&tracks, now, &Utc);
        assert_eq!(
            labels(&groups),
            [
                "Today",
                "Yesterday",
                "This week",
                "October 2026",
                "September 2026",
                "December 2025"
            ]
        );
        let raws: Vec<Vec<&str>> = groups
            .iter()
            .map(|g| g.items.iter().map(|t| t.raw.as_str()).collect())
            .collect();
        assert_eq!(
            raws,
            [
                vec!["a"],
                vec!["b"],
                vec!["c", "d"],
                vec!["e"],
                vec!["f"],
                vec!["g"]
            ]
        );
        let time_only: Vec<bool> = groups.iter().map(|g| g.time_only).collect();
        assert_eq!(time_only, [true, true, true, false, false, false]);
    }

    #[test]
    fn treats_future_timestamps_as_today_and_empty_input_as_no_groups() {
        let now = at(10, 21, 15, 0);
        let groups = group_liked(&[liked("a", at(10, 22, 12, 0))], now, &Utc);
        assert_eq!(labels(&groups), ["Today"]);
        assert!(group_liked(&[], now, &Utc).is_empty());
    }

    #[test]
    fn uses_midnight_not_24h_windows_for_today_and_yesterday() {
        let now = at(10, 21, 0, 5);
        let tracks = [liked("a", at(10, 21, 0, 1)), liked("b", at(10, 20, 23, 59))];
        assert_eq!(
            labels(&group_liked(&tracks, now, &Utc)),
            ["Today", "Yesterday"]
        );
    }
}

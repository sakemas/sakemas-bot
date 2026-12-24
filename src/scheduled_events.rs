use crate::utils::channel::Channel;
use chrono::{DateTime, Utc};
use cron::Schedule;
use poise::serenity_prelude::Http;
use std::str::FromStr;
use std::sync::Arc;
use tokio::time;

const FRIDAY_NIGHT: &str = "0 0 13 * * Fri *";

pub async fn schedule_vc_announcement(http: Arc<Http>) {
    let schedule = Schedule::from_str(FRIDAY_NIGHT).unwrap();

    let channel_id = Channel::VcAnnouncement.id();

    let mut last = Utc::now();
    while let Some(next_event) = next_after(&schedule, last, Utc::now()) {
        time::sleep((next_event - Utc::now()).to_std().unwrap_or_default()).await;
        if let Err(e) = channel_id
            .say(&http, "@everyone 金曜日 22時定例、VC呑みの時間です！")
            .await
        {
            warn!("VC 呑みの告知に失敗しました: {e}");
        }
        info!("Scheduled event: {:?}", next_event);
        last = next_event;
    }
}

/// 次の予定。過ぎた予定は飛ばし、時計が少し戻っても `last` を繰り返さない
fn next_after(
    schedule: &Schedule,
    last: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    schedule.after(&last.max(now)).next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    #[test]
    fn keeps_scheduling_every_friday() {
        let schedule = Schedule::from_str(FRIDAY_NIGHT).unwrap();
        let first = at("2026-01-02T13:00:00Z");
        let mut last = at("2026-01-01T00:00:00Z");
        for week in 0..60 {
            last = next_after(&schedule, last, last).unwrap();
            assert_eq!(last, first + chrono::Duration::weeks(week));
        }
    }

    #[test]
    fn skips_missed_events_and_never_repeats_one() {
        let schedule = Schedule::from_str(FRIDAY_NIGHT).unwrap();
        let last = at("2026-01-02T13:00:00Z");

        let clock_behind = at("2026-01-02T12:59:59Z");
        assert_eq!(
            next_after(&schedule, last, clock_behind),
            Some(at("2026-01-09T13:00:00Z"))
        );

        let long_sleep = at("2026-01-20T00:00:00Z");
        assert_eq!(
            next_after(&schedule, last, long_sleep),
            Some(at("2026-01-23T13:00:00Z"))
        );
    }
}

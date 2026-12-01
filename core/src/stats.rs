use anki::services::SchedulerService;
use anki::services::StatsService;
use anki_proto::stats as pb;
use serde::Serialize;

use crate::Result;
use crate::Store;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Today {
    pub answered: u32,
    pub millis: u32,
    pub correct: u32,
    pub learn: u32,
    pub review: u32,
    pub relearn: u32,
    pub mature_count: u32,
    pub mature_correct: u32,
}

/// Reviews on one day; `day` is relative to today (0 = today, -1 = yesterday).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayReviews {
    pub day: i32,
    pub learn: u32,
    pub relearn: u32,
    pub young: u32,
    pub mature: u32,
    pub filtered: u32,
    pub total: u32,
    pub millis: u32,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayCount {
    pub day: i32,
    pub count: u32,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardCounts {
    pub new: u32,
    pub learn: u32,
    pub relearn: u32,
    pub young: u32,
    pub mature: u32,
    pub suspended: u32,
    pub buried: u32,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Retention {
    pub young_passed: u32,
    pub young_failed: u32,
    pub mature_passed: u32,
    pub mature_failed: u32,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionStats {
    pub today: Retention,
    pub yesterday: Retention,
    pub week: Retention,
    pub month: Retention,
    pub year: Retention,
    pub all_time: Retention,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HourStat {
    pub total: u32,
    pub correct: u32,
}

/// How often each answer button was pressed (Again, Hard, Good, Easy).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Buttons {
    pub learning: Vec<u32>,
    pub young: Vec<u32>,
    pub mature: Vec<u32>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Streak {
    /// Consecutive days studied up to today (or yesterday, if today is still
    /// open).
    pub current: u32,
    pub longest: u32,
    pub days_studied: u32,
    pub total_reviews: u64,
    pub studied_today: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    /// Unix seconds at which the current study day ends.
    pub next_day_at: i64,
    pub today: Today,
    /// All days with reviews, oldest first.
    pub reviews: Vec<DayReviews>,
    /// Cards coming due per day; negative days are the backlog.
    pub future_due: Vec<DayCount>,
    pub daily_load: u32,
    pub added: Vec<DayCount>,
    pub card_counts: CardCounts,
    pub retention: RetentionStats,
    /// 24 entries, one per hour of the day, over the last year.
    pub hours: Vec<HourStat>,
    pub buttons: Buttons,
    pub streak: Streak,
    pub fsrs: bool,
}

fn sorted<V>(map: std::collections::HashMap<i32, V>) -> Vec<(i32, V)> {
    let mut items: Vec<_> = map.into_iter().collect();
    items.sort_by_key(|(day, _)| *day);
    items
}

fn retention(r: Option<pb::graphs_response::true_retention_stats::TrueRetention>) -> Retention {
    let r = r.unwrap_or_default();
    Retention {
        young_passed: r.young_passed,
        young_failed: r.young_failed,
        mature_passed: r.mature_passed,
        mature_failed: r.mature_failed,
    }
}

/// Streak figures from review days (sorted, relative to today).
pub fn streak(reviews: &[DayReviews]) -> Streak {
    let days: Vec<i32> = reviews.iter().filter(|d| d.total > 0).map(|d| d.day).collect();
    let studied_today = days.last() == Some(&0);
    let mut longest = 0u32;
    let mut run = 0u32;
    let mut prev: Option<i32> = None;
    for &day in &days {
        run = if prev == Some(day - 1) { run + 1 } else { 1 };
        longest = longest.max(run);
        prev = Some(day);
    }
    // `run` now is the length of the run ending at the last studied day.
    let current = match days.last() {
        Some(&last) if last >= -1 => run,
        _ => 0,
    };
    Streak {
        current,
        longest,
        days_studied: days.len() as u32,
        total_reviews: reviews.iter().map(|d| d.total as u64).sum(),
        studied_today,
    }
}

impl Store {
    /// Statistics for the cards matching `search` (empty = everything) over
    /// the whole history.
    pub fn stats(&mut self, search: &str) -> Result<Stats> {
        let timing = SchedulerService::sched_timing_today(self.col())?;
        let g = StatsService::graphs(
            self.col(),
            pb::GraphsRequest {
                search: search.to_string(),
                days: 0,
            },
        )?;

        let review_data = g.reviews.unwrap_or_default();
        let mut times = review_data.time;
        let reviews: Vec<DayReviews> = sorted(review_data.count)
            .into_iter()
            .map(|(day, c)| {
                let t = times.remove(&day).unwrap_or_default();
                DayReviews {
                    day,
                    learn: c.learn,
                    relearn: c.relearn,
                    young: c.young,
                    mature: c.mature,
                    filtered: c.filtered,
                    total: c.learn + c.relearn + c.young + c.mature + c.filtered,
                    millis: t.learn + t.relearn + t.young + t.mature + t.filtered,
                }
            })
            .collect();

        let today = g.today.unwrap_or_default();
        let future = g.future_due.unwrap_or_default();
        let counts = g
            .card_counts
            .and_then(|c| c.including_inactive)
            .unwrap_or_default();
        let tr = g.true_retention.unwrap_or_default();
        let buttons = g.buttons.and_then(|b| b.one_year).unwrap_or_default();

        Ok(Stats {
            next_day_at: timing.next_day_at,
            today: Today {
                answered: today.answer_count,
                millis: today.answer_millis,
                correct: today.correct_count,
                learn: today.learn_count,
                review: today.review_count,
                relearn: today.relearn_count,
                mature_count: today.mature_count,
                mature_correct: today.mature_correct,
            },
            streak: streak(&reviews),
            reviews,
            future_due: sorted(future.future_due)
                .into_iter()
                .map(|(day, count)| DayCount { day, count })
                .collect(),
            daily_load: future.daily_load,
            added: sorted(g.added.unwrap_or_default().added)
                .into_iter()
                .map(|(day, count)| DayCount { day, count })
                .collect(),
            card_counts: CardCounts {
                new: counts.new_cards,
                learn: counts.learn,
                relearn: counts.relearn,
                young: counts.young,
                mature: counts.mature,
                suspended: counts.suspended,
                buried: counts.buried,
            },
            retention: RetentionStats {
                today: retention(tr.today),
                yesterday: retention(tr.yesterday),
                week: retention(tr.week),
                month: retention(tr.month),
                year: retention(tr.year),
                all_time: retention(tr.all_time),
            },
            hours: g
                .hours
                .unwrap_or_default()
                .one_year
                .into_iter()
                .map(|h| HourStat {
                    total: h.total,
                    correct: h.correct,
                })
                .collect(),
            buttons: Buttons {
                learning: buttons.learning,
                young: buttons.young,
                mature: buttons.mature,
            },
            fsrs: g.fsrs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days(list: &[i32]) -> Vec<DayReviews> {
        list.iter()
            .map(|&day| DayReviews {
                day,
                total: 5,
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn streak_counts_run_ending_today() {
        let s = streak(&days(&[-10, -9, -3, -2, -1, 0]));
        assert_eq!((s.current, s.longest, s.studied_today), (4, 4, true));
    }

    #[test]
    fn streak_survives_until_today_is_studied() {
        let s = streak(&days(&[-3, -2, -1]));
        assert_eq!((s.current, s.studied_today), (3, false));
    }

    #[test]
    fn streak_breaks_after_a_missed_day() {
        let s = streak(&days(&[-8, -7, -6, -5, -2]));
        assert_eq!((s.current, s.longest, s.days_studied), (0, 4, 5));
    }

    #[test]
    fn streak_of_nothing() {
        let s = streak(&[]);
        assert_eq!((s.current, s.longest), (0, 0));
    }
}

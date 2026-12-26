//! Adds up expenses for the spending page.

use chrono::{DateTime, Datelike, Days, Months, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};

use super::{Context, Expense};

/// How much time each bar covers. Weeks start on Monday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Period {
    Day,
    Week,
    Month,
}

impl Period {
    /// How many bars to show, ending with the current one.
    fn bars(self) -> usize {
        match self {
            Self::Day => 30,
            Self::Week | Self::Month => 12,
        }
    }

    /// The first day of the period that `date` is in.
    fn start(self, date: NaiveDate) -> NaiveDate {
        match self {
            Self::Day => date,
            Self::Week => date - Days::new(date.weekday().num_days_from_monday().into()),
            Self::Month => date - Days::new(date.day0().into()),
        }
    }

    fn before(self, start: NaiveDate) -> NaiveDate {
        match self {
            Self::Day => start - Days::new(1),
            Self::Week => start - Days::new(7),
            Self::Month => start - Months::new(1),
        }
    }
}

/// What the parts of each bar stand for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Split {
    None,
    Model,
    Action,
    Context,
}

/// How many series get a color of their own. The rest are added together.
const COLORS: usize = 8;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Totals {
    /// In US dollars, without the requests whose cost is unknown.
    pub cost: f64,
    /// All requests, including those whose cost is unknown.
    pub requests: u32,
    pub unknown: u32,
}

impl Totals {
    fn add(&mut self, expense: &Expense) {
        self.requests += 1;
        match expense.cost {
            Some(cost) => self.cost += cost,
            None => self.unknown += 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Series {
    /// `None` for everything together, or everything that didn't get its own color.
    pub name: Option<String>,
    /// Which color to use, or `None` for the leftovers. A name keeps its color in every view.
    pub color: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar {
    /// The first day it covers.
    pub start: NaiveDate,
    pub total: Totals,
    /// One for each of the summary's series, in the same order.
    pub parts: Vec<Totals>,
    /// One for each of the summary's contexts, in the same order.
    pub contexts: Vec<Totals>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    /// Oldest first, with no periods left out.
    pub bars: Vec<Bar>,
    /// Only those that appear in the bars.
    pub series: Vec<Series>,
    /// Where to draw lines across the chart, from zero to at least the tallest bar.
    pub ticks: Vec<f64>,
    /// What the bars add up to.
    pub shown: Totals,
    pub all_time: Totals,
    /// Every context there is, including those left out of this summary or never used.
    pub contexts: Vec<String>,
}

/// Counts only the expenses of one context, if it is given.
///
/// `expenses` must be oldest first. Days begin and end in the time zone of `now`.
pub fn summarize<Tz: TimeZone>(
    expenses: &[Expense],
    now: &DateTime<Tz>,
    period: Period,
    split: Split,
    context: Option<&str>,
) -> Summary {
    let mut starts = vec![period.start(now.date_naive())];
    while starts.len() < period.bars() {
        starts.push(period.before(starts[starts.len() - 1]));
    }
    starts.reverse();

    // Every name ever used, in order of appearance, so that later ones don't change its color.
    let mut names: Vec<&str> = Vec::new();
    let mut contexts: Vec<String> = Context::ALL.iter().map(|c| c.name().into()).collect();
    // For each bar, one total per context.
    let mut by_context = vec![vec![Totals::default(); contexts.len()]; starts.len()];
    // For each bar, one total per color and a last one for the leftovers.
    let mut slots = vec![vec![Totals::default(); COLORS + 1]; starts.len()];
    let mut bars = vec![Totals::default(); starts.len()];
    let mut shown = Totals::default();
    let mut all_time = Totals::default();
    for expense in expenses {
        let name = match split {
            Split::None => "",
            Split::Model => &expense.model,
            Split::Action => &expense.action,
            Split::Context => &expense.context,
        };
        let slot = names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name);
            names.len() - 1
        });
        let known = contexts.iter().position(|c| *c == expense.context);
        // One from a newer version.
        let context_index = known.unwrap_or_else(|| {
            contexts.push(expense.context.clone());
            for bar in &mut by_context {
                bar.push(Totals::default());
            }
            contexts.len() - 1
        });
        // Only now, so that a name keeps its color whichever context is shown.
        if context.is_some_and(|context| context != expense.context) {
            continue;
        }
        all_time.add(expense);
        let date = expense.at.with_timezone(&now.timezone()).date_naive();
        if let Ok(bar) = starts.binary_search(&period.start(date)) {
            slots[bar][slot.min(COLORS)].add(expense);
            bars[bar].add(expense);
            by_context[bar][context_index].add(expense);
            shown.add(expense);
        }
    }

    let used: Vec<usize> = (0..=COLORS)
        .filter(|&slot| slots.iter().any(|bar| bar[slot].requests > 0))
        .collect();
    let series = used
        .iter()
        .map(|&slot| Series {
            name: (split != Split::None && slot < COLORS).then(|| names[slot].into()),
            color: (slot < COLORS).then_some(slot),
        })
        .collect();
    let tallest = bars.iter().map(|bar| bar.cost).fold(0.0, f64::max);
    let bars = starts
        .into_iter()
        .zip(bars)
        .zip(slots)
        .zip(by_context)
        .map(|(((start, total), slots), contexts)| Bar {
            start,
            total,
            parts: used.iter().map(|&slot| slots[slot].clone()).collect(),
            contexts,
        })
        .collect();
    Summary {
        bars,
        series,
        ticks: ticks(tallest),
        shown,
        all_time,
        contexts,
    }
}

/// Two to five round steps from zero to at least `max`.
fn ticks(max: f64) -> Vec<f64> {
    if max <= 0.0 {
        return vec![0.0];
    }
    let power = 10_f64.powf((max / 5.0).log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .map(|round| round * power)
        .into_iter()
        // Allows for rounding errors, which would otherwise add an empty step.
        .find(|step| max / step <= 5.0 + 1e-9)
        .unwrap_or(10.0 * power);
    let steps = (max / step - 1e-9).ceil() as u32;
    (0..=steps).map(|n| f64::from(n) * step).collect()
}

#[cfg(test)]
mod tests {
    use chrono::FixedOffset;

    use super::*;

    fn spent(at: &str, cost: Option<f64>, model: &str, action: &str) -> Expense {
        Expense {
            at: at.parse().unwrap(),
            cost,
            model: model.into(),
            action: action.into(),
            context: "actual usage".into(),
        }
    }

    /// Friday, five hours behind UTC.
    fn now() -> DateTime<FixedOffset> {
        "2026-12-25T20:00:00-05:00".parse().unwrap()
    }

    fn date(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn totals(cost: f64, requests: u32, unknown: u32) -> Totals {
        Totals {
            cost,
            requests,
            unknown,
        }
    }

    #[test]
    fn covers_every_period_up_to_now() {
        for (period, count, first, last) in [
            (Period::Day, 30, "2026-11-26", "2026-12-25"),
            (Period::Week, 12, "2026-10-05", "2026-12-21"),
            (Period::Month, 12, "2026-01-01", "2026-12-01"),
        ] {
            let summary = summarize(&[], &now(), period, Split::None, None);
            assert_eq!(summary.bars.len(), count);
            assert_eq!(summary.bars[0].start, date(first));
            assert_eq!(summary.bars[count - 1].start, date(last));
            assert!(summary.bars.iter().all(|bar| bar.total.requests == 0));
            assert_eq!(summary.all_time, Totals::default());
        }
    }

    #[test]
    fn days_follow_the_local_time_zone() {
        let expenses = [
            // Still the 24th, five hours behind.
            spent("2026-12-25T04:59:59Z", Some(1.0), "m", "a"),
            spent("2026-12-25T05:00:00Z", Some(2.0), "m", "a"),
            // Tomorrow in UTC, but today here.
            spent("2026-12-26T00:30:00Z", Some(4.0), "m", "a"),
        ];
        let bars = summarize(&expenses, &now(), Period::Day, Split::None, None).bars;
        assert_eq!(bars[28].total, totals(1.0, 1, 0));
        assert_eq!(bars[29].total, totals(6.0, 2, 0));
    }

    #[test]
    fn weeks_start_on_monday_and_months_on_the_first() {
        let expenses = [
            spent("2026-11-30T12:00:00Z", Some(1.0), "m", "a"),
            spent("2026-12-20T12:00:00Z", Some(2.0), "m", "a"),
            spent("2026-12-21T12:00:00Z", Some(4.0), "m", "a"),
        ];
        let weeks = summarize(&expenses, &now(), Period::Week, Split::None, None).bars;
        assert_eq!(weeks[10].total.cost, 2.0);
        assert_eq!(weeks[11].total.cost, 4.0);
        let months = summarize(&expenses, &now(), Period::Month, Split::None, None).bars;
        assert_eq!(months[10].total.cost, 1.0);
        assert_eq!(months[11].total.cost, 6.0);
    }

    #[test]
    fn older_expenses_count_only_towards_all_time() {
        let expenses = [
            spent("2025-01-01T12:00:00Z", Some(1.0), "m", "a"),
            spent("2026-12-24T12:00:00Z", Some(2.0), "m", "a"),
        ];
        let summary = summarize(&expenses, &now(), Period::Month, Split::None, None);
        assert_eq!(summary.shown, totals(2.0, 1, 0));
        assert_eq!(summary.all_time, totals(3.0, 2, 0));
    }

    #[test]
    fn unknown_costs_are_counted_apart() {
        let expenses = [
            spent("2026-12-24T12:00:00Z", Some(0.5), "m", "a"),
            spent("2026-12-24T12:00:00Z", None, "m", "a"),
        ];
        let summary = summarize(&expenses, &now(), Period::Day, Split::Model, None);
        for found in [
            &summary.shown,
            &summary.all_time,
            &summary.bars[28].total,
            &summary.bars[28].parts[0],
        ] {
            assert_eq!(*found, totals(0.5, 2, 1));
        }
    }

    #[test]
    fn splits_by_model_or_action() {
        let expenses = [
            spent("2026-12-24T12:00:00Z", Some(1.0), "m1", "initial story"),
            spent("2026-12-25T12:00:00Z", Some(2.0), "m2", "conversation"),
            spent("2026-12-25T12:00:00Z", Some(4.0), "m1", "conversation"),
        ];
        let costs = |split| {
            let summary = summarize(&expenses, &now(), Period::Day, split, None);
            let names: Vec<_> = summary.series.iter().map(|s| s.name.clone()).collect();
            let parts = |bar: usize| -> Vec<f64> {
                summary.bars[bar].parts.iter().map(|p| p.cost).collect()
            };
            (names, parts(28), parts(29))
        };
        let name = |name: &str| Some(name.to_string());
        assert_eq!(costs(Split::None), (vec![None], vec![1.0], vec![6.0]));
        assert_eq!(
            costs(Split::Model),
            (vec![name("m1"), name("m2")], vec![1.0, 0.0], vec![4.0, 2.0])
        );
        assert_eq!(
            costs(Split::Action),
            (
                vec![name("initial story"), name("conversation")],
                vec![1.0, 0.0],
                vec![0.0, 6.0]
            )
        );
    }

    #[test]
    fn splits_by_context_or_shows_only_one() {
        let test = |expense| Expense {
            context: "test usage".into(),
            ..expense
        };
        let expenses = [
            test(spent("2025-01-01T12:00:00Z", Some(8.0), "m1", "a")),
            test(spent("2026-12-24T12:00:00Z", Some(1.0), "m1", "a")),
            spent("2026-12-24T12:00:00Z", Some(2.0), "m2", "a"),
        ];
        let summary = |split, context| summarize(&expenses, &now(), Period::Day, split, context);
        let series = |name: &str, color| Series {
            name: Some(name.into()),
            color: Some(color),
        };

        let both = summary(Split::Context, None);
        assert_eq!(
            both.series,
            [series("test usage", 0), series("actual usage", 1)]
        );
        assert_eq!(both.bars[28].parts, [totals(1.0, 1, 0), totals(2.0, 1, 0)]);
        assert_eq!(both.all_time, totals(11.0, 3, 0));
        assert_eq!(both.contexts, ["actual usage", "test usage"]);
        assert_eq!(
            both.bars[28].contexts,
            [totals(2.0, 1, 0), totals(1.0, 1, 0)]
        );

        let actual = summary(Split::Model, Some("actual usage"));
        assert_eq!(actual.series, [series("m2", 1)]);
        assert_eq!(actual.shown, totals(2.0, 1, 0));
        assert_eq!(actual.all_time, totals(2.0, 1, 0));
        assert_eq!(actual.contexts, both.contexts);
    }

    #[test]
    fn lists_contexts_that_are_unused_or_from_a_newer_version() {
        let newer = Expense {
            context: "newer".into(),
            ..spent("2026-12-24T12:00:00Z", Some(1.0), "m", "a")
        };
        let summary = summarize(&[newer], &now(), Period::Day, Split::None, None);
        assert_eq!(summary.contexts, ["actual usage", "test usage", "newer"]);
        let unused = Totals::default();
        assert_eq!(
            summary.bars[28].contexts,
            [unused.clone(), unused, totals(1.0, 1, 0)]
        );
        assert!(summary.bars.iter().all(|bar| bar.contexts.len() == 3));
    }

    #[test]
    fn a_model_keeps_its_color_when_an_older_one_is_out_of_view() {
        let expenses = [
            spent("2026-06-01T12:00:00Z", Some(1.0), "old", "a"),
            spent("2026-12-24T12:00:00Z", Some(1.0), "new", "a"),
        ];
        let series = |period| summarize(&expenses, &now(), period, Split::Model, None).series;
        let new = Series {
            name: Some("new".into()),
            color: Some(1),
        };
        assert_eq!(series(Period::Day), std::slice::from_ref(&new));
        assert_eq!(series(Period::Month)[1], new);
    }

    #[test]
    fn models_beyond_the_colors_are_added_together() {
        let expenses: Vec<_> = (0..COLORS + 3)
            .map(|n| spent("2026-12-24T12:00:00Z", Some(1.0), &format!("m{n}"), "a"))
            .collect();
        let summary = summarize(&expenses, &now(), Period::Day, Split::Model, None);
        assert_eq!(summary.series.len(), COLORS + 1);
        let leftovers = Series {
            name: None,
            color: None,
        };
        assert_eq!(summary.series[COLORS], leftovers);
        assert_eq!(summary.bars[28].parts[COLORS], totals(3.0, 3, 0));
    }

    #[test]
    fn ticks_are_round_and_reach_the_top() {
        assert_eq!(ticks(0.0), [0.0]);
        assert_eq!(ticks(5.0), [0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
        assert_eq!(ticks(5.1), [0.0, 2.0, 4.0, 6.0]);
        for max in [1e-7, 0.0011511, 0.003, 0.02, 0.3, 0.99, 1.0, 7.0, 123.4] {
            let ticks = ticks(max);
            assert!((3..=6).contains(&ticks.len()), "{max}: {ticks:?}");
            let top = ticks[ticks.len() - 1];
            assert!(
                top >= max * 0.999_999 && top < max * 2.0,
                "{max}: {ticks:?}"
            );
        }
    }
}

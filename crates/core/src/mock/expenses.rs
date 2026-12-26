use chrono::{DateTime, TimeDelta, Utc};
use fastrand::Rng;

use crate::{Action, Context, Expense};

/// Name, and rough cost of a reply.
const MODELS: &[(&str, f64)] = &[
    ("example/small", 0.0003),
    ("example/medium", 0.002),
    ("example/large", 0.006),
];

/// Thirteen months of made-up spending, oldest first. The same every time for the same `now`.
///
/// It has days off, a few unknown costs, and models that are only used some of the time.
pub fn made_up_expenses(now: DateTime<Utc>) -> Vec<Expense> {
    let mut rng = Rng::with_seed(8);
    let mut expenses = Vec::new();
    for days_ago in (0..395).rev() {
        if rng.u8(..10) < 3 {
            continue;
        }
        let model = match days_ago {
            200.. => 0,
            _ => rng.usize(..MODELS.len()),
        };
        let (model, reply_cost) = MODELS[model];
        let start = now - TimeDelta::days(days_ago) - TimeDelta::hours(1);
        for request in 0..rng.i64(2..12) {
            let (action, usual) = match request {
                0 => (Action::InitialStory, reply_cost * 4.0),
                _ => (Action::Conversation, reply_cost),
            };
            let context = match rng.u8(..5) {
                0 => Context::TestUsage,
                _ => Context::ActualUsage,
            };
            expenses.push(Expense {
                at: start + TimeDelta::minutes(request),
                cost: (rng.u8(..40) > 0).then(|| usual * (0.5 + rng.f64())),
                model: model.into(),
                action: action.name().into(),
                context: context.name().into(),
            });
        }
    }
    expenses
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_in_order_and_has_some_of_everything() {
        let now = Utc::now();
        let expenses = made_up_expenses(now);
        assert!(expenses.is_sorted_by_key(|expense| expense.at));
        assert!(expenses.last().unwrap().at <= now);
        assert!(expenses.iter().any(|expense| expense.cost.is_none()));
        for context in [Context::ActualUsage, Context::TestUsage] {
            assert!(expenses.iter().any(|e| e.context == context.name()));
        }
        for (model, _) in MODELS {
            assert!(expenses.iter().any(|expense| expense.model == *model));
        }
    }
}

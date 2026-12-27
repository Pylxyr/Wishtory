use super::*;
use crate::{models::Pool, odds::PoolOdds, rules::RuleSet};

fn rates() -> Vec<f64> {
    let rules = RuleSet::bundled();
    let rules = rules.game(crate::models::Game::Hk4e);
    PoolOdds::of(crate::models::Game::Hk4e, Pool::Character, rules)
        .unwrap()
        .rates
}

fn of_runs(whole: &[u32], open: u32) -> Parts {
    let mut parts = Parts::default();
    parts.begin();
    for run in whole {
        (0..*run).for_each(|_| parts.count_a_pull());
        parts.star();
    }
    (0..open).for_each(|_| parts.count_a_pull());
    parts
}

/// Goes through every history of so many pulls, each with its chance, instead of playing some of them.
#[test]
fn the_average_is_right_for_every_number_of_pulls() {
    let rates = rates();
    let hard = rates.len();
    let mut still = vec![1.0];
    let mut landing = Vec::new();
    for rate in &rates {
        landing.push(still[still.len() - 1] * rate);
        still.push(still[still.len() - 1] * (1.0 - rate));
    }
    for pulls in [1, 10, 50, 89, 90, 100, 200, 400] {
        // after[t]: the chance that so many runs end exactly with pull t.
        let mut after = vec![0.0; pulls + 1];
        after[0] = 1.0;
        let (mut shown, mut all) = (0.0, 0.0);
        let mut runs = 0u32;
        while after.iter().any(|chance| *chance > 1e-15) {
            for (ended, chance) in after
                .iter()
                .enumerate()
                .filter(|(_, chance)| **chance > 0.0)
            {
                let open = pulls - ended;
                if open >= hard {
                    continue;
                }
                let mut parts = Parts::default();
                let count = |n: usize| (0..n).map(|_| ());
                parts.begin();
                // Only where the last one ended matters, so the runs before it are taken as very short.
                for run in 0..runs as usize {
                    let is_last = run + 1 == runs as usize;
                    let length = if is_last {
                        ended.saturating_sub(run)
                    } else {
                        1
                    };
                    count(length).for_each(|()| parts.count_a_pull());
                    parts.star();
                }
                count(open).for_each(|()| parts.count_a_pull());
                shown += chance * still[open] * parts.average(&rates).unwrap();
                all += chance * still[open];
            }
            let mut next = vec![0.0; pulls + 1];
            for (at, chance) in after
                .iter()
                .enumerate()
                .filter(|(_, chance)| **chance > 0.0)
            {
                for (length, lands) in landing.iter().enumerate() {
                    if let Some(there) = next.get_mut(at + length + 1) {
                        *there += chance * lands;
                    }
                }
            }
            (after, runs) = (next, runs + 1);
        }
        assert!((all - 1.0).abs() < 1e-9, "{pulls}: {all}");
        assert!((shown - 62.5).abs() < 1e-6, "{pulls}: {shown}");
    }
}

#[test]
fn whole_runs_count_as_they_are_and_an_open_one_as_long_as_it_will_be() {
    let rates = rates();
    let average = |parts: &Parts| parts.average(&rates).map(|a| (a * 10.0).round() / 10.0);
    assert_eq!(average(&Parts::default()), None);
    assert_eq!(average(&of_runs(&[], 0)), None);
    // Whoever has made 50 pulls without a 5★ needs more than the average, and whoever has made 89 needs 90.
    assert_eq!(average(&of_runs(&[], 1)), Some(62.9));
    assert_eq!(average(&of_runs(&[], 50)), Some(75.9));
    assert_eq!(average(&of_runs(&[], 89)), Some(90.0));
    // The numbers beside the 5★ of the list, which anybody can add up.
    let parts = of_runs(&[10, 80], 33);
    assert_eq!((average(&parts), parts.runs()), (Some(45.0), 2));
}

#[test]
fn several_parts_count_by_their_length() {
    let rates = rates();
    let mut parts = of_runs(&[80], 10);
    parts.end();
    // Nothing is known until the next star, and then the counter is empty.
    (0..30).for_each(|_| parts.count_a_pull());
    assert_eq!(parts.average(&rates), Some(80.0));
    parts.star();
    (0..10).for_each(|_| parts.count_a_pull());
    parts.star();
    assert_eq!(parts.runs(), 2);
    assert_eq!(
        parts.average(&rates),
        Some((80.0 * 90.0 + 10.0 * 10.0) / 100.0)
    );
    assert!((parts.longest().pulls - 90.0).abs() < 1e-9);
}

#[test]
fn a_hole_somewhere_behind_a_star_leaves_what_was_before_it() {
    let rates = rates();
    let mut parts = of_runs(&[20, 40], 30);
    parts.end_at_the_last_star();
    assert_eq!((parts.average(&rates), parts.runs()), (Some(30.0), 2));
    assert_eq!(
        parts.longest(),
        Part::default(),
        "it ends with a star, so no luck can be read from it"
    );
    // The 5★ after the last 4★ may be behind the hole as well.
    let mut parts = of_runs(&[20], 5);
    parts.star_of_the_other();
    (0..7).for_each(|_| parts.count_a_pull());
    parts.star();
    parts.end_at_the_other();
    assert_eq!((parts.average(&rates), parts.runs()), (Some(20.0), 1));
    // Of an unknown start there is nothing to go back to.
    let mut parts = Parts::default();
    parts.star_of_the_other();
    parts.star();
    (0..7).for_each(|_| parts.count_a_pull());
    parts.end_at_the_other();
    assert_eq!(parts.average(&rates), None);
}

#[test]
fn a_ten_pull_in_an_unknown_order_counts_with_the_likely_place_of_its_star() {
    let rates = rates();
    let mut parts = of_runs(&[], 20);
    parts.stars_in_a_ten(1, Some(&rates));
    let average = parts.average(&rates).unwrap();
    assert!((average - 15.5).abs() < 0.1, "{average}");
    // With an unknown start it is the beginning.
    let mut parts = Parts::default();
    (0..10).for_each(|_| parts.count_a_pull());
    parts.stars_in_a_ten(1, Some(&rates));
    (0..20).for_each(|_| parts.count_a_pull());
    parts.star();
    assert_eq!(parts.average(&rates), Some(24.5));
}

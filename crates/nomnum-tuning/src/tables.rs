//! Tables: one times table a level, in order, then a review of them all.

use serde::{Deserialize, Serialize};

use super::{MAX_TABLE, Tuning};

/// THE n TIMES TABLE: the products n×1 to n×12. Level 1 plays the
/// `first` table, each level the next, up to the `last`; every level
/// after that draws one of the `review` tables by weight, a different
/// one from the level before. Which wrong numbers a board shows is
/// [`Recipes::tables`](crate::Recipes::tables).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tables {
    /// The table level 1 plays.
    pub first: u32,
    /// The table the last level in order plays, at most [`MAX_TABLE`].
    pub last: u32,
    /// The review after the last table, as (table, weight) pairs, each
    /// table from 2 to [`MAX_TABLE`]. The 1 times table is left out: its
    /// products are the numbers themselves.
    pub review: Vec<(u32, u32)>,
}

impl Default for Tables {
    fn default() -> Self {
        Tables {
            first: 1,
            last: MAX_TABLE,
            // The tables with no last-digit pattern to lean on weigh the
            // most; 2, 5 and 10 the least.
            review: vec![
                (2, 1),
                (3, 2),
                (4, 2),
                (5, 1),
                (6, 3),
                (7, 4),
                (8, 4),
                (9, 4),
                (10, 1),
                (11, 2),
                (12, 4),
            ],
        }
    }
}

impl Tuning {
    /// The table Tables plays at `level` (≥ 1) while the tables still go
    /// in order; `None` once the review has begun.
    pub fn tables_in_order(&self, level: u32) -> Option<u32> {
        let t = &self.tables;
        let table = t.first + level.max(1) - 1;
        (table <= t.last).then_some(table)
    }

    /// The tables Tables may play at `level` (≥ 1), with their weights:
    /// the one its place in the order gives, or the review.
    pub fn tables_choices(&self, level: u32) -> Vec<(u32, u32)> {
        match self.tables_in_order(level) {
            Some(table) => vec![(table, 1)],
            None => self.tables.review.clone(),
        }
    }

    /// Checks the Tables numbers: the order runs from a table of 1 up to
    /// one of [`MAX_TABLE`] at most, and the review has two tables or
    /// more that weigh above 0, each from 2 to [`MAX_TABLE`], so a level
    /// never has to repeat the table before it.
    pub(crate) fn check_tables_mode(&self, bad: &mut Vec<String>) {
        let t = &self.tables;
        if !(1..=MAX_TABLE).contains(&t.first) || !(t.first..=MAX_TABLE).contains(&t.last) {
            bad.push(format!(
                "tables.first and tables.last must run from 1 up to {MAX_TABLE}, first not above last"
            ));
        }
        if t.review.iter().any(|(n, _)| !(2..=MAX_TABLE).contains(n)) {
            bad.push(format!(
                "tables.review: tables must run from 2 to {MAX_TABLE}"
            ));
        }
        if t.review
            .iter()
            .enumerate()
            .any(|(i, (n, _))| t.review[..i].iter().any(|(m, _)| m == n))
        {
            bad.push("tables.review: a table is listed twice".to_string());
        }
        if t.review.iter().filter(|(_, w)| *w > 0).count() < 2 {
            bad.push(
                "tables.review needs two tables or more weighing above 0, \
                 so a level never repeats the one before"
                    .to_string(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Level 1 plays the 1 times table, each level the next, up to level
    /// 12 and the 12 times table; from level 13 the review draws from 2
    /// to 12, the hard tables (7, 8, 9, 12) weighing more than 2, 5, 10.
    #[test]
    fn the_tables_go_in_order_then_review() {
        let t = Tuning::default();
        let order: Vec<Option<u32>> = (1..=13).map(|l| t.tables_in_order(l)).collect();
        let want: Vec<Option<u32>> = (1..=12).map(Some).chain([None]).collect();
        assert_eq!(order, want);
        assert_eq!(t.tables_choices(1), [(1, 1)]);
        assert_eq!(t.tables_choices(12), [(12, 1)]);
        let review = t.tables_choices(13);
        assert_eq!(review, t.tables_choices(40));
        let tables: Vec<u32> = review.iter().map(|(n, _)| *n).collect();
        assert_eq!(tables, (2..=12).collect::<Vec<_>>());
        let weight = |n: u32| review.iter().find(|(m, _)| *m == n).unwrap().1;
        for hard in [7, 8, 9, 12] {
            for easy in [2, 5, 10] {
                assert!(weight(hard) > weight(easy), "{hard} against {easy}");
            }
        }
    }

    /// Tables numbers that can't be played are caught and named.
    #[test]
    fn broken_tables_are_named() {
        let fails = |edit: fn(&mut Tuning), what: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(what);
            assert!(errs.iter().any(|e| e.contains(what)), "{what}: {errs:?}");
        };
        fails(|t| t.tables.first = 0, "tables.first and tables.last");
        fails(|t| t.tables.last = 13, "tables.first and tables.last");
        fails(
            |t| {
                t.tables.first = 5;
                t.tables.last = 4;
            },
            "tables.first and tables.last",
        );
        fails(|t| t.tables.review.push((13, 1)), "tables.review: tables");
        fails(|t| t.tables.review.push((1, 1)), "tables.review: tables");
        fails(|t| t.tables.review.push((7, 1)), "listed twice");
        fails(|t| t.tables.review.truncate(1), "two tables or more");
        fails(
            |t| t.tables.review.iter_mut().skip(1).for_each(|p| p.1 = 0),
            "two tables or more",
        );
        fails(|t| t.recipes.tables.clear(), "recipes.tables is empty");
        fails(
            |t| {
                t.recipes.tables[0]
                    .builders
                    .insert("multiple_near".to_string(), 1);
            },
            "unknown builder \"multiple_near\"",
        );
        let mut t = Tuning::default();
        t.tables.first = 2;
        t.tables.last = 10;
        assert_eq!(t.validate(), Ok(()));
    }
}

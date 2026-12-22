//! Grouping rows so that one model run fits the batch limits.

use std::num::NonZeroUsize;

use crate::infer::rows::token_groups;

const ROW_TOKENS: usize = 1000;
const ROWS: usize = 300;
const WIDEST: usize = 200;
const STRIDE: usize = 7;

fn limit() -> NonZeroUsize {
    NonZeroUsize::new(ROW_TOKENS).expect("not zero")
}

#[test]
fn rows_group_by_token_count_under_the_row_token_limit() {
    let mut tokens = vec![90; 10];
    tokens.extend([30; 20]);
    let groups = token_groups(&tokens, limit());
    assert_eq!(
        groups,
        vec![(10..30).collect::<Vec<_>>(), (0..10).collect()]
    );
}

#[test]
fn every_group_stays_under_the_limit_and_every_row_appears_once() {
    let tokens: Vec<usize> = (0..ROWS).map(|row| 1 + row * STRIDE % WIDEST).collect();
    let groups = token_groups(&tokens, limit());
    let mut seen: Vec<usize> = groups.iter().flatten().copied().collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..tokens.len()).collect::<Vec<_>>());
    for group in &groups {
        let widest = group
            .iter()
            .map(|&row| tokens[row])
            .max()
            .unwrap_or_default();
        assert!(group.len() * widest <= ROW_TOKENS);
    }
}

#[test]
fn a_row_wider_than_the_limit_runs_alone() {
    let tokens = [10, ROW_TOKENS + 1, 10];
    let groups = token_groups(&tokens, limit());
    assert_eq!(groups, vec![vec![0, 2], vec![1]]);
}

#[test]
fn no_rows_make_no_groups() {
    assert!(token_groups(&[], limit()).is_empty());
}

//! Affinity seeds that failed before a fix, replayed with the extended bot
//! up to and including the failing step.

use super::matchup::{Deck, Matchup};
use super::runner::{play, Outcome};
use super::style::Style;

const BOROS_FIRST: Matchup = Matchup {
    first: Deck::BorosEnergy,
    second: Deck::PinnacleAffinity,
};
const TRON_FIRST: Matchup = Matchup {
    first: Deck::EldraziTron,
    second: Deck::PinnacleAffinity,
};
const AFFINITY_FIRST: Matchup = Matchup {
    first: Deck::PinnacleAffinity,
    second: Deck::EldraziTron,
};

fn replays_cleanly(matchup: Matchup, seed: u64, failing_step: u32) {
    let report = play(matchup, seed, Style::Extended, Some(failing_step));
    assert_eq!(report.failure(), None, "{matchup:?} seed {seed}");
    assert!(
        matches!(
            report.outcome,
            Outcome::Stopped | Outcome::Won { .. } | Outcome::Capped
        ),
        "{:?}",
        report.outcome
    );
}

/// CR 602.2b: Claws of Gix was activated with no mana for its {1}, asked
/// which permanent to sacrifice, and then no answer could pay.
#[test]
fn soak_regression_an_unpayable_activation_asks_nothing() {
    replays_cleanly(BOROS_FIRST, 1, 106);
}

/// CR 707.10: a replicate copy of Consign to Memory was counted as a card
/// its controller owns.
#[test]
fn soak_regression_a_spell_copy_is_not_a_card() {
    replays_cleanly(TRON_FIRST, 1, 767);
}

/// CR 510.1c: Shadowspear gave a blocked creature trample, and every
/// answer the bot tried assigned damage past a blocker without lethal
/// damage on both.
#[test]
fn soak_regression_trample_damage_can_all_go_to_the_first_blocker() {
    replays_cleanly(AFFINITY_FIRST, 296, 685);
}

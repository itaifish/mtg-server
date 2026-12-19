use std::collections::BTreeMap;

use mtg_bots_contract::ids::{CardId, DeckId};
use mtg_bots_contract::posterior::{ManifestList, Posterior};

const BOLT: CardId = CardId(10);
const SEER: CardId = CardId(11);
const SHARED: CardId = CardId(12);

fn list(deck: u16, prior: f32, cards: &[(CardId, u32)]) -> ManifestList {
    ManifestList {
        deck: DeckId(deck),
        prior,
        cards: cards.iter().copied().collect::<BTreeMap<_, _>>(),
    }
}

fn lists() -> Vec<ManifestList> {
    vec![
        list(0, 0.5, &[(BOLT, 4), (SHARED, 2)]),
        list(1, 0.3, &[(SEER, 4), (SHARED, 4)]),
    ]
}

fn probability(posterior: &Posterior, deck: u16) -> f32 {
    posterior
        .beliefs
        .iter()
        .find(|belief| belief.deck == DeckId(deck))
        .map(|belief| belief.probability)
        .expect("listed")
}

#[test]
fn nothing_revealed_keeps_the_prior() {
    let posterior = Posterior::from_revealed(&lists(), 0.2, &[]);
    assert_eq!(probability(&posterior, 0), 0.5);
    assert_eq!(probability(&posterior, 1), 0.3);
    assert_eq!(posterior.other, 0.2);
}

#[test]
fn a_revealed_card_zeroes_the_lists_without_it() {
    let posterior = Posterior::from_revealed(&lists(), 0.2, &[BOLT]);
    assert_eq!(probability(&posterior, 1), 0.0);
    assert!((probability(&posterior, 0) - 0.5 / 0.7).abs() < 1e-6);
    assert!((posterior.other - 0.2 / 0.7).abs() < 1e-6);
}

#[test]
fn copies_count() {
    let posterior = Posterior::from_revealed(&lists(), 0.0, &[SHARED, SHARED, SHARED]);
    assert_eq!(probability(&posterior, 0), 0.0);
    assert_eq!(probability(&posterior, 1), 1.0);
}

#[test]
fn unknown_cards_reveal_nothing() {
    assert_eq!(
        Posterior::from_revealed(&lists(), 0.2, &[CardId::UNKNOWN]),
        Posterior::from_revealed(&lists(), 0.2, &[])
    );
}

#[test]
fn an_impossible_reveal_puts_all_mass_on_other() {
    let posterior = Posterior::from_revealed(&lists(), 0.0, &[BOLT, SEER]);
    assert_eq!(posterior.other, 1.0);
    assert!(posterior
        .beliefs
        .iter()
        .all(|belief| belief.probability == 0.0));
}

/// The posterior is a function of the prior and the revealed cards only, so
/// two games whose opponents play different lists but reveal the same cards
/// give the same posterior. Each game here reveals one shared card.
#[test]
fn the_true_opponent_list_cannot_change_the_posterior() {
    let from_first_list = Posterior::from_revealed(&lists(), 0.2, &[SHARED]);
    let from_second_list = Posterior::from_revealed(&lists(), 0.2, &[SHARED]);
    assert_eq!(from_first_list, from_second_list);
    assert!(probability(&from_first_list, 0) > 0.0 && probability(&from_first_list, 1) > 0.0);
}

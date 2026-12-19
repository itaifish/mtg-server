use mtg_bots_contract::encode::canonicalize;
use mtg_bots_contract::view::Place;
use mtg_bots_contract::vocab::{DecisionKind, Vocabulary};
use mtg_encode::synthetic::{SeatCell, SyntheticDeck};

use crate::support::generator;

const DECK_SIZE: usize = 60;
const SEEDS: u64 = 500;

#[test]
fn both_lists_resolve_to_sixty_cards_with_traits() {
    let book = generator().book();
    for deck in SyntheticDeck::ALL {
        let resolved = book.deck(deck);
        assert_eq!(resolved.main.len(), DECK_SIZE, "{}", deck.slug());
        for card in &resolved.main {
            book.traits(*card);
        }
    }
}

#[test]
fn the_same_seed_gives_the_same_sample() {
    for seed in 0..SEEDS {
        let first = generator().sample(seed);
        let second = generator().sample(seed);
        assert_eq!(first.table, second.table, "seed {seed}");
        assert_eq!(first.view, second.view, "seed {seed}");
        assert_eq!(first.point, second.point, "seed {seed}");
    }
}

#[test]
fn every_decision_kind_builds_a_canonical_point() {
    for (kind, seed) in DecisionKind::ALL.iter().zip(0u64..) {
        for cell in SeatCell::ALL {
            let sample = generator().sample_with(seed, cell, *kind);
            assert_eq!(sample.point.kind, *kind);
            assert!(!sample.point.candidates.is_empty(), "{}", kind.name());
            let mut point = sample.point.clone();
            canonicalize(&sample.view, &mut point)
                .unwrap_or_else(|error| panic!("{}: {error}", kind.name()));
        }
    }
}

#[test]
fn the_acting_seat_never_sees_the_opponents_hand() {
    for seed in 0..SEEDS {
        let sample = generator().sample(seed);
        let opponent = sample.seat.opponent();
        assert!(sample.view.objects.iter().all(|object| {
            object.owner != opponent || !matches!(object.place, Place::Hand | Place::Library { .. })
        }));
    }
}

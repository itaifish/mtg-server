use super::matchup::{with_stand_ins, STAND_INS};
use crate::cards::card_by_name;
use crate::cards::tests_decklists::AFFINITY_MAIN;

const MAIN_DECK_SIZE: u32 = 60;

#[test]
fn every_stand_in_replaces_a_card_the_registry_does_not_hold_yet() {
    for (missing, stand_in) in STAND_INS {
        assert!(
            card_by_name(missing).is_none(),
            "{missing} is registered now"
        );
        assert!(card_by_name(stand_in).is_some(), "{stand_in}");
    }
}

#[test]
fn the_stand_ins_keep_the_affinity_deck_at_sixty_registered_cards() {
    let playable = with_stand_ins(&AFFINITY_MAIN);
    let total: u32 = playable.iter().map(|(_, count)| count).sum();
    assert_eq!(total, MAIN_DECK_SIZE);
    assert!(playable
        .iter()
        .all(|(name, _)| card_by_name(name).is_some()));
}

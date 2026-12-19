use super::tests_affinity_support::choose;
use super::tests_support::{add_mana, cast, in_hand, object, ALICE, BOB};
use crate::engine::actions::{pass_priority, play_land};
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::state::GameState;

pub(super) const HERALD: &str = "It That Heralds the End";
pub(super) const BATTLEMAGE: &str = "Wastescape Battlemage";
pub(super) const LINEBREAKER: &str = "Eldrazi Linebreaker";
pub(super) const SIRE: &str = "Sire of Seven Deaths";
pub(super) const CAVERN: &str = "Cavern of Souls";
pub(super) const TERRITORY: &str = "Unclaimed Territory";
pub(super) const COURTYARD: &str = "Secluded Courtyard";
pub(super) const WAIL: &str = "Warping Wail";
pub(super) const SEER: &str = "Thought-Knot Seer";
pub(super) const ELVES: &str = "Llanowar Elves";
pub(super) const BEARS: &str = "Grizzly Bears";
pub(super) const BOLT: &str = "Lightning Bolt";
pub(super) const ELDRAZI: &str = "Eldrazi";
pub(super) const STARTING_LIFE: i32 = 20;

pub(super) fn play(state: &mut GameState, name: &str) -> ObjectId {
    let land = in_hand(state, ALICE, name);
    play_land(state, ALICE, land).unwrap();
    land
}

pub(super) fn eldrazi_land(state: &mut GameState, name: &str) -> ObjectId {
    in_hand(state, ALICE, SEER);
    let land = play(state, name);
    choose(state, ALICE, ELDRAZI);
    land
}

pub(super) fn bob_targets(
    state: &mut GameState,
    name: &str,
    mana: ManaType,
    target: ObjectId,
) -> ObjectId {
    let spell = in_hand(state, BOB, name);
    let mana_value = state.objects[&spell]
        .definition
        .mana_cost
        .as_ref()
        .map_or(0, |cost| cost.mana_value());
    add_mana(state, BOB, mana, mana_value);
    pass_priority(state, ALICE).unwrap();
    cast(state, BOB, spell, vec![object(target)]).unwrap();
    spell
}

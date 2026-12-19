use super::tests_affinity_support::{paid, resolve_all};
use super::tests_support::{
    add_mana, answer, cast, game, in_hand, object, permanent, player, power_toughness, resolve,
    tokens_named, ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::game::card::ObjectId;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const CUTTER: &str = "Cori-Steel Cutter";
const MONK: &str = "Monk";
const EQUIP: usize = 0;

fn cast_bolt_at_bob(state: &mut GameState) {
    let bolt = in_hand(state, ALICE, "Lightning Bolt");
    add_mana(state, ALICE, ManaType::Red, 1);
    cast(state, ALICE, bolt, vec![player(BOB)]).unwrap();
}

/// Alice casts two spells. The flurry trigger of the second resolves and
/// asks whether to attach.
fn second_spell_makes_a_monk(state: &mut GameState) -> ObjectId {
    cast_bolt_at_bob(state);
    resolve_all(state);
    cast_bolt_at_bob(state);
    resolve(state);
    tokens_named(state, MONK)[0]
}

#[test]
fn cori_steel_cutter_makes_no_monk_for_the_first_spell_of_a_turn() {
    let mut state = game();
    permanent(&mut state, ALICE, CUTTER);

    cast_bolt_at_bob(&mut state);
    resolve_all(&mut state);

    assert!(tokens_named(&state, MONK).is_empty());
}

#[test]
fn cori_steel_cutter_makes_a_monk_for_the_second_spell_and_may_attach_to_it() {
    let mut state = game();
    let cutter = permanent(&mut state, ALICE, CUTTER);

    let monk = second_spell_makes_a_monk(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert_eq!(state.equipped_creature(cutter), Some(monk));
    assert_eq!(power_toughness(&state, monk), (2, 2));
    assert!(state.has_effective_keyword(monk, &Keyword::Trample));
    assert!(state.has_effective_keyword(monk, &Keyword::Haste));
    assert!(state.has_effective_keyword(monk, &Keyword::Prowess));
}

#[test]
fn cori_steel_cutter_stays_unattached_when_its_controller_says_no() {
    let mut state = game();
    let cutter = permanent(&mut state, ALICE, CUTTER);

    let monk = second_spell_makes_a_monk(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(false));

    assert_eq!(state.equipped_creature(cutter), None);
    assert_eq!(power_toughness(&state, monk), (1, 1));
}

// CR 702.108a: the token's prowess triggers on the third spell, and
// flurry does not trigger again.
#[test]
fn the_monk_token_has_prowess_and_the_third_spell_makes_no_second_monk() {
    let mut state = game();
    permanent(&mut state, ALICE, CUTTER);
    let monk = second_spell_makes_a_monk(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(false));
    resolve_all(&mut state);

    cast_bolt_at_bob(&mut state);
    resolve_all(&mut state);

    assert_eq!(tokens_named(&state, MONK), vec![monk]);
    assert_eq!(power_toughness(&state, monk), (2, 2));
}

// CR 702.6a
#[test]
fn cori_steel_cutter_equips_for_one_and_a_red() {
    let mut state = game();
    let cutter = permanent(&mut state, ALICE, CUTTER);
    let piker = permanent(&mut state, ALICE, "Goblin Piker");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    activate_ability(
        &mut state,
        ALICE,
        cutter,
        EQUIP,
        vec![object(piker)],
        &[paid(ManaType::Red, 1), paid(ManaType::Red, 1)],
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(state.equipped_creature(cutter), Some(piker));
    assert_eq!(power_toughness(&state, piker), (3, 2));
    assert!(state.has_effective_keyword(piker, &Keyword::Trample));
    assert!(state.has_effective_keyword(piker, &Keyword::Haste));
}

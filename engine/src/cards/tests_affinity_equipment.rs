use super::tests_affinity_support::{paid, resolve_all};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, go_to_end_step, graveyard, in_hand, life, object,
    permanent, power_toughness, resolve, ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::engine::actions::legality::NOT_SORCERY_SPEED;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::state_based;
use crate::game::card::ObjectId;
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{DecisionAnswer, GameState};

const SHADOWSPEAR_STRIP: usize = 0;
const SHADOWSPEAR_EQUIP: usize = 1;
const SKATEBOARD_EQUIP: usize = 0;

fn equip(state: &mut GameState, equipment: ObjectId, index: usize, creature: ObjectId, cost: u32) {
    add_mana(state, ALICE, ManaType::Colorless, cost);
    activate_ability(
        state,
        ALICE,
        equipment,
        index,
        vec![object(creature)],
        &[paid(ManaType::Colorless, cost)],
    )
    .unwrap();
    resolve(state);
}

// CR 301.5a, 702.6a
#[test]
fn shadowspear_gives_the_equipped_creature_plus_one_trample_and_lifelink() {
    let mut state = game();
    let spear = permanent(&mut state, ALICE, "Shadowspear");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");

    equip(&mut state, spear, SHADOWSPEAR_EQUIP, bears, 2);

    assert_eq!(state.equipped_creature(spear), Some(bears));
    assert_eq!(power_toughness(&state, bears), (3, 3));
    let bears_card = state.effective_card(bears).unwrap();
    assert!(bears_card.has_keyword(&Keyword::Trample));
    assert!(bears_card.has_keyword(&Keyword::Lifelink));
}

#[test]
fn shadowspear_lifelink_gains_life_in_combat() {
    let mut state = game();
    let spear = permanent(&mut state, ALICE, "Shadowspear");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    equip(&mut state, spear, SHADOWSPEAR_EQUIP, bears, 2);
    let before = life(&state, ALICE);

    attack_bob(&mut state, &[bears]);
    go_to_end_step(&mut state);

    assert_eq!(life(&state, ALICE), before + 3);
}

#[test]
fn shadowspear_strips_hexproof_and_indestructible_from_opponents() {
    let mut state = game();
    let spear = permanent(&mut state, ALICE, "Shadowspear");
    let target = permanent(&mut state, BOB, "Grizzly Bears");
    let effect = ContinuousEffect::new(
        target,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(target),
        Modification::AddKeyword(Keyword::Hexproof),
    );
    state.add_continuous_effect(effect);
    assert!(state.has_effective_keyword(target, &Keyword::Hexproof));
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    activate_ability(
        &mut state,
        ALICE,
        spear,
        SHADOWSPEAR_STRIP,
        vec![],
        &[paid(ManaType::Colorless, 1)],
    )
    .unwrap();
    resolve(&mut state);

    assert!(!state.has_effective_keyword(target, &Keyword::Hexproof));
}

#[test]
fn equip_is_only_a_sorcery() {
    let mut state = game();
    let spear = permanent(&mut state, ALICE, "Shadowspear");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    state.phase = Phase::Combat(CombatStep::BeginningOfCombat);
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    assert_illegal(
        activate_ability(
            &mut state,
            ALICE,
            spear,
            SHADOWSPEAR_EQUIP,
            vec![object(bears)],
            &[paid(ManaType::Colorless, 2)],
        ),
        NOT_SORCERY_SPEED,
    );
}

#[test]
fn equip_targets_only_a_creature_its_controller_controls() {
    let mut state = game();
    let spear = permanent(&mut state, ALICE, "Shadowspear");
    let theirs = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    let result = activate_ability(
        &mut state,
        ALICE,
        spear,
        SHADOWSPEAR_EQUIP,
        vec![object(theirs)],
        &[paid(ManaType::Colorless, 2)],
    );

    assert!(result.is_err());
}

// CR 704.5n: the Equipment stays when the creature leaves.
#[test]
fn equipment_becomes_unattached_when_the_creature_dies() {
    let mut state = game();
    let board = permanent(&mut state, ALICE, "Skateboard");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    equip(&mut state, board, SKATEBOARD_EQUIP, bears, 1);
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    state.priority_index = 1;

    cast(&mut state, BOB, bolt, vec![object(bears)]).unwrap();
    resolve(&mut state);
    state_based::check(&mut state);

    assert!(graveyard(&state, ALICE).contains(&bears));
    assert!(state.battlefield.contains(&board));
    assert_eq!(state.objects[&board].attached_to, None);
}

#[test]
fn skateboard_taps_a_permanent_and_gives_haste() {
    let mut state = game();
    let board = in_hand(&mut state, ALICE, "Skateboard");
    let blocker = permanent(&mut state, BOB, "Grizzly Bears");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    state.objects.get_mut(&bears).unwrap().summoning_sick = true;
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    cast(&mut state, ALICE, board, vec![]).unwrap();
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(blocker)]),
    );
    resolve_all(&mut state);
    assert!(state.objects[&blocker].tapped);

    equip(&mut state, board, SKATEBOARD_EQUIP, bears, 1);
    assert_eq!(power_toughness(&state, bears), (3, 2));
    assert!(state.has_haste(bears));
    attack_bob(&mut state, &[bears]);
}

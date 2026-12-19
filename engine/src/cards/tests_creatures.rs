use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, go_to_end_step, graveyard, hand, in_hand, in_library,
    life, permanent, player, power_toughness, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::combat::{
    declare_attackers, declare_blockers, ATTACKER_SUMMONING_SICK,
};
use crate::engine::actions::legality::castable_ways;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{cast_spell_with, pass_priority, ActionError};
use crate::game::ability::{Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::continuous::CANT_CAST_SPELLS;
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

pub(super) const STARTING_LIFE: i32 = 20;
const GUIDE_ENERGY: u32 = 3;
const DASH: CastWay = CastWay::Alternative(0);

fn set_energy(state: &mut GameState, player_id: &str, energy: u32) {
    state.get_player_mut(player_id).unwrap().energy = energy;
}

fn energy(state: &GameState, player_id: &str) -> u32 {
    state.get_player(player_id).unwrap().energy
}

fn subtypes(state: &GameState, object_id: ObjectId) -> Vec<String> {
    state.effective_card(object_id).unwrap().subtypes
}

/// A nonbasic land with "{T}: Add {C}."
pub(super) fn colorless_land() -> CardDefinition {
    CardDefinition {
        name: "Test Wastes".into(),
        card_types: vec![CardType::Land],
        abilities: Abilities {
            activated: [(
                ZoneType::Battlefield,
                vec![ActivatedAbility::tap_for(ManaType::Colorless)],
            )]
            .into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn guide_of_souls_gains_life_and_energy_when_another_creature_you_control_enters() {
    let mut state = game();
    permanent(&mut state, ALICE, "Guide of Souls");
    let lions = in_hand(&mut state, ALICE, "Savannah Lions");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, lions, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE + 1);
    assert_eq!(energy(&state, ALICE), 1);
}

#[test]
fn guide_of_souls_makes_an_attacker_an_angel_when_its_controller_pays_energy() {
    let mut state = game();
    permanent(&mut state, ALICE, "Guide of Souls");
    let lions = permanent(&mut state, ALICE, "Savannah Lions");
    set_energy(&mut state, ALICE, GUIDE_ENERGY);

    attack_bob(&mut state, &[lions]);
    resolve(&mut state);
    assert_eq!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::YesNo
    );
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    // CR 603.12: the reflexive ability is on the stack with its target.
    assert_eq!(energy(&state, ALICE), 0);
    assert_eq!(state.stack.len(), 1);
    resolve(&mut state);

    assert_eq!(power_toughness(&state, lions), (4, 3));
    assert_eq!(state.objects[&lions].counter_count(&CounterType::Flying), 1);
    assert!(state.has_effective_keyword(lions, &Keyword::Flying));
    assert_eq!(subtypes(&state, lions), ["Cat", "Angel"]);
}

#[test]
fn guide_of_souls_does_nothing_when_its_controller_does_not_pay() {
    let mut state = game();
    permanent(&mut state, ALICE, "Guide of Souls");
    let lions = permanent(&mut state, ALICE, "Savannah Lions");
    set_energy(&mut state, ALICE, GUIDE_ENERGY);

    attack_bob(&mut state, &[lions]);
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(false));

    assert_eq!(energy(&state, ALICE), GUIDE_ENERGY);
    assert!(state.stack.is_empty());
    assert_eq!(power_toughness(&state, lions), (2, 1));
}

#[test]
fn guide_of_souls_does_not_offer_a_payment_its_controller_cannot_make() {
    let mut state = game();
    permanent(&mut state, ALICE, "Guide of Souls");
    let lions = permanent(&mut state, ALICE, "Savannah Lions");

    attack_bob(&mut state, &[lions]);
    resolve(&mut state);

    assert!(state.pending_decision.is_none());
    assert!(state.stack.is_empty());
}

#[test]
fn voice_of_victory_stops_opponents_from_casting_spells_during_your_turn() {
    let mut state = game();
    permanent(&mut state, ALICE, "Voice of Victory");
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    pass_priority(&mut state, ALICE).unwrap();

    assert_illegal(
        cast(&mut state, BOB, bolt, vec![player(ALICE)]),
        CANT_CAST_SPELLS,
    );

    // On Bob's turn the same spell is legal.
    state.active_player_index = 1;
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
}

#[test]
fn voice_of_victory_mobilizes_two_warriors_that_are_sacrificed_at_the_end_step() {
    let mut state = game();
    let voice = permanent(&mut state, ALICE, "Voice of Victory");

    attack_bob(&mut state, &[voice]);
    resolve(&mut state);

    let warriors = tokens_named(&state, "Warrior");
    assert_eq!(warriors.len(), 2);
    assert!(warriors.iter().all(|id| state.objects[id].tapped));
    assert_eq!(state.combat.as_ref().unwrap().attackers.len(), 3);

    go_to_end_step(&mut state);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 3);
    assert_eq!(tokens_named(&state, "Warrior").len(), 2);
    resolve(&mut state);

    assert!(tokens_named(&state, "Warrior").is_empty());
}

fn cast_ragavan(state: &mut GameState, way: CastWay) -> ObjectId {
    let ragavan = in_hand(state, ALICE, "Ragavan, Nimble Pilferer");
    add_mana(state, ALICE, ManaType::Red, 2);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: ragavan,
            way: Some(way),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
    ragavan
}

fn alice_attacks_with(state: &mut GameState, attacker: ObjectId) -> Result<(), ActionError> {
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let attackers = vec![AttackerInfo {
        object_id: attacker,
        target: AttackTarget::Player(BOB.into()),
    }];
    declare_attackers(state, ALICE, attackers)
}

#[test]
fn ragavan_cast_for_its_mana_cost_has_no_haste() {
    let mut state = game();

    let ragavan = cast_ragavan(&mut state, CastWay::Normal);

    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red),
        1
    );
    assert_illegal(
        alice_attacks_with(&mut state, ragavan),
        ATTACKER_SUMMONING_SICK,
    );
}

#[test]
fn ragavan_dashed_attacks_at_once_steals_a_card_and_returns_to_hand() {
    let mut state = game();
    let library = in_library(&mut state, BOB, &["Plains", "Lightning Bolt"]);
    let bolt = library[1];

    let ragavan = cast_ragavan(&mut state, DASH);
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
    assert!(state.has_haste(ragavan));

    alice_attacks_with(&mut state, ragavan).unwrap();
    resolve(&mut state);
    declare_blockers(&mut state, BOB, vec![]).unwrap();
    resolve(&mut state);

    // CR 510.2: combat damage was dealt, and the ability triggered.
    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);
    assert_eq!(state.stack.len(), 1);
    resolve(&mut state);
    assert!(state.exile.contains(&bolt));

    // "Until end of turn, you may cast that card."
    assert!(castable_ways(&state, ALICE, bolt).is_ok());
    assert!(castable_ways(&state, BOB, bolt).is_err());
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 5);
    assert_eq!(graveyard(&state, BOB), [bolt]);

    go_to_end_step(&mut state);
    resolve(&mut state);
    assert_eq!(hand(&state, ALICE), [ragavan]);
}

#[test]
fn ragavan_asks_how_to_cast_it_when_no_way_is_chosen() {
    let mut state = game();
    let ragavan = in_hand(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, ragavan, vec![]).unwrap();

    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(
        decision.kind,
        DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options: vec!["Mana cost {R}".into(), "Dash {1}{R}".into()],
        }
    );
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![1]));
    assert!(state.stack.contains(&ragavan));
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
}

fn cast_kirk(state: &mut GameState) -> ObjectId {
    let kirk = in_hand(state, ALICE, "Captain James T. Kirk");
    add_mana(state, ALICE, ManaType::Red, 3);
    cast(state, ALICE, kirk, vec![]).unwrap();
    resolve(state);
    kirk
}

#[test]
fn captain_kirk_chooses_one_mode_with_cards_in_hand() {
    let mut state = game();
    in_hand(&mut state, ALICE, "Plains");

    cast_kirk(&mut state);

    let decision = state.pending_decision.as_ref().unwrap();
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseMode { min: 1, max: 1, .. }
    ));
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![1]));
    resolve(&mut state);
    assert_eq!(tokens_named(&state, "Officer").len(), 1);
}

#[test]
fn captain_kirk_chooses_one_or_more_modes_with_no_cards_in_hand() {
    let mut state = game();

    let kirk = cast_kirk(&mut state);

    let decision = state.pending_decision.as_ref().unwrap();
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseMode { min: 1, max: 3, .. }
    ));
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![1, 2]));
    resolve(&mut state);

    let officer = tokens_named(&state, "Officer")[0];
    assert_eq!(power_toughness(&state, kirk), (3, 2));
    assert_eq!(power_toughness(&state, officer), (2, 1));
}

#[test]
fn captain_kirk_attacking_can_discard_a_card_then_draw_a_card() {
    let mut state = game();
    let kirk = permanent(&mut state, ALICE, "Captain James T. Kirk");
    let discarded = in_hand(&mut state, ALICE, "Plains");
    let drawn = in_library(&mut state, ALICE, &["Forest"])[0];

    attack_bob(&mut state, &[kirk]);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    resolve(&mut state);

    assert_eq!(graveyard(&state, ALICE), [discarded]);
    assert_eq!(hand(&state, ALICE), [drawn]);
}

#[test]
fn ocelot_pride_makes_a_cat_at_your_end_step_if_you_gained_life_this_turn() {
    for gained_life in [false, true] {
        let mut state = game();
        let pride = permanent(&mut state, ALICE, "Ocelot Pride");
        if gained_life {
            state.gain_life(ALICE, 1);
        }

        go_to_end_step(&mut state);

        assert_eq!(state.stack.len(), usize::from(gained_life));
        if gained_life {
            resolve(&mut state);
            assert_eq!(tokens_named(&state, "Cat").len(), 1);
        }
        assert!(state.has_effective_keyword(pride, &Keyword::FirstStrike));
        assert!(state.has_effective_keyword(pride, &Keyword::Lifelink));
    }
}

use super::tests_audit_interactions_support::{
    cast_cost, in_zone, ragavan_steals, BOLT_DAMAGE, ESCAPE_EXILED_CARDS, FIRST_MANA_ABILITY,
    KARN_PLUS_ONE, LIQUIMETAL, PYROMANCER_GRAVEYARD_ABILITY, STARTING_LIFE, TREASURE_RED,
    UGIN_MINUS_ELEVEN,
};
use super::tests_support::{
    add_mana, answer, cast, custom_permanent, game, go_to_end_step, in_graveyard, in_hand, life,
    object, permanent, player, resolve, tokens_named, ALICE, BOB,
};
use super::tokens;
use crate::engine::actions::legality::castable_ways;
use crate::engine::actions::{
    activate_ability, activate_mana_ability, cast_spell_with, pass_priority, play_land,
};
use crate::engine::triggers::process_pending_triggers;
use crate::game::card::{CardDefinition, CardInstance, CardType, ObjectId};
use crate::game::casting::{AlternativeCost, CastRequest, CastWay, CastingRules};
use crate::game::mana::{ManaCost, ManaSymbol, ManaType, SymbolPayment};
use crate::game::state::{DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

// CR 605.1a: mana abilities are activated abilities, so Karn stops them.
#[test]
fn karn_stops_an_opponents_treasure() {
    let mut state = game();
    permanent(&mut state, BOB, "Karn, the Great Creator");
    let treasure = custom_permanent(&mut state, ALICE, tokens::treasure().into());

    assert!(activate_mana_ability(&mut state, ALICE, treasure, FIRST_MANA_ABILITY).is_err());
    assert!(state.battlefield.contains(&treasure));
}

#[test]
fn liquimetal_coating_and_karn_stop_an_opponents_land() {
    let mut state = game();
    permanent(&mut state, ALICE, "Karn, the Great Creator");
    let coating = permanent(&mut state, ALICE, "Liquimetal Coating");
    let foundry = permanent(&mut state, BOB, "Sacred Foundry");

    activate_ability(
        &mut state,
        ALICE,
        coating,
        LIQUIMETAL,
        vec![object(foundry)],
        &[],
    )
    .unwrap();
    resolve(&mut state);
    pass_priority(&mut state, ALICE).unwrap();

    assert!(activate_mana_ability(&mut state, BOB, foundry, FIRST_MANA_ABILITY).is_err());
}

// CR 202.3e: off the stack X is 0, so Chalice of the Void has mana value 0
// and Karn's +1 makes it a 0/0.
#[test]
fn karn_animating_chalice_of_the_void_makes_a_zero_zero() {
    let mut state = game();
    let karn = permanent(&mut state, ALICE, "Karn, the Great Creator");
    let chalice = in_hand(&mut state, ALICE, "Chalice of the Void");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: chalice,
            targets: Some(vec![]),
            x: Some(1),
            payment: Some(vec![
                SymbolPayment {
                    paid_with: vec![ManaType::Colorless],
                },
                SymbolPayment {
                    paid_with: vec![ManaType::Colorless],
                },
            ]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    assert_eq!(state.mana_value(chalice), 0);

    activate_ability(
        &mut state,
        ALICE,
        karn,
        KARN_PLUS_ONE,
        vec![object(chalice)],
        &[],
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(in_zone(&state, chalice), Some(ZoneType::Graveyard));
}

// CR 120.3c, 704.5i
#[test]
fn lightning_bolt_kills_karn_after_his_minus_two() {
    let mut state = game();
    let karn = permanent(&mut state, BOB, "Karn, the Great Creator");
    state.objects.get_mut(&karn).unwrap().loyalty_counters = BOLT_DAMAGE;
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![object(karn)]).unwrap();
    resolve(&mut state);

    assert_eq!(in_zone(&state, karn), Some(ZoneType::Graveyard));
}

#[test]
fn galvanic_discharge_removes_loyalty_from_ugin() {
    let mut state = game();
    let ugin = permanent(&mut state, BOB, "Ugin, Eye of the Storms");
    let discharge = in_hand(&mut state, ALICE, "Galvanic Discharge");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, discharge, vec![object(ugin)]).unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Number(3));

    assert_eq!(state.objects[&ugin].loyalty_counters, 4);
}

#[test]
fn ugin_exiles_a_colored_permanent_when_karn_is_cast() {
    let mut state = game();
    permanent(&mut state, ALICE, "Ugin, Eye of the Storms");
    let ragavan = permanent(&mut state, BOB, "Ragavan, Nimble Pilferer");
    let karn = in_hand(&mut state, ALICE, "Karn, the Great Creator");
    add_mana(&mut state, ALICE, ManaType::Colorless, 4);

    cast(&mut state, ALICE, karn, vec![]).unwrap();
    process_pending_triggers(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(ragavan)]),
    );
    resolve(&mut state);

    assert!(state.exile.contains(&ragavan));
}

#[test]
fn ugin_does_not_trigger_on_a_colored_spell() {
    let mut state = game();
    permanent(&mut state, ALICE, "Ugin, Eye of the Storms");
    let ragavan = permanent(&mut state, BOB, "Ragavan, Nimble Pilferer");
    let dismember = in_hand(&mut state, ALICE, "Dismember");
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    cast(&mut state, ALICE, dismember, vec![object(ragavan)]).unwrap();
    process_pending_triggers(&mut state);

    assert!(state.pending_decision.is_none());
    assert_eq!(state.stack.len(), 1);
}

// CR 606.6: a loyalty cost can't remove more counters than there are.
#[test]
fn ugin_minus_eleven_needs_eleven_loyalty() {
    let mut state = game();
    let ugin = permanent(&mut state, ALICE, "Ugin, Eye of the Storms");

    assert!(activate_ability(&mut state, ALICE, ugin, UGIN_MINUS_ELEVEN, vec![], &[]).is_err());
}

// CR 305.7
#[test]
fn blood_moon_makes_eldrazi_temple_and_urzas_tower_tap_only_for_red() {
    let mut state = game();
    permanent(&mut state, BOB, "Blood Moon");
    let temple = permanent(&mut state, ALICE, "Eldrazi Temple");
    let tower = permanent(&mut state, ALICE, "Urza's Tower");
    permanent(&mut state, ALICE, "Urza's Mine");
    permanent(&mut state, ALICE, "Urza's Power Plant");

    activate_mana_ability(&mut state, ALICE, temple, FIRST_MANA_ABILITY).unwrap();
    activate_mana_ability(&mut state, ALICE, tower, FIRST_MANA_ABILITY).unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Red), 2);
    assert_eq!(pool.available(ManaType::Colorless), 0);
}

#[test]
fn blood_moon_stops_ugins_labyrinth_from_imprinting() {
    let mut state = game();
    permanent(&mut state, BOB, "Blood Moon");
    in_hand(&mut state, ALICE, "Ulamog, the Ceaseless Hunger");
    let labyrinth = in_hand(&mut state, ALICE, "Ugin's Labyrinth");

    play_land(&mut state, ALICE, labyrinth).unwrap();
    process_pending_triggers(&mut state);

    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
}

// "Could produce {C}" reads the lands as they are now (CR 106.7).
#[test]
fn obsidian_charmaw_gets_no_reduction_from_tron_lands_under_blood_moon() {
    let mut state = game();
    permanent(&mut state, ALICE, "Blood Moon");
    permanent(&mut state, BOB, "Urza's Tower");
    permanent(&mut state, BOB, "Eldrazi Temple");
    let charmaw = in_hand(&mut state, ALICE, "Obsidian Charmaw");

    assert_eq!(cast_cost(&state, ALICE, charmaw), ["{3}", "{R}", "{R}"]);
}

#[test]
fn obsidian_charmaw_counts_wastes_and_urza_lands_but_not_swamp() {
    let mut state = game();
    permanent(&mut state, BOB, "Wastes");
    permanent(&mut state, BOB, "Urza's Mine");
    permanent(&mut state, BOB, "Swamp");
    let charmaw = in_hand(&mut state, ALICE, "Obsidian Charmaw");

    assert_eq!(cast_cost(&state, ALICE, charmaw), ["{1}", "{R}", "{R}"]);
}

fn escape_creature() -> CardDefinition {
    CardDefinition {
        name: "Test Escaper".into(),
        card_types: vec![CardType::Creature],
        mana_cost: Some(ManaCost {
            symbols: vec![ManaSymbol::Generic(1)],
        }),
        power: Some(1),
        toughness: Some(1),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::escape(
                ManaCost {
                    symbols: vec![ManaSymbol::Generic(1)],
                },
                ESCAPE_EXILED_CARDS,
            )],
            ..Default::default()
        },
        ..Default::default()
    }
}

fn graveyard_card(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = state.new_object_id();
    let card = CardInstance::new(id, owner, definition);
    state.objects.insert(id, card);
    state
        .player_zones
        .get_mut(owner)
        .unwrap()
        .graveyard
        .push(id);
    id
}

// Grafdigger's Cage: "Players can't cast spells from graveyards".
#[test]
fn grafdiggers_cage_stops_an_escape_cast() {
    let mut state = game();
    permanent(&mut state, BOB, "Grafdigger's Cage");
    let fuel = [
        in_graveyard(&mut state, ALICE, "Plains"),
        in_graveyard(&mut state, ALICE, "Mountain"),
    ];
    let escaper = graveyard_card(&mut state, ALICE, escape_creature());
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    let result = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: escaper,
            way: Some(CastWay::Alternative(0)),
            cost_objects: Some(fuel.to_vec()),
            targets: Some(vec![]),
            ..Default::default()
        },
    );

    assert!(result.is_err());
    assert_eq!(in_zone(&state, escaper), Some(ZoneType::Graveyard));
}

// Activating an ability from a graveyard is not casting a spell.
#[test]
fn grafdiggers_cage_allows_seasoned_pyromancers_graveyard_ability() {
    let mut state = game();
    permanent(&mut state, BOB, "Grafdigger's Cage");
    let pyromancer = in_graveyard(&mut state, ALICE, "Seasoned Pyromancer");
    add_mana(&mut state, ALICE, ManaType::Red, 5);

    activate_ability(
        &mut state,
        ALICE,
        pyromancer,
        PYROMANCER_GRAVEYARD_ABILITY,
        vec![],
        &[
            SymbolPayment {
                paid_with: vec![ManaType::Red; 3],
            },
            SymbolPayment {
                paid_with: vec![ManaType::Red],
            },
            SymbolPayment {
                paid_with: vec![ManaType::Red],
            },
        ],
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(tokens_named(&state, "Elemental").len(), 2);
}

#[test]
fn grafdiggers_cage_allows_casting_ragavans_exiled_card() {
    let mut state = game();
    permanent(&mut state, BOB, "Grafdigger's Cage");
    let (_ragavan, bolt) = ragavan_steals(&mut state, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 5);
}

#[test]
fn ragavans_treasure_pays_for_the_exiled_card() {
    let mut state = game();
    let (_ragavan, bolt) = ragavan_steals(&mut state, "Lightning Bolt");
    let treasure = tokens_named(&state, "Treasure")[0];

    activate_mana_ability(&mut state, ALICE, treasure, TREASURE_RED).unwrap();
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 5);
}

// "Until end of turn, you may cast that card."
#[test]
fn ragavans_exiled_card_cannot_be_cast_on_the_next_turn() {
    let mut state = game();
    let (_ragavan, bolt) = ragavan_steals(&mut state, "Lightning Bolt");

    go_to_end_step(&mut state);
    resolve(&mut state);
    resolve(&mut state);

    assert_ne!(state.active_player().id, ALICE);
    assert!(castable_ways(&state, ALICE, bolt).is_err());
}

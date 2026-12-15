use super::spells::CHARGE;
use super::tests_support::{
    add_mana, answer, attack_bob, cast, custom_permanent, game, go_to_end_step, graveyard, hand,
    in_graveyard, in_hand, in_library, life, object, permanent, player, resolve, tokens_named,
    ALICE, BOB,
};
use super::tokens;
use crate::engine::actions::cast::NOT_ENOUGH_MANA;
use crate::engine::actions::combat::declare_blockers;
use crate::engine::actions::legality::castable_ways;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{
    activate_ability, activate_mana_ability, cast_spell_with, check_state_and_triggers,
    pass_priority, play_land,
};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::engine::triggers::process_pending_triggers;
use crate::game::card::{CardDefinition, CardInstance, CardType, ObjectId};
use crate::game::casting::{AlternativeCost, CastRequest, CastWay, CastingRules};
use crate::game::counter::CounterType;
use crate::game::mana::{ManaCost, ManaSymbol, ManaType, SymbolPayment};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const DASH: CastWay = CastWay::Alternative(0);
const STARTING_LIFE: i32 = 20;
const KARN_PLUS_ONE: usize = 0;
const UGIN_MINUS_ELEVEN: usize = 2;
const PYROMANCER_GRAVEYARD_ABILITY: usize = 0;
const BOMBARDMENT: usize = 0;
const LIQUIMETAL: usize = 0;
const FIRST_MANA_ABILITY: usize = 0;
const BOLT_DAMAGE: u32 = 3;
const TREASURE_RED: usize = 3;
const ESCAPE_EXILED_CARDS: u32 = 2;

fn charge() -> CounterType {
    CounterType::Named(CHARGE.into())
}

fn payment(mana: ManaType, amount: u32) -> Vec<SymbolPayment> {
    vec![SymbolPayment {
        paid_with: vec![mana; amount as usize],
    }]
}

/// A Chalice of the Void that is already on the battlefield with `counters`
/// charge counters.
fn chalice(state: &mut GameState, controller: &str, counters: u32) -> ObjectId {
    let id = permanent(state, controller, "Chalice of the Void");
    state
        .objects
        .get_mut(&id)
        .unwrap()
        .add_counters(charge(), counters);
    id
}

fn in_zone(state: &GameState, object_id: ObjectId) -> Option<ZoneType> {
    state.find_zone(object_id).map(|(zone, _)| zone)
}

fn cast_way(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    way: CastWay,
) -> Result<(), crate::engine::actions::ActionError> {
    cast_spell_with(
        state,
        player_id,
        CastRequest {
            object_id,
            way: Some(way),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
}

fn cast_cost(state: &GameState, player_id: &str, object_id: ObjectId) -> Vec<String> {
    for_player(state, player_id)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id: id,
                mana_cost,
                ..
            } if id == object_id => Some(mana_cost.symbol_strings()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("object {object_id} has no cast action"))
}

/// Ragavan, already on the battlefield, hits Bob and exiles the top card of
/// his library. Returns Ragavan and the exiled card.
fn ragavan_steals(state: &mut GameState, top: &str) -> (ObjectId, ObjectId) {
    let stolen = in_library(state, BOB, &["Plains", top])[1];
    let ragavan = permanent(state, ALICE, "Ragavan, Nimble Pilferer");
    attack_bob(state, &[ragavan]);
    resolve(state);
    declare_blockers(state, BOB, vec![]).unwrap();
    resolve(state);
    resolve(state);
    assert!(state.exile.contains(&stolen));
    (ragavan, stolen)
}

// CR 202.3, 702.109a: dash is an alternative cost, so the mana value stays 1.
#[test]
fn chalice_at_one_counters_a_dashed_ragavan() {
    let mut state = game();
    chalice(&mut state, BOB, 1);
    let ragavan = in_hand(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast_way(&mut state, ALICE, ragavan, DASH).unwrap();
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(in_zone(&state, ragavan), Some(ZoneType::Graveyard));
}

#[test]
fn chalice_at_one_lets_ajani_resolve() {
    let mut state = game();
    chalice(&mut state, BOB, 1);
    let ajani = in_hand(&mut state, ALICE, "Ajani, Nacatl Pariah");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast(&mut state, ALICE, ajani, vec![]).unwrap();
    assert_eq!(state.stack.len(), 1);
    resolve(&mut state);

    assert!(state.battlefield.contains(&ajani));
}

#[test]
fn chalice_counters_a_card_cast_from_ragavans_exile() {
    let mut state = game();
    chalice(&mut state, BOB, 1);
    let (_ragavan, bolt) = ragavan_steals(&mut state, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);
    assert_eq!(graveyard(&state, BOB), [bolt]);
}

// CR 202.3e: X is 1 on the stack, so Walking Ballista has mana value 2.
#[test]
fn chalice_at_two_counters_walking_ballista_for_x_one() {
    let mut state = game();
    chalice(&mut state, BOB, 2);
    let ballista = in_hand(&mut state, ALICE, "Walking Ballista");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: ballista,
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
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(in_zone(&state, ballista), Some(ZoneType::Graveyard));
}

#[test]
fn chalice_at_zero_counters_tormods_crypt() {
    let mut state = game();
    chalice(&mut state, BOB, 0);
    let crypt = in_hand(&mut state, ALICE, "Tormod's Crypt");

    cast(&mut state, ALICE, crypt, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(in_zone(&state, crypt), Some(ZoneType::Graveyard));
}

// CR 107.4f, 202.3: Phyrexian mana counts toward mana value however it is paid.
#[test]
fn chalice_at_three_counters_dismember_paid_with_life() {
    let mut state = game();
    chalice(&mut state, ALICE, 3);
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    let dismember = in_hand(&mut state, BOB, "Dismember");
    add_mana(&mut state, BOB, ManaType::Colorless, 1);
    pass_priority(&mut state, ALICE).unwrap();

    cast(&mut state, BOB, dismember, vec![object(bears)]).unwrap();
    assert_eq!(life(&state, BOB), STARTING_LIFE - 4);
    resolve(&mut state);
    resolve(&mut state);

    assert!(state.battlefield.contains(&bears));
    assert_eq!(graveyard(&state, BOB), [dismember]);
}

// CR 601.2f: Trinisphere applies after other cost changes.
#[test]
fn trinisphere_makes_galvanic_discharge_cost_three() {
    let mut state = game();
    permanent(&mut state, BOB, "Trinisphere");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let discharge = in_hand(&mut state, ALICE, "Galvanic Discharge");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    assert_eq!(cast_cost(&state, ALICE, discharge), ["{R}", "{2}"]);
    assert_illegal(
        cast(&mut state, ALICE, discharge, vec![object(bears)]),
        NOT_ENOUGH_MANA,
    );
}

#[test]
fn trinisphere_makes_a_dashed_ragavan_cost_three() {
    let mut state = game();
    permanent(&mut state, BOB, "Trinisphere");
    let ragavan = in_hand(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    assert_illegal(cast_way(&mut state, ALICE, ragavan, DASH), NOT_ENOUGH_MANA);
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    cast_way(&mut state, ALICE, ragavan, DASH).unwrap();
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
}

#[test]
fn trinisphere_makes_kozileks_command_for_zero_cost_three() {
    let mut state = game();
    permanent(&mut state, BOB, "Trinisphere");
    let command = in_hand(&mut state, ALICE, "Kozilek's Command");

    assert_eq!(
        cast_cost(&state, ALICE, command),
        ["{X}", "{C}", "{C}", "{1}"]
    );
}

// CR 101.2: Voice of Victory's prohibition beats an instant's permission.
#[test]
fn voice_of_victory_stops_dismember_and_kozileks_command_on_its_controllers_turn() {
    let mut state = game();
    permanent(&mut state, ALICE, "Voice of Victory");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    let dismember = in_hand(&mut state, BOB, "Dismember");
    let command = in_hand(&mut state, BOB, "Kozilek's Command");
    add_mana(&mut state, BOB, ManaType::Colorless, 4);
    pass_priority(&mut state, ALICE).unwrap();

    assert!(castable_ways(&state, BOB, dismember).is_err());
    assert!(castable_ways(&state, BOB, command).is_err());
    assert!(cast(&mut state, BOB, dismember, vec![object(bears)]).is_err());
}

// CR 603.2c: "whenever you attack" triggers once per combat.
#[test]
fn guide_of_souls_triggers_once_when_two_creatures_attack() {
    let mut state = game();
    permanent(&mut state, ALICE, "Guide of Souls");
    let first = permanent(&mut state, ALICE, "Savannah Lions");
    let second = permanent(&mut state, ALICE, "Grizzly Bears");
    state.get_player_mut(ALICE).unwrap().energy = 6;

    attack_bob(&mut state, &[first, second]);
    process_pending_triggers(&mut state);

    assert_eq!(state.stack.len(), 1);
}

// CR 702.181a: the Warrior tokens enter, so Guide of Souls triggers for each.
#[test]
fn mobilized_warriors_trigger_guide_of_souls() {
    let mut state = game();
    permanent(&mut state, ALICE, "Guide of Souls");
    let voice = permanent(&mut state, ALICE, "Voice of Victory");

    attack_bob(&mut state, &[voice]);
    while !state.stack.is_empty() || state.pending_decision.is_some() {
        if let Some(DecisionKind::OrderObjects { objects }) = state
            .pending_decision
            .as_ref()
            .map(|decision| &decision.kind)
        {
            let order = DecisionAnswer::Order(objects.clone());
            answer(&mut state, ALICE, order);
        } else if state.pending_decision.is_some() {
            answer(&mut state, ALICE, DecisionAnswer::YesNo(false));
        } else {
            resolve(&mut state);
        }
    }

    assert_eq!(tokens_named(&state, "Warrior").len(), 2);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);
    assert_eq!(state.get_player(ALICE).unwrap().energy, 2);
}

// Torpor Orb stops abilities of other permanents that a creature entering
// would trigger, too.
#[test]
fn torpor_orb_stops_guide_of_souls_from_triggering() {
    let mut state = game();
    permanent(&mut state, BOB, "Torpor Orb");
    permanent(&mut state, ALICE, "Guide of Souls");
    let lions = in_hand(&mut state, ALICE, "Savannah Lions");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, lions, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.stack.is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(state.get_player(ALICE).unwrap().energy, 0);
}

#[test]
fn torpor_orb_stops_seasoned_pyromancer_from_triggering() {
    let mut state = game();
    permanent(&mut state, BOB, "Torpor Orb");
    let pyromancer = in_hand(&mut state, ALICE, "Seasoned Pyromancer");
    in_hand(&mut state, ALICE, "Lightning Bolt");
    in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, pyromancer, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
    assert_eq!(hand(&state, ALICE).len(), 2);
}

#[test]
fn torpor_orb_stops_thought_knot_seers_etb_but_not_its_leave_trigger() {
    let mut state = game();
    permanent(&mut state, ALICE, "Torpor Orb");
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let forest = in_library(&mut state, BOB, &["Forest"])[0];
    let seer = in_hand(&mut state, ALICE, "Thought-Knot Seer");
    add_mana(&mut state, ALICE, ManaType::Colorless, 4);

    cast(&mut state, ALICE, seer, vec![]).unwrap();
    resolve(&mut state);
    assert!(state.stack.is_empty());
    assert!(hand(&state, BOB).contains(&bolt));

    state.send_to_graveyard(seer);
    check_state_and_triggers(&mut state);
    resolve(&mut state);
    assert!(hand(&state, BOB).contains(&forest));
}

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

// CR 702.109a: dash returns "the permanent this spell becomes"; a dead
// Ragavan stays in the graveyard.
#[test]
fn a_dashed_ragavan_that_died_stays_in_the_graveyard() {
    let mut state = game();
    let ragavan = in_hand(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    add_mana(&mut state, ALICE, ManaType::Red, 3);
    cast_way(&mut state, ALICE, ragavan, DASH).unwrap();
    resolve(&mut state);
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    cast(&mut state, ALICE, bolt, vec![object(ragavan)]).unwrap();
    resolve(&mut state);
    assert_eq!(in_zone(&state, ragavan), Some(ZoneType::Graveyard));

    go_to_end_step(&mut state);
    while !state.stack.is_empty() {
        resolve(&mut state);
    }

    assert_eq!(in_zone(&state, ragavan), Some(ZoneType::Graveyard));
}

#[test]
fn thought_knot_seer_dying_makes_the_opponent_draw() {
    let mut state = game();
    let forest = in_library(&mut state, BOB, &["Forest"])[0];
    in_library(&mut state, ALICE, &["Plains"]);
    let seer = permanent(&mut state, BOB, "Thought-Knot Seer");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    let discharge = in_hand(&mut state, ALICE, "Galvanic Discharge");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, bolt, vec![object(seer)]).unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, discharge, vec![object(seer)]).unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Number(1));
    process_pending_triggers(&mut state);
    resolve(&mut state);

    assert_eq!(in_zone(&state, seer), Some(ZoneType::Graveyard));
    assert!(hand(&state, ALICE).len() == 1);
    assert!(!hand(&state, BOB).contains(&forest));
}

#[test]
fn celestial_purge_cannot_target_thought_knot_seer() {
    let mut state = game();
    let seer = permanent(&mut state, BOB, "Thought-Knot Seer");
    let purge = in_hand(&mut state, ALICE, "Celestial Purge");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    assert!(cast(&mut state, ALICE, purge, vec![object(seer)]).is_err());
}

#[test]
fn thought_knot_seer_finds_nothing_in_a_hand_of_lands() {
    let mut state = game();
    let plains = in_hand(&mut state, BOB, "Plains");
    let seer = in_hand(&mut state, ALICE, "Thought-Knot Seer");
    add_mana(&mut state, ALICE, ManaType::Colorless, 4);

    cast(&mut state, ALICE, seer, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    if state.pending_decision.is_some() {
        answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    }

    assert!(state.pending_decision.is_none());
    assert!(hand(&state, BOB).contains(&plains));
}

// CR 107.4c: {C} can be paid only with colorless mana.
#[test]
fn kozileks_command_colorless_symbols_reject_red_mana() {
    let mut state = game();
    let command = in_hand(&mut state, ALICE, "Kozilek's Command");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Red, 4);

    let result = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: command,
            modes: Some(vec![0, 2]),
            targets: Some(vec![player(ALICE), object(bears)]),
            x: Some(2),
            ..Default::default()
        },
    );

    assert_illegal(result, NOT_ENOUGH_MANA);
}

// CR 700.4, 614.6: a creature exiled instead of going to the graveyard
// never dies.
#[test]
fn rest_in_peace_stops_ajanis_transform() {
    let mut state = game();
    permanent(&mut state, ALICE, "Rest in Peace");
    let ajani = permanent(&mut state, ALICE, "Ajani, Nacatl Pariah");
    let cat = permanent(&mut state, ALICE, "Savannah Lions");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![object(cat)]).unwrap();
    resolve(&mut state);
    process_pending_triggers(&mut state);

    assert!(state.exile.contains(&cat));
    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
    assert_eq!(
        state.objects[&ajani].definition.name,
        "Ajani, Nacatl Pariah"
    );
}

#[test]
fn goblin_bombardment_sacrificing_a_cat_token_offers_ajanis_transform() {
    let mut state = game();
    let bombardment = permanent(&mut state, ALICE, "Goblin Bombardment");
    let ajani = in_hand(&mut state, ALICE, "Ajani, Nacatl Pariah");
    add_mana(&mut state, ALICE, ManaType::White, 2);
    cast(&mut state, ALICE, ajani, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    let token = tokens_named(&state, "Cat Warrior")[0];

    activate_ability(
        &mut state,
        ALICE,
        bombardment,
        BOMBARDMENT,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    let DecisionKind::ChooseMode { options, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected the sacrifice choice");
    };
    let token_index = options
        .iter()
        .position(|option| option.contains("Cat Warrior"))
        .unwrap_or_else(|| panic!("no Cat Warrior in {options:?}")) as u32;
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![token_index]));
    process_pending_triggers(&mut state);
    while state.pending_decision.is_none() && !state.stack.is_empty() {
        resolve(&mut state);
    }
    assert!(!state.battlefield.contains(&token));

    assert_eq!(
        state.pending_decision.as_ref().map(|d| d.kind.clone()),
        Some(DecisionKind::YesNo)
    );
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    assert_eq!(
        state.objects[&ajani].definition.name,
        "Ajani, Nacatl Avenger"
    );
}

#[test]
fn wrath_of_the_skies_for_zero_pays_stored_energy() {
    let mut state = game();
    state.get_player_mut(ALICE).unwrap().energy = 2;
    let stone = permanent(&mut state, BOB, "Mind Stone");
    let seer = permanent(&mut state, BOB, "Thought-Knot Seer");
    let wrath = in_hand(&mut state, ALICE, "Wrath of the Skies");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wrath,
            targets: Some(vec![]),
            x: Some(0),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Number(2));

    assert_eq!(in_zone(&state, stone), Some(ZoneType::Graveyard));
    assert!(state.battlefield.contains(&seer));
}

// CR 202.3e: Chalice of the Void has mana value 0 on the battlefield.
#[test]
fn prismatic_ending_exiles_chalice_with_one_color() {
    let mut state = game();
    let chalice = chalice(&mut state, BOB, 3);
    let ending = in_hand(&mut state, ALICE, "Prismatic Ending");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: ending,
            targets: Some(vec![object(chalice)]),
            x: Some(0),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&chalice));
}

#[test]
fn disruptor_flute_naming_ragavan_taxes_its_dash_cost() {
    let mut state = game();
    let flute = in_hand(&mut state, BOB, "Disruptor Flute");
    add_mana(&mut state, BOB, ManaType::Colorless, 2);
    pass_priority(&mut state, ALICE).unwrap();
    cast_spell_with(
        &mut state,
        BOB,
        CastRequest {
            object_id: flute,
            payment: Some(payment(ManaType::Colorless, 2)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    while state.pending_decision.is_none() {
        resolve(&mut state);
    }
    let index = match &state.pending_decision.as_ref().unwrap().kind {
        DecisionKind::ChooseMode { options, .. } => options
            .iter()
            .position(|option| option == "Ragavan, Nimble Pilferer")
            .unwrap() as u32,
        other => panic!("expected a name choice, got {other:?}"),
    };
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![index]));
    while !state.stack.is_empty() {
        resolve(&mut state);
    }
    let ragavan = in_hand(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    assert_illegal(cast_way(&mut state, ALICE, ragavan, DASH), NOT_ENOUGH_MANA);
    add_mana(&mut state, ALICE, ManaType::Colorless, 3);
    cast_way(&mut state, ALICE, ragavan, DASH).unwrap();
}

// CR 701.9b: discard as many as you can, then still draw two.
#[test]
fn seasoned_pyromancer_with_one_card_discards_it_and_draws_two() {
    let mut state = game();
    let pyromancer = in_hand(&mut state, ALICE, "Seasoned Pyromancer");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    in_library(&mut state, ALICE, &["Mountain", "Plains"]);
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, pyromancer, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(bolt)]),
        );
    }

    assert_eq!(graveyard(&state, ALICE), [bolt]);
    assert_eq!(hand(&state, ALICE).len(), 2);
    assert_eq!(tokens_named(&state, "Elemental").len(), 1);
}

// CR 702.181a, 506.3: tokens put onto the battlefield attacking were never
// declared as attackers, so Ensnaring Bridge does not remove them.
#[test]
fn ensnaring_bridge_does_not_stop_mobilized_warriors() {
    let mut state = game();
    permanent(&mut state, BOB, "Ensnaring Bridge");
    in_hand(&mut state, BOB, "Plains");
    let voice = permanent(&mut state, ALICE, "Voice of Victory");

    attack_bob(&mut state, &[voice]);
    resolve(&mut state);

    let warriors = tokens_named(&state, "Warrior");
    assert_eq!(warriors.len(), 2);
    let combat = state.combat.as_ref().unwrap();
    assert_eq!(combat.attackers.len(), 3);
}

// Glaring Fleshraker: an Eldrazi Spawn is a colorless creature entering.
#[test]
fn glaring_fleshraker_pings_when_its_spawn_enters() {
    let mut state = game();
    permanent(&mut state, ALICE, "Glaring Fleshraker");
    let karn = in_hand(&mut state, ALICE, "Karn, the Great Creator");
    add_mana(&mut state, ALICE, ManaType::Colorless, 4);

    cast(&mut state, ALICE, karn, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(tokens_named(&state, "Eldrazi Spawn").len(), 1);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
}

#[test]
fn karn_does_not_stop_his_controllers_walking_ballista() {
    let mut state = game();
    permanent(&mut state, ALICE, "Karn, the Great Creator");
    let ballista = permanent(&mut state, ALICE, "Walking Ballista");
    state
        .objects
        .get_mut(&ballista)
        .unwrap()
        .add_counters(CounterType::plus_one_plus_one(), 1);

    activate_ability(&mut state, ALICE, ballista, 1, vec![player(BOB)], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
}

#[test]
fn karn_stops_an_opponents_walking_ballista() {
    let mut state = game();
    permanent(&mut state, BOB, "Karn, the Great Creator");
    let ballista = permanent(&mut state, ALICE, "Walking Ballista");
    state
        .objects
        .get_mut(&ballista)
        .unwrap()
        .add_counters(CounterType::plus_one_plus_one(), 1);

    assert!(activate_ability(&mut state, ALICE, ballista, 1, vec![player(BOB)], &[]).is_err());
}

const KARN_MINUS_TWO: usize = 1;
const KARN_WISH_TARGETS: [&str; 12] = [
    "Walking Ballista",
    "Disruptor Flute",
    "The Filigree Sylex",
    "Extinguisher Battleship",
    "Grafdigger's Cage",
    "Sundering Titan",
    "Liquimetal Coating",
    "Ensnaring Bridge",
    "The Stone Brain",
    "Tormod's Crypt",
    "Torpor Orb",
    "Trinisphere",
];

fn sideboard_card(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let id = in_library(state, owner, &[name])[0];
    let zones = state.player_zones.get_mut(owner).unwrap();
    zones.library.retain(|card| *card != id);
    zones.sideboard.insert(id);
    id
}

#[test]
fn karn_minus_two_offers_every_sideboard_artifact_and_nothing_else() {
    let mut state = game();
    let karn = permanent(&mut state, ALICE, "Karn, the Great Creator");
    let artifacts: Vec<ObjectId> = KARN_WISH_TARGETS
        .iter()
        .map(|name| sideboard_card(&mut state, ALICE, name))
        .collect();
    let plains = sideboard_card(&mut state, ALICE, "Plains");
    let theirs = sideboard_card(&mut state, BOB, "Mind Stone");

    activate_ability(&mut state, ALICE, karn, KARN_MINUS_TWO, vec![], &[]).unwrap();
    resolve(&mut state);

    let DecisionKind::ChooseObjects { legal, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected the wish choice");
    };
    for artifact in &artifacts {
        assert!(legal.contains(&object(*artifact)));
    }
    assert!(!legal.contains(&object(plains)));
    assert!(!legal.contains(&object(theirs)));
}

#[test]
fn eldrazi_temple_mana_pays_for_kozileks_command() {
    let mut state = game();
    let temple = permanent(&mut state, ALICE, "Eldrazi Temple");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let command = in_hand(&mut state, ALICE, "Kozilek's Command");
    activate_mana_ability(&mut state, ALICE, temple, 1).unwrap();
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: command,
            modes: Some(vec![0, 2]),
            targets: Some(vec![player(ALICE), object(bears)]),
            x: Some(2),
            ..Default::default()
        },
    )
    .unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Colorless), 0);
    assert_eq!(state.stack.len(), 1);
}

// CR 702.131b: ascend on a permanent checks continuously for ten permanents.
#[test]
fn ocelot_pride_ascends_with_ten_permanents_and_copies_the_new_cat() {
    let mut state = game();
    permanent(&mut state, ALICE, "Ocelot Pride");
    for _ in 0..9 {
        permanent(&mut state, ALICE, "Plains");
    }
    state.get_player_mut(ALICE).unwrap().life_total += 1;
    let gained = in_hand(&mut state, ALICE, "Healing Salve");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    cast(&mut state, ALICE, gained, vec![player(ALICE)]).unwrap();
    resolve(&mut state);
    check_state_and_triggers(&mut state);

    go_to_end_step(&mut state);
    while !state.stack.is_empty() {
        resolve(&mut state);
    }

    assert_eq!(tokens_named(&state, "Cat").len(), 2);
}

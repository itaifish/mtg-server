use super::tests_support::{
    cast_and_resolve, chosen, creature, free_spell, graveyard, in_hand, in_library, life,
    main_phase_game, object_targets, on_battlefield, pass_all, push_ability, with_trigger, ALICE,
    BOB,
};
use super::{cast_spell, pass_priority};
use crate::game::card::CardType;
use crate::game::counter::CounterType;
use crate::game::effect::{
    Condition, ControllerFilter, Effect, PlayerSpec, Selector, TargetKind, TargetSpec, Value,
};
use crate::game::event::TriggerEvent;
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaCost, ManaSymbol, ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const STARTING_LIFE: i32 = 20;
const LIBRARY_SIZE: usize = 3;
const X_PAID: u32 = 3;

fn each_creature(controller: ControllerFilter) -> Selector {
    Selector::Creatures {
        controller,
        filters: vec![],
    }
}

fn one_energy() -> Effect {
    Effect::GainEnergy {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    }
}

fn energy(state: &GameState, player_id: &str) -> u32 {
    state.get_player(player_id).unwrap().energy
}

#[test]
fn mill_moves_the_top_cards_of_the_library_to_the_graveyard() {
    let mut state = main_phase_game();
    let library = in_library(&mut state, BOB, LIBRARY_SIZE);
    let effect = Effect::Mill {
        count: Value::Constant(2),
        player: PlayerSpec::Opponent,
    };

    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    assert_eq!(state.player_zones[BOB].library, library[..1]);
    assert_eq!(graveyard(&state, BOB), vec![library[2], library[1]]);
}

#[test]
fn mill_stops_at_an_empty_library() {
    let mut state = main_phase_game();
    let library = in_library(&mut state, BOB, 1);
    let effect = Effect::Mill {
        count: Value::Constant(2),
        player: PlayerSpec::Opponent,
    };

    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    assert_eq!(graveyard(&state, BOB), library);
}

#[test]
fn add_mana_fills_the_pool_of_the_controller() {
    let mut state = main_phase_game();
    let effect = Effect::AddMana {
        mana_type: ManaType::Red,
        amount: Value::Constant(2),
        player: PlayerSpec::Controller,
    };

    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Red), 2);
}

#[test]
fn exile_moves_the_target_to_exile() {
    let mut state = main_phase_game();
    let target = on_battlefield(&mut state, BOB, creature(2, 2));
    let effect = Effect::Exile {
        target: chosen(0, TargetKind::Creature),
    };

    cast_and_resolve(&mut state, effect, object_targets(&[target])).unwrap();

    assert!(state.exile.contains(&target));
    assert!(!state.battlefield.contains(&target));
}

#[test]
fn bounce_returns_the_target_to_the_hand_of_its_owner() {
    let mut state = main_phase_game();
    let target = on_battlefield(&mut state, BOB, creature(2, 2));
    let effect = Effect::Bounce {
        target: chosen(0, TargetKind::Creature),
    };

    cast_and_resolve(&mut state, effect, object_targets(&[target])).unwrap();

    assert!(state.is_in_hand(BOB, target));
    assert!(!state.battlefield.contains(&target));
}

#[test]
fn tap_and_untap_change_the_target() {
    let mut state = main_phase_game();
    let target = on_battlefield(&mut state, BOB, creature(2, 2));
    let tap = Effect::Tap {
        target: chosen(0, TargetKind::Creature),
    };
    let untap = Effect::Untap {
        target: chosen(0, TargetKind::Creature),
    };

    cast_and_resolve(&mut state, tap, object_targets(&[target])).unwrap();
    assert!(state.objects[&target].tapped);

    cast_and_resolve(&mut state, untap, object_targets(&[target])).unwrap();
    assert!(!state.objects[&target].tapped);
}

#[test]
fn remove_counters_takes_counters_off_the_target() {
    let mut state = main_phase_game();
    let target = on_battlefield(&mut state, ALICE, creature(2, 2));
    let counter = CounterType::plus_one_plus_one();
    state
        .objects
        .get_mut(&target)
        .unwrap()
        .add_counters(counter.clone(), 3);
    let effect = Effect::RemoveCounters {
        target: chosen(0, TargetKind::Creature),
        counter: counter.clone(),
        count: Value::Constant(2),
    };

    cast_and_resolve(&mut state, effect, object_targets(&[target])).unwrap();

    assert_eq!(state.objects[&target].counter_count(&counter), 1);
}

#[test]
fn counter_puts_the_target_spell_in_the_graveyard_of_its_owner() {
    let mut state = main_phase_game();
    let countered = in_hand(&mut state, ALICE, creature(2, 2));
    cast_spell(&mut state, ALICE, countered, &[], vec![]).unwrap();
    let effect = Effect::Counter {
        target: chosen(0, TargetKind::Spell),
    };
    let counterspell = in_hand(&mut state, BOB, free_spell(CardType::Instant, effect));
    pass_priority(&mut state, ALICE).unwrap();

    cast_spell(
        &mut state,
        BOB,
        counterspell,
        &[],
        object_targets(&[countered]),
    )
    .unwrap();
    pass_all(&mut state).unwrap();

    assert!(state.stack.is_empty());
    assert!(!state.battlefield.contains(&countered));
    assert_eq!(graveyard(&state, ALICE), vec![countered]);
    assert_eq!(graveyard(&state, BOB), vec![counterspell]);
}

#[test]
fn destroy_does_not_move_an_indestructible_permanent() {
    let mut state = main_phase_game();
    let mut definition = creature(2, 2);
    definition.keywords.insert(Keyword::Indestructible, 1);
    let indestructible = on_battlefield(&mut state, BOB, definition);
    let mortal = on_battlefield(&mut state, BOB, creature(2, 2));
    let effect = Effect::Destroy {
        target: TargetSpec::Each(each_creature(ControllerFilter::Any)),
    };

    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    assert!(state.battlefield.contains(&indestructible));
    assert_eq!(graveyard(&state, BOB), vec![mortal]);
}

#[test]
fn damage_from_an_effect_is_a_damage_event() {
    let mut state = main_phase_game();
    let target = on_battlefield(&mut state, BOB, creature(2, 3));
    on_battlefield(
        &mut state,
        ALICE,
        with_trigger(TriggerEvent::DamageDealt, one_energy()),
    );
    let effect = Effect::DealDamage {
        amount: Value::Constant(1),
        target: chosen(0, TargetKind::Creature),
    };

    cast_and_resolve(&mut state, effect, object_targets(&[target])).unwrap();

    assert_eq!(state.objects[&target].damage_marked, 1);
    assert_eq!(state.stack.len(), 1, "the damage triggers abilities");
}

#[test]
fn life_loss_from_an_effect_is_a_life_loss_event() {
    let mut state = main_phase_game();
    on_battlefield(
        &mut state,
        ALICE,
        with_trigger(TriggerEvent::LifeLost, one_energy()),
    );
    let effect = Effect::LoseLife {
        amount: Value::Constant(2),
        player: PlayerSpec::TargetPlayer(0),
    };

    cast_and_resolve(&mut state, effect, vec![SpellTarget::Player(BOB.into())]).unwrap();

    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);
    assert_eq!(state.stack.len(), 1, "the loss of life triggers abilities");
}

#[test]
fn x_is_the_mana_paid_for_the_x_symbol() {
    let mut state = main_phase_game();
    let mut definition = free_spell(
        CardType::Instant,
        Effect::GainLife {
            amount: Value::XValue,
            player: PlayerSpec::Controller,
        },
    );
    definition.mana_cost = Some(ManaCost {
        symbols: vec![ManaSymbol::X],
    });
    let spell = in_hand(&mut state, ALICE, definition);
    state.add_mana(ALICE, ManaType::Green, X_PAID);
    let payment = [SymbolPayment {
        paid_with: vec![ManaType::Green; X_PAID as usize],
    }];

    cast_spell(&mut state, ALICE, spell, &payment, vec![]).unwrap();
    assert_eq!(state.stack.entries()[0].x, X_PAID);
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + X_PAID as i32);
}

#[test]
fn a_count_is_the_number_of_matching_permanents() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, creature(1, 1));
    on_battlefield(&mut state, ALICE, creature(1, 1));
    on_battlefield(&mut state, BOB, creature(1, 1));
    let effect = Effect::GainLife {
        amount: Value::Count(each_creature(ControllerFilter::You)),
        player: PlayerSpec::Controller,
    };

    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);
}

#[test]
fn an_effect_on_each_permanent_reaches_all_that_match() {
    let mut state = main_phase_game();
    let hers = on_battlefield(&mut state, ALICE, creature(1, 1));
    let his = [
        on_battlefield(&mut state, BOB, creature(1, 1)),
        on_battlefield(&mut state, BOB, creature(1, 1)),
    ];
    let effect = Effect::Tap {
        target: TargetSpec::Each(each_creature(ControllerFilter::Opponent)),
    };

    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    assert!(!state.objects[&hers].tapped);
    assert!(his.iter().all(|id| state.objects[id].tapped));
}

#[test]
fn a_conditional_effect_takes_the_branch_its_condition_picks() {
    let mut state = main_phase_game();
    let effect = Effect::Conditional {
        condition: Condition::ControlPermanent(each_creature(ControllerFilter::You)),
        then_effect: Box::new(Effect::GainLife {
            amount: Value::Constant(5),
            player: PlayerSpec::Controller,
        }),
        else_effect: Some(Box::new(one_energy())),
    };

    cast_and_resolve(&mut state, effect.clone(), vec![]).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(energy(&state, ALICE), 1);

    on_battlefield(&mut state, ALICE, creature(1, 1));
    cast_and_resolve(&mut state, effect, vec![]).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 5);
    assert_eq!(energy(&state, ALICE), 1);
}

#[test]
fn counters_do_not_go_on_a_source_that_left_the_battlefield() {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, creature(1, 1));
    let effect = Effect::AddCounters {
        target: TargetSpec::Source,
        counter: CounterType::plus_one_plus_one(),
        count: Value::Constant(1),
    };
    push_ability(&mut state, ALICE, source, effect, vec![]);
    state.send_to_graveyard(source);

    pass_all(&mut state).unwrap();

    assert!(state.stack.is_empty());
    assert!(state.objects[&source].counters.is_empty());
}

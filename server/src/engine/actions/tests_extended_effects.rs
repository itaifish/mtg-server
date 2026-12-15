use super::combat::{declare_attackers, declare_blockers};
use super::tests_support::{
    cast_and_resolve, chosen, creature, free_spell, graveyard, in_hand, in_library, life,
    main_phase_game, object_targets, on_battlefield, pass_all, ALICE, BOB,
};
use super::{cast_spell, resolve_choice};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::effect::extended::{
    EffectMode, ExtendedEffect, ExtendedFilter, ObjectAction, ObjectRef, PlayerCost,
};
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, EndingStep, Phase};
use crate::game::state::tests_helper::{add_watcher, triggers_from};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;

fn gain_life(amount: u32) -> Effect {
    Effect::GainLife {
        amount: Value::Constant(amount),
        player: PlayerSpec::Controller,
    }
}

fn your_creatures() -> TargetSpec {
    TargetSpec::Each(Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![],
    })
}

fn power_toughness(state: &GameState, object_id: ObjectId) -> (i32, i32) {
    let card = state.effective_card(object_id).unwrap();
    (card.power.unwrap(), card.toughness.unwrap())
}

fn end_the_turn(state: &mut GameState) {
    let turn = state.turn_number;
    while state.turn_number == turn {
        pass_all(state).unwrap();
    }
}

fn set_energy(state: &mut GameState, energy: u32) {
    state.get_player_mut(ALICE).unwrap().energy = energy;
}

#[test]
fn a_team_pump_lasts_until_end_of_turn_and_skips_creatures_that_enter_later() {
    let mut state = main_phase_game();
    let present = on_battlefield(&mut state, ALICE, creature(2, 2));
    let pump = ExtendedEffect::Continuous {
        target: your_creatures(),
        layer: Layer::PowerToughnessC,
        modification: Modification::ModifyPT {
            power: 1,
            toughness: 0,
        },
        duration: Duration::UntilEndOfTurn,
    };

    cast_and_resolve(&mut state, pump.into(), vec![]).unwrap();
    let late = on_battlefield(&mut state, ALICE, creature(2, 2));

    // CR 611.2c
    assert_eq!(power_toughness(&state, present), (3, 2));
    assert_eq!(power_toughness(&state, late), (2, 2));

    // CR 514.2
    end_the_turn(&mut state);
    assert_eq!(power_toughness(&state, present), (2, 2));
}

#[test]
fn a_power_and_toughness_change_can_kill_and_ends_with_the_turn() {
    let mut state = main_phase_game();
    let small = on_battlefield(&mut state, BOB, creature(2, 2));
    let big = on_battlefield(&mut state, BOB, creature(4, 4));
    let shrink = |index| Effect::ModifyPowerToughness {
        target: chosen(index, TargetKind::Creature),
        power: -2,
        toughness: -2,
    };
    let effect = Effect::Sequence(vec![shrink(0), shrink(1)]);

    cast_and_resolve(&mut state, effect, object_targets(&[small, big])).unwrap();

    // CR 704.5f
    assert_eq!(graveyard(&state, BOB), [small]);
    assert_eq!(power_toughness(&state, big), (2, 2));
    end_the_turn(&mut state);
    assert_eq!(power_toughness(&state, big), (4, 4));
}

#[test]
fn a_delayed_trigger_resolves_at_the_beginning_of_the_next_end_step() {
    let mut state = main_phase_game();
    let delayed = ExtendedEffect::DelayedTrigger {
        trigger: TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        filters: vec![],
        effect: gain_life(2),
        description: "At the beginning of the next end step, you gain 2 life.".into(),
    };

    in_library(&mut state, BOB, 1);
    cast_and_resolve(&mut state, delayed.into(), vec![]).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    while state.phase != Phase::Ending(EndingStep::End) {
        pass_all(&mut state).unwrap();
    }

    assert_eq!(state.stack.len(), 1);
    pass_all(&mut state).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);

    // CR 603.7b: it does not trigger again on the next turn.
    end_the_turn(&mut state);
    end_the_turn(&mut state);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);
}

fn may_pay_energy_to_gain_life() -> Effect {
    ExtendedEffect::MayPay {
        cost: PlayerCost::Energy(2),
        then: gain_life(5),
        description: "When you do, you gain 5 life.".into(),
    }
    .into()
}

#[test]
fn a_paid_optional_cost_makes_a_reflexive_trigger() {
    let mut state = main_phase_game();
    set_energy(&mut state, 2);

    cast_and_resolve(&mut state, may_pay_energy_to_gain_life(), vec![]).unwrap();
    assert_eq!(
        state.pending_decision.as_ref().unwrap().prompt,
        "Pay {E}{E}?"
    );
    resolve_choice(&mut state, ALICE, true).unwrap();

    // CR 603.12: a new ability on the stack, not part of the first effect.
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(state.stack.len(), 1);
    pass_all(&mut state).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 5);
    assert_eq!(state.get_player(ALICE).unwrap().energy, 0);
}

#[test]
fn a_declined_optional_cost_makes_no_trigger() {
    let mut state = main_phase_game();
    set_energy(&mut state, 2);

    cast_and_resolve(&mut state, may_pay_energy_to_gain_life(), vec![]).unwrap();
    resolve_choice(&mut state, ALICE, false).unwrap();

    assert!(state.stack.is_empty());
    assert_eq!(state.get_player(ALICE).unwrap().energy, 2);
}

#[test]
fn a_life_payment_can_be_the_optional_cost() {
    let mut state = main_phase_game();
    let effect = ExtendedEffect::MayPay {
        cost: PlayerCost::Life(3),
        then: Effect::DrawCards {
            count: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
        description: "When you do, draw a card.".into(),
    };
    let drawn = in_library(&mut state, ALICE, 1)[0];

    cast_and_resolve(&mut state, effect.into(), vec![]).unwrap();
    resolve_choice(&mut state, ALICE, true).unwrap();
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE - 3);
    assert!(state.is_in_hand(ALICE, drawn));
}

#[test]
fn any_amount_of_energy_with_none_to_pay_is_zero() {
    let mut state = main_phase_game();
    let effect = ExtendedEffect::PayAnyAmountOfEnergy {
        then: Effect::GainLife {
            amount: Value::XValue,
            player: PlayerSpec::Controller,
        },
    };

    cast_and_resolve(&mut state, effect.into(), vec![]).unwrap();
    assert_eq!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseNumber { min: 0, max: 0 }
    );
    resolve_choice(&mut state, ALICE, DecisionAnswer::Number(0)).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert!(state.pending_decision.is_none());
}

fn modes(min: u32, max: u32) -> Effect {
    let mode = |amount: u32| EffectMode {
        label: format!("You gain {amount} life."),
        effect: gain_life(amount),
    };
    ExtendedEffect::ChooseModes {
        min,
        max,
        modes: vec![mode(1), mode(2)],
    }
    .into()
}

#[test]
fn modes_of_an_effect_are_chosen_as_it_resolves() {
    let mut state = main_phase_game();

    cast_and_resolve(&mut state, modes(1, 1), vec![]).unwrap();
    assert_eq!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options: vec!["You gain 1 life.".into(), "You gain 2 life.".into()],
        }
    );
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![1])).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);
}

#[test]
fn an_effect_that_takes_every_mode_asks_nothing() {
    let mut state = main_phase_game();

    cast_and_resolve(&mut state, modes(2, 2), vec![]).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 3);
}

fn indestructible(state: &mut GameState, owner: &str) -> ObjectId {
    let id = on_battlefield(state, owner, creature(2, 2));
    state.add_continuous_effect(ContinuousEffect::new(
        id,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(id),
        Modification::AddKeyword(Keyword::Indestructible),
    ));
    id
}

#[test]
fn destroy_leaves_a_permanent_that_an_effect_made_indestructible() {
    let mut state = main_phase_game();
    let target = indestructible(&mut state, BOB);
    let destroy = Effect::Destroy {
        target: chosen(0, TargetKind::Creature),
    };

    cast_and_resolve(&mut state, destroy, object_targets(&[target])).unwrap();

    // CR 702.12b
    assert!(state.battlefield.contains(&target));
}

#[test]
fn a_sacrifice_takes_an_indestructible_permanent() {
    let mut state = main_phase_game();
    let mine = indestructible(&mut state, ALICE);
    let sacrifice = ExtendedEffect::Sacrifice {
        target: your_creatures(),
    };

    cast_and_resolve(&mut state, sacrifice.into(), vec![]).unwrap();

    // CR 701.21a: a sacrifice is not destruction.
    assert!(graveyard(&state, ALICE).contains(&mine));
}

#[test]
fn scry_puts_the_chosen_cards_on_the_bottom_and_keeps_the_others_on_top() {
    let mut state = main_phase_game();
    let library = in_library(&mut state, ALICE, 3);
    let scry = ExtendedEffect::Scry {
        count: Value::Constant(2),
        player: PlayerSpec::Controller,
    };

    cast_and_resolve(&mut state, scry.into(), vec![]).unwrap();
    assert_eq!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseObjects {
            min: 0,
            max: 2,
            legal: object_targets(&[library[2], library[1]]),
            reveal_hidden: true,
            allow_repeats: false,
        }
    );
    let bottom = DecisionAnswer::Objects(object_targets(&[library[2]]));
    resolve_choice(&mut state, ALICE, bottom).unwrap();

    assert_eq!(
        state.player_zones[ALICE].library,
        [library[2], library[0], library[1]]
    );
}

#[test]
fn scry_with_an_empty_library_asks_nothing() {
    let mut state = main_phase_game();
    let scry = ExtendedEffect::Scry {
        count: Value::Constant(2),
        player: PlayerSpec::Controller,
    };

    cast_and_resolve(&mut state, scry.into(), vec![]).unwrap();

    assert!(state.pending_decision.is_none());
}

#[test]
fn a_hand_with_no_card_that_matches_gives_no_choice() {
    let mut state = main_phase_game();
    let land = CardDefinition {
        card_types: vec![CardType::Land],
        ..Default::default()
    };
    in_hand(&mut state, BOB, land);
    let nonland = Filter::Extended(ExtendedFilter::Not(Box::new(Filter::Extended(
        ExtendedFilter::CardType(CardType::Land),
    ))));
    let effect = ExtendedEffect::ChooseFromHand {
        player: PlayerSpec::Opponent,
        filters: vec![nonland],
        destination: ZoneType::Exile,
    };

    cast_and_resolve(&mut state, effect.into(), vec![]).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.exile.is_empty());
}

#[test]
fn a_spell_that_is_countered_goes_to_the_graveyard_without_resolving() {
    let mut state = main_phase_game();
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Instant, gain_life(5)),
    );
    cast_spell(&mut state, ALICE, spell, &[], vec![]).unwrap();
    let counter = ExtendedEffect::CounterSpell {
        spell: ObjectRef::Spec(chosen(0, TargetKind::Spell)),
    };

    cast_and_resolve(&mut state, counter.into(), object_targets(&[spell])).unwrap();

    // CR 701.6a
    assert!(state.stack.is_empty());
    assert!(graveyard(&state, ALICE).contains(&spell));
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn an_effect_on_named_permanents_skips_one_that_left_and_came_back() {
    let mut state = main_phase_game();
    let stays = on_battlefield(&mut state, ALICE, creature(1, 1));
    let blinks = on_battlefield(&mut state, ALICE, creature(1, 1));
    let objects = [stays, blinks]
        .iter()
        .filter_map(|id| state.object_epoch(*id))
        .collect();
    state.move_object(blinks, ZoneType::Exile);
    state.move_object(blinks, ZoneType::Battlefield);
    let sacrifice = ExtendedEffect::OnObjects {
        objects,
        action: ObjectAction::Sacrifice,
    };

    cast_and_resolve(&mut state, sacrifice.into(), vec![]).unwrap();

    // CR 400.7
    assert!(graveyard(&state, ALICE).contains(&stays));
    assert!(state.battlefield.contains(&blinks));
}

#[test]
fn a_player_an_effect_stops_cannot_cast_spells_for_the_rest_of_the_turn() {
    let mut state = main_phase_game();
    let effect = ExtendedEffect::PlayerCantCastSpells {
        player: PlayerSpec::Controller,
    };
    in_library(&mut state, BOB, 1);
    cast_and_resolve(&mut state, effect.into(), vec![]).unwrap();
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Instant, gain_life(1)),
    );

    assert!(cast_spell(&mut state, ALICE, spell, &[], vec![]).is_err());

    end_the_turn(&mut state);
    end_the_turn(&mut state);
    cast_spell(&mut state, ALICE, spell, &[], vec![]).unwrap();
}

#[test]
fn a_dies_watcher_triggers_for_a_creature_and_not_for_another_permanent() {
    let mut state = main_phase_game();
    let dies = TriggerEvent::ZoneTransition {
        from: ZoneType::Battlefield,
        to: ZoneType::Graveyard,
    };
    let is_creature = TriggerFilter::ObjectMatches(vec![Filter::Extended(
        ExtendedFilter::CardType(CardType::Creature),
    )]);
    let watcher = add_watcher(&mut state, ALICE, dies, vec![is_creature]);
    let victim = on_battlefield(&mut state, BOB, creature(1, 1));
    let enchantment = on_battlefield(
        &mut state,
        BOB,
        CardDefinition {
            card_types: vec![CardType::Enchantment],
            ..Default::default()
        },
    );
    let damage = Effect::DealDamage {
        amount: Value::Constant(1),
        target: chosen(0, TargetKind::Creature),
    };

    cast_and_resolve(&mut state, damage, object_targets(&[victim])).unwrap();
    assert_eq!(state.stack.len(), 1);
    pass_all(&mut state).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 1);

    state.send_to_graveyard(enchantment);
    assert_eq!(triggers_from(&state, watcher), 0);
}

#[test]
fn one_or_more_creatures_dealing_combat_damage_triggers_once_in_a_real_combat() {
    let mut state = main_phase_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::DamageDealt,
        vec![
            TriggerFilter::IsCombatDamage,
            TriggerFilter::DamageTargetIsPlayer,
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::OncePerStep,
        ],
    );
    let attackers: Vec<AttackerInfo> = (0..2)
        .map(|_| AttackerInfo {
            object_id: on_battlefield(&mut state, ALICE, creature(2, 2)),
            target: AttackTarget::Player(BOB.into()),
        })
        .collect();
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);

    declare_attackers(&mut state, ALICE, attackers).unwrap();
    pass_all(&mut state).unwrap();
    declare_blockers(&mut state, BOB, vec![]).unwrap();
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, BOB), STARTING_LIFE - 4);
    assert_eq!(state.stack.len(), 1);
    assert_eq!(state.stack.entries()[0].source_id(), watcher);
}

#[test]
fn a_whenever_you_gain_life_ability_triggers_for_each_life_gain() {
    let mut state = main_phase_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::LifeGained,
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
    );

    cast_and_resolve(
        &mut state,
        Effect::Sequence(vec![gain_life(1), gain_life(1)]),
        vec![],
    )
    .unwrap();

    assert_eq!(state.stack.len(), 2);
    assert!(state
        .stack
        .entries()
        .iter()
        .all(|entry| entry.source_id() == watcher));
}

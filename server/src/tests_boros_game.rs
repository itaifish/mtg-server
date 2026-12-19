//! A deterministic Boros Energy mirror played to completion through the
//! engine's action functions. Both libraries are stacked, nobody blocks, and
//! each player casts what their lands pay for, so the game always ends the
//! same way.

use mtg_engine::engine::actions::combat::{declare_attackers, declare_blockers};
use mtg_engine::engine::actions::{
    activate_mana_ability, cast_spell_with, pass_priority, play_land, resolve_choice,
};
use mtg_engine::game::ability::{MOUNTAIN, PLAINS};
use mtg_engine::game::card::{CardType, ObjectId, PlayerId};
use mtg_engine::game::casting::{CastRequest, CastWay};
use mtg_engine::game::effect::target_requirements;
use mtg_engine::game::keyword::Keyword;
use mtg_engine::game::mana::{Color, ManaSymbol};
use mtg_engine::game::phases_and_steps::{CombatStep, Phase};
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::tests_helper::{stack_library, two_player_game};
use mtg_engine::game::state::{
    AttackTarget, AttackerInfo, DecisionAnswer, DecisionKind, GameState, GameStatus,
};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const OPENING_HAND: usize = 7;
const MAX_TURNS: u32 = 30;
/// Neither player can win before each has had a few turns to deploy.
const MIN_TURNS: u32 = 4;
/// More engine steps than any one turn of this game takes.
const MAX_STEPS_PER_PHASE: usize = 500;
const BASIC_LAND_MANA_ABILITY: usize = 0;

/// The first seven cards are the opening hand, then one card a turn.
const STACKED_LIBRARY: [&str; 30] = [
    "Mountain",
    "Ragavan, Nimble Pilferer",
    "Plains",
    "Guide of Souls",
    "Lightning Bolt",
    "Mountain",
    "Voice of Victory",
    "Plains",
    "Lightning Bolt",
    "Ajani, Nacatl Pariah",
    "Mountain",
    "Lightning Bolt",
    "Plains",
    "Lightning Bolt",
    "Mountain",
    "Voice of Victory",
    "Plains",
    "Guide of Souls",
    "Mountain",
    "Lightning Bolt",
    "Plains",
    "Ajani, Nacatl Pariah",
    "Mountain",
    "Lightning Bolt",
    "Plains",
    "Ragavan, Nimble Pilferer",
    "Mountain",
    "Lightning Bolt",
    "Plains",
    "Voice of Victory",
];

fn opponent_of(player_id: &str) -> &'static str {
    if player_id == ALICE {
        BOB
    } else {
        ALICE
    }
}

fn new_game() -> GameState {
    let mut state = two_player_game();
    for player_id in [ALICE, BOB] {
        stack_library(&mut state, player_id, &STACKED_LIBRARY);
        for _ in 0..OPENING_HAND {
            state.draw_card(player_id);
        }
    }
    state
}

fn is_over(state: &GameState) -> bool {
    state.status == GameStatus::Finished
}

/// Answers the pending decision the same way every time: yes, the most
/// energy, the first modes, and objects with the opponent first.
fn answer_decision(state: &mut GameState) {
    let Some(decision) = state.pending_decision.clone() else {
        return;
    };
    let decider = decision.player_id.clone();
    let answer = match decision.kind {
        DecisionKind::YesNo => DecisionAnswer::YesNo(true),
        DecisionKind::ChooseNumber { max, .. } => DecisionAnswer::Number(max),
        DecisionKind::ChooseMode { min, .. } => DecisionAnswer::Modes((0..min.max(1)).collect()),
        DecisionKind::OrderObjects { objects } => DecisionAnswer::Order(objects),
        DecisionKind::ChooseObjects { min, legal, .. } => {
            let opponent = SpellTarget::Player(opponent_of(&decider).into());
            let mut ordered: Vec<SpellTarget> = legal
                .iter()
                .filter(|target| **target == opponent)
                .cloned()
                .collect();
            ordered.extend(legal.into_iter().filter(|target| *target != opponent));
            ordered.truncate(min.max(1) as usize);
            DecisionAnswer::Objects(ordered)
        }
    };
    resolve_choice(state, &decider, answer).expect("the scripted answer is legal");
}

fn waiting_for_blockers(state: &GameState) -> bool {
    state.phase == Phase::Combat(CombatStep::DeclareBlockers)
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| !combat.attackers.is_empty() && !combat.blockers_declared)
}

/// Takes one step of the game: a decision, a declaration of no blockers, or
/// a pass by the player with priority.
fn step(state: &mut GameState) {
    if state.pending_decision.is_some() {
        answer_decision(state);
    } else if waiting_for_blockers(state) {
        let defender = opponent_of(&state.active_player().id);
        declare_blockers(state, defender, vec![]).expect("no blocks is legal");
    } else {
        let player_id = state.priority_player().id.clone();
        pass_priority(state, &player_id).expect("passing is legal");
    }
}

/// Resolves the stack and every decision without leaving the step.
fn settle(state: &mut GameState) {
    for _ in 0..MAX_STEPS_PER_PHASE {
        if is_over(state) {
            return;
        }
        if state.pending_decision.is_some() {
            answer_decision(state);
        } else if state.stack.is_empty() && state.pending_triggers.is_empty() {
            return;
        } else {
            step(state);
        }
    }
    panic!("the stack never emptied");
}

fn advance_until(state: &mut GameState, reached: impl Fn(&GameState) -> bool) {
    for _ in 0..MAX_STEPS_PER_PHASE {
        if is_over(state) || (reached(state) && state.pending_decision.is_none()) {
            return;
        }
        step(state);
    }
    panic!("the game never reached the wanted step");
}

fn hand_of(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    state.player_zones[player_id].hand.iter().copied().collect()
}

fn has_type(state: &GameState, object_id: ObjectId, card_type: CardType) -> bool {
    state
        .objects
        .get(&object_id)
        .is_some_and(|card| card.definition.card_types.contains(&card_type))
}

fn play_a_land(state: &mut GameState, player_id: &str) {
    let land = hand_of(state, player_id)
        .into_iter()
        .find(|card| has_type(state, *card, CardType::Land));
    if let Some(land) = land {
        play_land(state, player_id, land).expect("the first land of the turn is legal");
        settle(state);
    }
}

fn untapped_lands(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            let card = &state.objects[id];
            card.controller() == player_id
                && !card.tapped
                && card.definition.card_types.contains(&CardType::Land)
        })
        .collect()
}

fn land_type_for(color: Color) -> Option<&'static str> {
    match color {
        Color::White => Some(PLAINS),
        Color::Red => Some(MOUNTAIN),
        Color::Blue | Color::Black | Color::Green => None,
    }
}

/// The untapped lands that pay for `card`, or `None` if they can't.
fn lands_paying_for(state: &GameState, player_id: &str, card: ObjectId) -> Option<Vec<ObjectId>> {
    let cost = state.objects[&card].definition.mana_cost.clone()?;
    let mut available = untapped_lands(state, player_id);
    let mut chosen = vec![];
    let mut generic = 0;
    for symbol in &cost.symbols {
        match symbol {
            ManaSymbol::Colored(color) => {
                let land_type = land_type_for(*color)?;
                let index = available.iter().position(|land| {
                    state.objects[land]
                        .definition
                        .subtypes
                        .iter()
                        .any(|subtype| subtype == land_type)
                })?;
                chosen.push(available.remove(index));
            }
            ManaSymbol::Generic(amount) => generic += *amount as usize,
            _ => return None,
        }
    }
    if available.len() < generic {
        return None;
    }
    chosen.extend(available.into_iter().take(generic));
    Some(chosen)
}

fn targets_for(state: &GameState, player_id: &str, card: ObjectId) -> Vec<SpellTarget> {
    let needs_target = state.objects[&card]
        .definition
        .spell_effect
        .as_ref()
        .is_some_and(|effect| !target_requirements(effect).is_empty());
    if needs_target {
        vec![SpellTarget::Player(opponent_of(player_id).into())]
    } else {
        vec![]
    }
}

/// Casts the first spell in hand that the untapped lands pay for. Returns
/// false when there is none.
fn cast_one_spell(state: &mut GameState, player_id: &str) -> bool {
    let castable = hand_of(state, player_id)
        .into_iter()
        .filter(|card| !has_type(state, *card, CardType::Land))
        .find_map(|card| Some((card, lands_paying_for(state, player_id, card)?)));
    let Some((card, lands)) = castable else {
        return false;
    };
    for land in lands {
        activate_mana_ability(state, player_id, land, BASIC_LAND_MANA_ABILITY)
            .expect("a basic land taps for mana");
    }
    let targets = targets_for(state, player_id, card);
    cast_spell_with(
        state,
        player_id,
        CastRequest {
            object_id: card,
            targets: Some(targets),
            way: Some(CastWay::Normal),
            ..Default::default()
        },
    )
    .expect("the scripted spell is castable");
    settle(state);
    true
}

fn attackers_of(state: &GameState, player_id: &str) -> Vec<AttackerInfo> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            let card = &state.objects[id];
            card.controller() == player_id
                && !card.tapped
                && state.effective_card(*id).is_some_and(|effective| {
                    effective.is_creature()
                        && (!card.summoning_sick || effective.has_keyword(&Keyword::Haste))
                })
        })
        .map(|object_id| AttackerInfo {
            object_id,
            target: AttackTarget::Player(opponent_of(player_id).into()),
        })
        .collect()
}

fn take_turn(state: &mut GameState) {
    let player_id: PlayerId = state.active_player().id.clone();
    let turn = state.turn_number;

    advance_until(state, |state| state.phase == Phase::PrecombatMain);
    play_a_land(state, &player_id);
    while !is_over(state) && cast_one_spell(state, &player_id) {}

    advance_until(state, |state| {
        state.phase == Phase::Combat(CombatStep::DeclareAttackers)
    });
    if !is_over(state) {
        let attackers = attackers_of(state, &player_id);
        declare_attackers(state, &player_id, attackers).expect("the attack is legal");
        settle(state);
    }

    advance_until(state, |state| state.turn_number > turn);
}

#[test]
fn a_stacked_boros_mirror_ends_with_the_player_who_went_first_winning() {
    let mut state = new_game();

    while !is_over(&state) {
        assert!(state.turn_number <= MAX_TURNS, "the game did not end");
        take_turn(&mut state);
    }

    let alice = state.get_player(ALICE).unwrap();
    let bob = state.get_player(BOB).unwrap();
    assert!(bob.has_lost, "Bob should lose the race");
    assert!(!alice.has_lost);
    assert!(bob.life_total <= 0);
    assert!(
        state.turn_number > MIN_TURNS,
        "both players had time to deploy"
    );
    assert_eq!(state.living_turn_order, [ALICE]);
}

#[test]
fn the_stacked_boros_mirror_is_the_same_game_every_time() {
    let play = || {
        let mut state = new_game();
        while !is_over(&state) && state.turn_number <= MAX_TURNS {
            take_turn(&mut state);
        }
        (
            state.turn_number,
            state.action_count,
            state.players[0].life_total,
        )
    };

    assert_eq!(play(), play());
}

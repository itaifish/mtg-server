use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::bot::{Bot, BotAction};
use super::coverage::Line;
use super::decisions::{is_wish, wish_answer};
use super::matchup::{new_lobby, Deck, Matchup, SEATS};
use super::style::Style;
use crate::engine::actions::activate_ability;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, on_battlefield, pass_all};
use crate::game::card::CardInstance;
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::phases_and_steps::Phase;
use crate::game::stack::SpellTarget;
use crate::game::state::{AnswerContinuation, DecisionAnswer, GameStatus};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const KARN_MINUS_TWO: usize = 1;

#[test]
fn the_extended_bot_reveals_a_kept_card_from_the_opening_hand() {
    let mut lobby = new_lobby(
        Matchup {
            first: Deck::EldraziTron,
            second: Deck::BorosEnergy,
        },
        1,
        Style::Classic,
    );
    let state = &mut lobby.state;
    let definition = crate::cards::card_by_name("Devourer of Destiny")
        .unwrap()
        .clone();
    let devourer = state.new_object_id();
    state
        .objects
        .insert(devourer, CardInstance::new(devourer, SEATS[1], definition));
    state
        .player_zones
        .get_mut(SEATS[1])
        .unwrap()
        .hand
        .insert(devourer);
    state.status = GameStatus::InProgress;
    state.turn_number = 1;
    state.phase = Phase::Beginning(crate::game::phases_and_steps::BeginningStep::Untap);
    for seat in SEATS {
        let opening_hand = state.player_zones[seat].hand.clone();
        let player = state.get_player_mut(seat).unwrap();
        player.pregame.has_kept = true;
        player.pregame.opening_hand = opening_hand;
    }
    let mut bot = Bot::new(1, Style::Extended);

    let action = bot.step(state).unwrap();

    assert!(matches!(action, Some(BotAction::Reveal { .. })));
    assert!(state.opening_hand_revealed.contains(&devourer));
    assert_eq!(bot.coverage.lines[&Line::OpeningHandReveal], 1);
}

#[test]
fn the_extended_bot_casts_a_split_card_fused_at_legal_targets() {
    let mut state = main_phase_game();
    let wear = in_hand(
        &mut state,
        ALICE,
        crate::cards::card_by_name("Wear // Tear").unwrap().clone(),
    );
    let artifact = on_battlefield(
        &mut state,
        BOB,
        crate::cards::card_by_name("Mind Stone").unwrap().clone(),
    );
    let enchantment = on_battlefield(
        &mut state,
        BOB,
        crate::cards::card_by_name("Blood Moon").unwrap().clone(),
    );
    for mana_type in [
        crate::game::mana::ManaType::Colorless,
        crate::game::mana::ManaType::Red,
        crate::game::mana::ManaType::White,
    ] {
        state
            .get_player_mut(ALICE)
            .unwrap()
            .mana_pool
            .add(mana_type, 3);
    }
    let mut bot = Bot::new(0, Style::Extended);

    crate::engine::actions::cast_spell_with(
        &mut state,
        ALICE,
        crate::game::casting::CastRequest {
            object_id: wear,
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    let decision = state.pending_decision.clone().unwrap();
    let answer = bot.cast_answer(&state, &decision).unwrap();
    assert_eq!(answer, DecisionAnswer::Modes(vec![2]));
    crate::engine::actions::resolve_choice(&mut state, ALICE, answer).unwrap();

    let decision = state.pending_decision.clone().unwrap();
    let answer = bot.cast_answer(&state, &decision).unwrap();
    assert_eq!(
        answer,
        DecisionAnswer::Objects(vec![
            SpellTarget::Object(artifact),
            SpellTarget::Object(enchantment),
        ])
    );
    crate::engine::actions::resolve_choice(&mut state, ALICE, answer).unwrap();
    bot.coverage.observe_stack(&state);

    assert!(state.stack.contains(&wear));
    assert_eq!(bot.coverage.lines[&Line::Fused], 1);
    assert!(bot.coverage.played.contains("Wear // Tear"));
}

#[test]
fn karn_minus_two_wish_is_a_choice_the_bot_can_take() {
    let mut state = main_phase_game();
    let karn = on_battlefield(
        &mut state,
        ALICE,
        crate::cards::card_by_name("Karn, the Great Creator")
            .unwrap()
            .clone(),
    );
    let sideboarded = crate::cards::card_by_name("Ensnaring Bridge")
        .unwrap()
        .clone();
    let bridge = state.new_object_id();
    state
        .objects
        .insert(bridge, CardInstance::new(bridge, ALICE, sideboarded));
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .sideboard
        .insert(bridge);

    activate_ability(&mut state, ALICE, karn, KARN_MINUS_TWO, vec![], &[]).unwrap();
    pass_all(&mut state).unwrap();
    let decision = state.pending_decision.clone().unwrap();

    assert!(is_wish(&decision));
    let mut rng = ChaCha8Rng::seed_from_u64(0);
    let answer = wish_answer(&mut rng, &decision).unwrap();
    let mut bot = Bot::new(0, Style::Extended);
    bot.coverage.observe_wish(&state, &answer);
    assert_eq!(bot.coverage.lines[&Line::WishFromSideboard], 1);
    assert!(bot.coverage.wished.contains("Ensnaring Bridge"));
    assert!(matches!(
        decision.continuation.answer,
        AnswerContinuation::Extended(ExtendedAnswer::WishForArtifact)
    ));
}

#[test]
fn the_classic_bot_does_not_reveal_from_the_opening_hand() {
    let mut lobby = new_lobby(
        Matchup {
            first: Deck::EldraziTron,
            second: Deck::EldraziTron,
        },
        2,
        Style::Classic,
    );
    let state = &mut lobby.state;
    let definition = crate::cards::card_by_name("Devourer of Destiny")
        .unwrap()
        .clone();
    let devourer = state.new_object_id();
    state
        .objects
        .insert(devourer, CardInstance::new(devourer, SEATS[0], definition));
    state
        .player_zones
        .get_mut(SEATS[0])
        .unwrap()
        .hand
        .insert(devourer);
    state.status = GameStatus::InProgress;
    state.turn_number = 1;
    state.phase = Phase::Beginning(crate::game::phases_and_steps::BeginningStep::Untap);
    for seat in SEATS {
        let opening_hand = state.player_zones[seat].hand.clone();
        let player = state.get_player_mut(seat).unwrap();
        player.pregame.has_kept = true;
        player.pregame.opening_hand = opening_hand;
    }
    let mut bot = Bot::new(2, Style::Classic);

    let action = bot.step(state).unwrap();

    assert!(!matches!(action, Some(BotAction::Reveal { .. })));
    assert!(state.opening_hand_revealed.is_empty());
}

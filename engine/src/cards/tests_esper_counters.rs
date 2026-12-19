use super::tests_esper_support::{alice_has_priority, bobs_turn};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, cast, definition, game, graveyard, in_hand, object, permanent, player,
    power_toughness, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::tests_support::in_hand as custom_in_hand;
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::CastingRules;
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaType};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const LIES: &str = "No More Lies";
const SERENADE: &str = "Strix Serenade";
const BEARS: &str = "Grizzly Bears";
const BOLT: &str = "Lightning Bolt";
const BIRD: &str = "Bird";
const LIES_TAX: usize = 3;

fn bob_casts(state: &mut GameState, name: &str, mana: &[(ManaType, u32)]) -> ObjectId {
    let spell = in_hand(state, BOB, name);
    for (mana_type, amount) in mana {
        add_mana(state, BOB, *mana_type, *amount);
    }
    bobs_turn(state);
    let targets = if name == BOLT {
        vec![player(ALICE)]
    } else {
        vec![]
    };
    cast(state, BOB, spell, targets).unwrap();
    alice_has_priority(state);
    spell
}

fn alice_casts(state: &mut GameState, name: &str, target: ObjectId) -> ObjectId {
    let spell = in_hand(state, ALICE, name);
    add_mana(state, ALICE, ManaType::White, 1);
    add_mana(state, ALICE, ManaType::Blue, 1);
    cast(state, ALICE, spell, vec![object(target)]).unwrap();
    spell
}

fn uncounterable_bears() -> CardDefinition {
    CardDefinition {
        casting: CastingRules {
            cant_be_countered: true,
            ..Default::default()
        },
        ..definition(BEARS)
    }
}

fn bob_casts_uncounterable_bears(state: &mut GameState) -> ObjectId {
    let bears = custom_in_hand(state, BOB, uncounterable_bears());
    add_mana(state, BOB, ManaType::Green, 2);
    bobs_turn(state);
    cast(state, BOB, bears, vec![]).unwrap();
    alice_has_priority(state);
    bears
}

#[test]
fn no_more_lies_exiles_a_spell_whose_controller_cannot_pay() {
    let mut state = game();
    let bolt = bob_casts(&mut state, BOLT, &[(ManaType::Red, 1)]);

    let lies = alice_casts(&mut state, LIES, bolt);
    resolve(&mut state);

    assert!(state.pending_decision.is_none(), "Bob can't pay {{3}}");
    assert!(state.exile.contains(&bolt));
    assert!(graveyard(&state, BOB).is_empty());
    assert_eq!(graveyard(&state, ALICE), vec![lies]);
}

#[test]
fn no_more_lies_exiles_a_spell_whose_controller_declines_to_pay() {
    let mut state = game();
    for _ in 0..LIES_TAX {
        permanent(&mut state, BOB, "Mountain");
    }
    let bolt = bob_casts(&mut state, BOLT, &[(ManaType::Red, 1)]);

    alice_casts(&mut state, LIES, bolt);
    resolve(&mut state);
    let decision = state.pending_decision.as_ref().expect("Bob may pay");
    assert_eq!(decision.player_id, BOB);
    assert!(matches!(decision.kind, DecisionKind::YesNo));
    answer(&mut state, BOB, DecisionAnswer::YesNo(false));

    assert!(state.exile.contains(&bolt));
    assert!(graveyard(&state, BOB).is_empty());
}

#[test]
fn no_more_lies_leaves_a_spell_whose_controller_pays_three() {
    let mut state = game();
    for _ in 0..LIES_TAX {
        permanent(&mut state, BOB, "Mountain");
    }
    let bears = bob_casts(&mut state, BEARS, &[(ManaType::Green, 2)]);

    alice_casts(&mut state, LIES, bears);
    resolve(&mut state);
    answer(&mut state, BOB, DecisionAnswer::YesNo(true));
    settle(&mut state);

    assert!(state.battlefield.contains(&bears));
    assert!(state.exile.is_empty());
    let tapped = state
        .battlefield
        .iter()
        .filter(|id| state.objects[*id].tapped)
        .count();
    assert_eq!(tapped, LIES_TAX);
}

// CR 101.2: the spell stays on the stack and goes nowhere.
#[test]
fn no_more_lies_does_not_exile_a_spell_that_cannot_be_countered() {
    let mut state = game();
    let bears = bob_casts_uncounterable_bears(&mut state);

    alice_casts(&mut state, LIES, bears);
    resolve(&mut state);
    assert!(state.stack.contains(&bears));
    settle(&mut state);

    assert!(state.battlefield.contains(&bears));
    assert!(state.exile.is_empty());
}

#[test]
fn strix_serenade_counters_a_creature_spell_and_its_controller_creates_a_bird() {
    let mut state = game();
    let bears = bob_casts(&mut state, BEARS, &[(ManaType::Green, 2)]);

    let serenade = alice_casts(&mut state, SERENADE, bears);
    settle(&mut state);

    assert_eq!(graveyard(&state, BOB), vec![bears]);
    assert_eq!(graveyard(&state, ALICE), vec![serenade]);
    let birds = tokens_named(&state, BIRD);
    assert_eq!(birds.len(), 1);
    let bird = birds[0];
    assert_eq!(state.objects[&bird].controller(), BOB);
    assert_eq!(power_toughness(&state, bird), (2, 2));
    let effective = state.effective_card(bird).unwrap();
    assert!(effective.has_keyword(&Keyword::Flying));
    assert_eq!(effective.colors, vec![Color::Blue]);
    assert_eq!(effective.card_types, vec![CardType::Creature]);
    assert_eq!(effective.subtypes, vec![BIRD.to_string()]);
}

#[test]
fn strix_serenade_counters_an_artifact_spell_and_a_planeswalker_spell() {
    for (name, mana) in [
        ("Mishra's Bauble", vec![]),
        (
            "Teferi, Time Raveler",
            vec![(ManaType::White, 2), (ManaType::Blue, 1)],
        ),
    ] {
        let mut state = game();
        let spell = bob_casts(&mut state, name, &mana);

        alice_casts(&mut state, SERENADE, spell);
        settle(&mut state);

        assert_eq!(graveyard(&state, BOB), vec![spell], "{name}");
        assert_eq!(tokens_named(&state, BIRD).len(), 1, "{name}");
    }
}

#[test]
fn strix_serenade_cannot_target_an_instant_spell() {
    let mut state = game();
    let bolt = bob_casts(&mut state, BOLT, &[(ManaType::Red, 1)]);
    let serenade = in_hand(&mut state, ALICE, SERENADE);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    let result = cast(&mut state, ALICE, serenade, vec![object(bolt)]);

    assert!(result.is_err());
    assert!(!state.stack.contains(&serenade));
}

// CR 101.2: the spell stays, and its controller still creates the token.
#[test]
fn strix_serenade_gives_a_bird_for_a_spell_that_cannot_be_countered() {
    let mut state = game();
    let bears = bob_casts_uncounterable_bears(&mut state);

    alice_casts(&mut state, SERENADE, bears);
    settle(&mut state);

    assert!(state.battlefield.contains(&bears));
    assert_eq!(tokens_named(&state, BIRD).len(), 1);
}

// CR 608.2b: the target left the stack, so Strix Serenade does nothing.
#[test]
fn strix_serenade_creates_no_bird_when_its_target_is_gone() {
    let mut state = game();
    let bears = bob_casts(&mut state, BEARS, &[(ManaType::Green, 2)]);
    alice_casts(&mut state, SERENADE, bears);
    let counterspell = in_hand(&mut state, ALICE, "Counterspell");
    add_mana(&mut state, ALICE, ManaType::Blue, 2);
    cast(&mut state, ALICE, counterspell, vec![object(bears)]).unwrap();

    settle(&mut state);

    assert_eq!(graveyard(&state, BOB), vec![bears]);
    assert!(tokens_named(&state, BIRD).is_empty());
}

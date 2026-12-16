use super::tests_support::{
    add_mana, attack_bob, cast, game, in_library, object, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::combat::declare_blockers;
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

/// "Exile target creature you control, then return it to the battlefield
/// under its owner's control."
const STOLEN_SPELL: &str = "Ephemerate";

struct Theft {
    state: GameState,
    ragavan: ObjectId,
    spell: ObjectId,
    bobs_creature: ObjectId,
}

/// Alice's Ragavan hits Bob and exiles the spell from the top of his
/// library, so Alice may cast it this turn. Each player controls one
/// creature, and Alice has the mana for the spell.
fn alice_steals_the_spell() -> Theft {
    let mut state = game();
    let spell = in_library(&mut state, BOB, &["Plains", STOLEN_SPELL])[1];
    let bobs_creature = permanent(&mut state, BOB, "Grizzly Bears");
    let ragavan = permanent(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    attack_bob(&mut state, &[ragavan]);
    resolve(&mut state);
    declare_blockers(&mut state, BOB, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    assert!(state.exile.contains(&spell));
    add_mana(&mut state, ALICE, ManaType::White, 1);
    Theft {
        state,
        ragavan,
        spell,
        bobs_creature,
    }
}

/// The legal targets of each target of the player's cast action for the
/// spell.
fn listed_targets(state: &GameState, player_id: &str, spell: ObjectId) -> Vec<Vec<SpellTarget>> {
    for_player(state, player_id)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                ..
            } if object_id == spell => Some(
                target_requirements
                    .into_iter()
                    .map(|requirement| requirement.legal_targets)
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_else(|| panic!("object {spell} has no cast action"))
}

// The greedy HTTP player cast an Ephemerate that Ragavan exiled and chose
// the creature of the card's owner, because the cast action listed only
// the kind CREATURE.
#[test]
fn a_stolen_spell_lists_only_the_creatures_of_the_player_who_casts_it() {
    let theft = alice_steals_the_spell();

    let listed = listed_targets(&theft.state, ALICE, theft.spell);

    assert_eq!(listed, vec![vec![object(theft.ragavan)]]);
}

#[test]
fn the_cast_refuses_a_creature_that_the_action_does_not_list() {
    let mut theft = alice_steals_the_spell();

    let result = cast(
        &mut theft.state,
        ALICE,
        theft.spell,
        vec![object(theft.bobs_creature)],
    );

    assert_illegal(result, ILLEGAL_TARGET);
}

#[test]
fn the_cast_accepts_each_target_that_the_action_lists() {
    let theft = alice_steals_the_spell();

    for targets in listed_targets(&theft.state, ALICE, theft.spell) {
        for target in targets {
            let mut trial = theft.state.clone();
            cast(&mut trial, ALICE, theft.spell, vec![target]).unwrap();
        }
    }
}

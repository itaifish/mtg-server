use super::tests_support::{object, ALICE, BOB};
use crate::deck::loader::{load_deck, load_sideboard, DeckEntry};
use crate::engine::actions::combat::{declare_attackers, declare_blockers};
use crate::engine::actions::{activate_mana_ability, cast_spell_with, pass_priority, play_land};
use crate::engine::triggers::process_pending_triggers;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::{add_to_hand, stack_library, two_player_game};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, GameStatus};

const MAIN_DECK: [(&str, u32); 20] = [
    ("All Is Dust", 1),
    ("Chalice of the Void", 1),
    ("Trinisphere", 1),
    ("Dismember", 2),
    ("Expedition Map", 4),
    ("Ugin, Eye of the Storms", 4),
    ("Karn, the Great Creator", 4),
    ("Kozilek's Command", 4),
    ("Mind Stone", 4),
    ("Ulamog, the Ceaseless Hunger", 2),
    ("Glaring Fleshraker", 3),
    ("Devourer of Destiny", 4),
    ("Thought-Knot Seer", 4),
    ("Swamp", 1),
    ("Wastes", 1),
    ("Ugin's Labyrinth", 4),
    ("Urza's Mine", 4),
    ("Urza's Power Plant", 4),
    ("Eldrazi Temple", 4),
    ("Urza's Tower", 4),
];

const SIDEBOARD: [(&str, u32); 12] = [
    ("Walking Ballista", 1),
    ("Disruptor Flute", 4),
    ("The Filigree Sylex", 1),
    ("Extinguisher Battleship", 1),
    ("Grafdigger's Cage", 1),
    ("Sundering Titan", 1),
    ("Liquimetal Coating", 1),
    ("Ensnaring Bridge", 1),
    ("The Stone Brain", 1),
    ("Tormod's Crypt", 1),
    ("Torpor Orb", 1),
    ("Trinisphere", 1),
];

fn entries(deck: &[(&str, u32)]) -> Vec<DeckEntry> {
    deck.iter()
        .map(|(name, count)| DeckEntry {
            card_name: (*name).into(),
            count: *count,
        })
        .collect()
}

fn hand(state: &mut crate::game::state::GameState, player: &str, names: &[&str]) -> Vec<ObjectId> {
    state.player_zones.get_mut(player).unwrap().hand.clear();
    names
        .iter()
        .map(|name| add_to_hand(state, name, player))
        .collect()
}

fn tap_land(state: &mut crate::game::state::GameState, player: &str, land: ObjectId, index: usize) {
    activate_mana_ability(state, player, land, index).unwrap_or_else(|error| {
        panic!(
            "tapping {} ({land}) at {index}: {error:?}",
            state.objects[&land].definition.name
        )
    });
}

/// CR 103 and 500: two Tron decks, stacked so Alice assembles Tron first.
/// The game runs through real turns, casts Ulamog, and attacks Bob twice.
#[test]
fn tron_mirror_stacked_game_runs_to_a_winner() {
    let mut state = two_player_game();
    for player in [ALICE, BOB] {
        load_deck(&mut state, player, &entries(&MAIN_DECK)).unwrap();
        load_sideboard(&mut state, player, &entries(&SIDEBOARD)).unwrap();
        stack_library(&mut state, player, &vec!["Wastes"; 60]);
    }
    assert_eq!(state.player_zones[ALICE].sideboard.len(), 15);

    let alice_lands = hand(
        &mut state,
        ALICE,
        &[
            "Urza's Mine",
            "Urza's Power Plant",
            "Urza's Tower",
            "Eldrazi Temple",
            "Wastes",
            "Ulamog, the Ceaseless Hunger",
        ],
    );
    let bob_lands = hand(
        &mut state,
        BOB,
        &[
            "Urza's Mine",
            "Urza's Power Plant",
            "Urza's Tower",
            "Eldrazi Temple",
            "Wastes",
            "Ulamog, the Ceaseless Hunger",
        ],
    );

    state.phase = Phase::PrecombatMain;
    let mut alice_land_drops = 0;
    let mut bob_land_drops = 0;
    let mut ulamog = None;
    let mut attacks = 0;
    let mut steps = 0;

    while state.status != GameStatus::Finished {
        steps += 1;
        assert!(
            steps < 2_000,
            "the scripted game did not finish: turn {} phase {:?} pending={:?} stack={}",
            state.turn_number,
            state.phase,
            state.pending_decision.as_ref().map(|d| &d.kind),
            state.stack.len()
        );

        if state.phase == Phase::PrecombatMain && state.active_player().id == ALICE {
            if alice_land_drops < alice_lands.len() - 1 {
                if state.lands_played_this_turn == 0 {
                    let land = alice_lands[alice_land_drops];
                    play_land(&mut state, ALICE, land).unwrap();
                    alice_land_drops += 1;
                    continue;
                }
            } else if ulamog.is_none() {
                tap_land(&mut state, ALICE, alice_lands[0], 0);
                tap_land(&mut state, ALICE, alice_lands[1], 0);
                tap_land(&mut state, ALICE, alice_lands[2], 0);
                tap_land(&mut state, ALICE, alice_lands[3], 1);
                tap_land(&mut state, ALICE, alice_lands[4], 0);
                let spell = alice_lands[5];
                cast_spell_with(
                    &mut state,
                    ALICE,
                    CastRequest {
                        object_id: spell,
                        targets: Some(vec![]),
                        ..Default::default()
                    },
                )
                .unwrap();
                process_pending_triggers(&mut state);
                let answer = state
                    .pending_decision
                    .as_ref()
                    .map(|_| {
                        DecisionAnswer::Objects(vec![object(bob_lands[0]), object(bob_lands[1])])
                    })
                    .unwrap_or(DecisionAnswer::Objects(vec![]));
                crate::engine::actions::resolve_choice(&mut state, ALICE, answer).unwrap();
                ulamog = Some(spell);
                continue;
            }
        }

        if state.phase == Phase::PrecombatMain
            && state.active_player().id == BOB
            && bob_land_drops < bob_lands.len() - 1
            && state.lands_played_this_turn == 0
        {
            play_land(&mut state, BOB, bob_lands[bob_land_drops]).unwrap();
            bob_land_drops += 1;
            continue;
        }

        if state.phase == Phase::Combat(CombatStep::DeclareAttackers)
            && state.active_player().id == ALICE
            && state.combat.is_none()
        {
            if let Some(attacker) = ulamog {
                if !state.objects[&attacker].summoning_sick {
                    declare_attackers(
                        &mut state,
                        ALICE,
                        vec![AttackerInfo {
                            object_id: attacker,
                            target: AttackTarget::Player(BOB.into()),
                        }],
                    )
                    .unwrap();
                    attacks += 1;
                    continue;
                }
            }
        }

        if state.phase == Phase::Combat(CombatStep::DeclareBlockers)
            && state
                .combat
                .as_ref()
                .is_some_and(|combat| !combat.attackers.is_empty() && !combat.blockers_declared)
        {
            declare_blockers(&mut state, BOB, vec![]).unwrap();
            continue;
        }

        let priority_player = state.priority_player().id.clone();
        pass_priority(&mut state, &priority_player).unwrap();
    }

    assert_eq!(state.status, GameStatus::Finished);
    assert!(state.get_player(BOB).unwrap().has_lost);
    assert!(state.get_player(BOB).unwrap().life_total <= 0);
    assert!(attacks >= 2, "Ulamog should attack twice, got {attacks}");
    assert_eq!(ulamog.map(|id| state.battlefield.contains(&id)), Some(true));
}

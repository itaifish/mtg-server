use super::tests_decklists::{entries, TRON_MAIN, TRON_SIDEBOARD};
use super::tests_support::{object, ALICE, BOB};
use crate::deck::loader::{load_deck, load_sideboard};
use crate::engine::actions::combat::{declare_attackers, declare_blockers};
use crate::engine::actions::{
    activate_mana_ability, cast_spell_with, pass_priority, play_land, resolve_choice,
};
use crate::engine::triggers::process_pending_triggers;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::{add_to_hand, stack_library, two_player_game};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, GameState, GameStatus};

fn hand(state: &mut GameState, player: &str, names: &[&str]) -> Vec<ObjectId> {
    state.player_zones.get_mut(player).unwrap().hand.clear();
    names
        .iter()
        .map(|name| add_to_hand(state, name, player))
        .collect()
}

fn tap_land(state: &mut GameState, player: &str, land: ObjectId, index: usize) {
    activate_mana_ability(state, player, land, index).unwrap_or_else(|error| {
        panic!(
            "tapping {} ({land}) at {index}: {error:?}",
            state.objects[&land].definition.name
        )
    });
}

const TRON_HAND: [&str; 6] = [
    "Urza's Mine",
    "Urza's Power Plant",
    "Urza's Tower",
    "Eldrazi Temple",
    "Wastes",
    "Ulamog, the Ceaseless Hunger",
];
const STEP_LIMIT: u32 = 2_000;

/// The scripted choices of both players. Each step acts for one player and
/// returns whether it did. Otherwise the player with priority passes.
struct TronScript {
    alice_lands: Vec<ObjectId>,
    bob_lands: Vec<ObjectId>,
    alice_land_drops: usize,
    bob_land_drops: usize,
    ulamog: Option<ObjectId>,
    attacks: u32,
}

impl TronScript {
    fn act(&mut self, state: &mut GameState) -> bool {
        self.alice_main_phase(state)
            || self.bob_main_phase(state)
            || self.alice_attacks(state)
            || bob_declares_no_blockers(state)
    }

    fn alice_main_phase(&mut self, state: &mut GameState) -> bool {
        if state.phase != Phase::PrecombatMain || state.active_player().id != ALICE {
            return false;
        }
        if self.alice_land_drops < self.alice_lands.len() - 1 {
            if state.lands_played_this_turn != 0 {
                return false;
            }
            let land = self.alice_lands[self.alice_land_drops];
            play_land(state, ALICE, land).unwrap();
            self.alice_land_drops += 1;
            return true;
        }
        if self.ulamog.is_some() {
            return false;
        }
        self.cast_ulamog(state);
        true
    }

    fn cast_ulamog(&mut self, state: &mut GameState) {
        tap_land(state, ALICE, self.alice_lands[0], 0);
        tap_land(state, ALICE, self.alice_lands[1], 0);
        tap_land(state, ALICE, self.alice_lands[2], 0);
        tap_land(state, ALICE, self.alice_lands[3], 1);
        tap_land(state, ALICE, self.alice_lands[4], 0);
        let spell = self.alice_lands[5];
        cast_spell_with(
            state,
            ALICE,
            CastRequest {
                object_id: spell,
                targets: Some(vec![]),
                ..Default::default()
            },
        )
        .unwrap();
        process_pending_triggers(state);
        let answer = state
            .pending_decision
            .as_ref()
            .map(|_| {
                DecisionAnswer::Objects(vec![object(self.bob_lands[0]), object(self.bob_lands[1])])
            })
            .unwrap_or(DecisionAnswer::Objects(vec![]));
        resolve_choice(state, ALICE, answer).unwrap();
        self.ulamog = Some(spell);
    }

    fn bob_main_phase(&mut self, state: &mut GameState) -> bool {
        let plays = state.phase == Phase::PrecombatMain
            && state.active_player().id == BOB
            && self.bob_land_drops < self.bob_lands.len() - 1
            && state.lands_played_this_turn == 0;
        if plays {
            play_land(state, BOB, self.bob_lands[self.bob_land_drops]).unwrap();
            self.bob_land_drops += 1;
        }
        plays
    }

    fn alice_attacks(&mut self, state: &mut GameState) -> bool {
        let declaring = state.phase == Phase::Combat(CombatStep::DeclareAttackers)
            && state.active_player().id == ALICE
            && state.combat.is_none();
        let Some(attacker) = self.ulamog.filter(|_| declaring) else {
            return false;
        };
        if state.objects[&attacker].summoning_sick {
            return false;
        }
        declare_attackers(
            state,
            ALICE,
            vec![AttackerInfo {
                object_id: attacker,
                target: AttackTarget::Player(BOB.into()),
            }],
        )
        .unwrap();
        self.attacks += 1;
        true
    }
}

fn bob_declares_no_blockers(state: &mut GameState) -> bool {
    let declaring = state.phase == Phase::Combat(CombatStep::DeclareBlockers)
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| !combat.attackers.is_empty() && !combat.blockers_declared);
    if declaring {
        declare_blockers(state, BOB, vec![]).unwrap();
    }
    declaring
}

/// CR 103 and 500: two Tron decks, stacked so Alice assembles Tron first.
/// The game runs through real turns, casts Ulamog, and attacks Bob twice.
#[test]
fn tron_mirror_stacked_game_runs_to_a_winner() {
    let mut state = two_player_game();
    for player in [ALICE, BOB] {
        load_deck(&mut state, player, &entries(&TRON_MAIN)).unwrap();
        load_sideboard(&mut state, player, &entries(&TRON_SIDEBOARD)).unwrap();
        stack_library(&mut state, player, &vec!["Wastes"; 60]);
    }
    assert_eq!(state.player_zones[ALICE].sideboard.len(), 15);

    let mut script = TronScript {
        alice_lands: hand(&mut state, ALICE, &TRON_HAND),
        bob_lands: hand(&mut state, BOB, &TRON_HAND),
        alice_land_drops: 0,
        bob_land_drops: 0,
        ulamog: None,
        attacks: 0,
    };
    state.phase = Phase::PrecombatMain;
    let mut steps = 0;

    while state.status != GameStatus::Finished {
        steps += 1;
        assert!(
            steps < STEP_LIMIT,
            "the scripted game did not finish: turn {} phase {:?} pending={:?} stack={}",
            state.turn_number,
            state.phase,
            state.pending_decision.as_ref().map(|d| &d.kind),
            state.stack.len()
        );
        if !script.act(&mut state) {
            let priority_player = state.priority_player().id.clone();
            pass_priority(&mut state, &priority_player).unwrap();
        }
    }

    assert_eq!(state.status, GameStatus::Finished);
    assert!(state.get_player(BOB).unwrap().has_lost);
    assert!(state.get_player(BOB).unwrap().life_total <= 0);
    let attacks = script.attacks;
    assert!(attacks >= 2, "Ulamog should attack twice, got {attacks}");
    assert_eq!(
        script.ulamog.map(|id| state.battlefield.contains(&id)),
        Some(true)
    );
}

//! `mtg-bot eval`: plays every pairing of the manifest on every bundle's
//! seed and returns one record per game, ordered by seat-cell, bundle and
//! pairing, so a rerun of a manifest writes the same file.
//!
//! A game the environment, the encoder or a bot gives up still gets a
//! record, scored as a draw, with the cause in `oracle_faults` or
//! `refusals`. The paired statistics need every game of a bundle, and the
//! report's K5 rule counts these columns. The Bradley-Terry fit leaves out a
//! game with an oracle fault, since it was neither won nor lost.

use std::collections::HashMap;

use mtg_bots_contract::episode::EpisodeId;
use mtg_bots_contract::vocab::Seat;
use mtg_engine::soak::Matchup;
use thiserror::Error;

use crate::decks::{cell_label, deck_id, UnknownDeck};
use crate::eval::manifest::Manifest;
use crate::eval::results::{GameRecord, GameResult};
use crate::game::{AbandonedGame, Failure, Game, GameSettings, GameSpec, SeatPlan};
use crate::players::Player;
use crate::policy::{Policy, PolicyError};
use crate::seeds::{domain, episode_id, word};
use crate::table::{Ended, GameTable};

/// Episode ids of evaluation games carry no time.
const NO_TIME: u64 = 0;

#[derive(Debug, Error)]
pub enum EvalError {
    #[error(transparent)]
    Policy(#[from] PolicyError),
    #[error(transparent)]
    Deck(#[from] UnknownDeck),
    #[error("game {cell} bundle {bundle} hit a bug: {message}")]
    Bug {
        cell: String,
        bundle: u32,
        message: String,
    },
    #[error("a game ran {turns} turns, more than a result file holds")]
    Turns { turns: u32 },
}

#[derive(Debug, Clone)]
pub struct EvalOptions {
    pub games_in_flight: usize,
    pub settings: GameSettings,
}

/// The seed of bundle `bundle` in `cell`: the first eight bytes of
/// SHA-256 over the evaluation id, the seat-cell and the bundle number.
pub fn bundle_seed(eval_id: &str, cell: Matchup, bundle: u32) -> u64 {
    word(
        domain::EVAL_SEED,
        &[
            eval_id.as_bytes(),
            cell_label(cell).as_bytes(),
            &bundle.to_le_bytes(),
        ],
    )
}

/// Where a game sits in the manifest: seat-cell, bundle and pairing.
type Slot = (usize, u32, usize);

fn specs(manifest: &Manifest) -> Vec<(Slot, GameSpec)> {
    let mut specs = vec![];
    for (cell_index, cell) in manifest.cells.iter().enumerate() {
        let bundles = manifest.first_bundle..manifest.first_bundle + manifest.bundles;
        for bundle in bundles {
            let seed = bundle_seed(&manifest.eval_id, *cell, bundle);
            for (pairing_index, pairing) in manifest.pairings.iter().enumerate() {
                let plan = |player: &Player| SeatPlan {
                    player: player.clone(),
                    record: false,
                };
                let id = episode_id(
                    NO_TIME,
                    &[
                        manifest.eval_id.as_bytes(),
                        &cell_index.to_le_bytes(),
                        &bundle.to_le_bytes(),
                        &pairing_index.to_le_bytes(),
                    ],
                );
                specs.push((
                    (cell_index, bundle, pairing_index),
                    GameSpec {
                        matchup: *cell,
                        game_seed: seed,
                        episode_id: id,
                        seats: [plan(&pairing.play), plan(&pairing.draw)],
                        scenario: None,
                    },
                ));
            }
        }
    }
    specs
}

fn record(manifest: &Manifest, bundle: u32, ended: Ended) -> Result<GameRecord, EvalError> {
    let (spec, result, turns, decisions, failure) = match ended {
        Ended::Finished(finished) => {
            let result = match (finished.outcome.winner, finished.outcome.turn_cap) {
                (Some(Seat::Play), _) => GameResult::PlayWin,
                (Some(Seat::Draw), _) => GameResult::DrawWin,
                (None, true) => GameResult::Timeout,
                (None, false) => GameResult::Draw,
            };
            (
                finished.spec,
                result,
                finished.outcome.turns,
                finished.decisions,
                None,
            )
        }
        Ended::Abandoned(abandoned) => {
            if abandoned.failure == Failure::Bug {
                return Err(EvalError::Bug {
                    cell: cell_label(abandoned.spec.matchup),
                    bundle,
                    message: abandoned.message,
                });
            }
            (
                abandoned.spec,
                GameResult::Draw,
                abandoned.turns,
                abandoned.decisions,
                Some(abandoned.failure),
            )
        }
    };
    let refusals = u32::from(failure == Some(Failure::Refusal));
    let oracle_faults = u32::from(failure.is_some_and(|failure| failure != Failure::Refusal));
    Ok(GameRecord {
        eval_id: manifest.eval_id.clone(),
        play_deck: deck_id(spec.matchup.first)?.0,
        draw_deck: deck_id(spec.matchup.second)?.0,
        bundle,
        game_seed: spec.game_seed,
        play_player: spec.seats[Seat::Play.index()].player.to_string(),
        draw_player: spec.seats[Seat::Draw.index()].player.to_string(),
        result,
        turns: u16::try_from(turns).map_err(|_| EvalError::Turns { turns })?,
        play_decisions: decisions[Seat::Play.index()],
        draw_decisions: decisions[Seat::Draw.index()],
        refusals,
        oracle_faults,
    })
}

/// Plays the manifest's games with `policy` for the checkpoint seats.
pub fn run_eval(
    manifest: &Manifest,
    policy: &mut dyn Policy,
    options: &EvalOptions,
) -> Result<Vec<GameRecord>, EvalError> {
    let mut pending = specs(manifest).into_iter();
    let mut slots: HashMap<EpisodeId, Slot> = HashMap::new();
    let mut table = GameTable::new(options.games_in_flight);
    let mut ended = vec![];
    let mut records: Vec<(Slot, GameRecord)> = vec![];
    loop {
        while table.free() > 0 {
            let Some((slot, spec)) = pending.next() else {
                break;
            };
            slots.insert(spec.episode_id, slot);
            match Game::new(spec.clone(), &options.settings) {
                Ok(game) => table.insert(game),
                Err(error) => ended.push(Ended::Abandoned(AbandonedGame::at_start(spec, &error))),
            }
        }
        table.advance(&mut ended);
        table.decide(policy, manifest.choice, &mut ended)?;
        table.advance(&mut ended);
        for game in ended.drain(..) {
            let slot = slots[&spec_of(&game).episode_id];
            records.push((slot, record(manifest, slot.1, game)?));
        }
        if table.in_flight() == 0 && pending.len() == 0 {
            break;
        }
    }
    records.sort_by_key(|(slot, _)| *slot);
    Ok(records.into_iter().map(|(_, record)| record).collect())
}

fn spec_of(ended: &Ended) -> &GameSpec {
    match ended {
        Ended::Finished(finished) => &finished.spec,
        Ended::Abandoned(abandoned) => &abandoned.spec,
    }
}

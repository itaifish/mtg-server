//! The random bot: a uniform choice among the listed candidates, drawn from
//! the game's policy stream as the environment's fuzz games draw it, so a
//! random seat replays from the game seed alone.

use mtg_bots_contract::view::CandidateIndex;
use mtg_bots_contract::vocab::Seat;
use mtg_env::fuzz::uniform_choice;
use mtg_env::Env;

pub fn random_choice(env: &Env, seat: Seat) -> CandidateIndex {
    uniform_choice(env, seat, env.legal(seat).candidates.len())
}

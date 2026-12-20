//! A card that becomes a new object under a fresh id in a hidden zone
//! (CR 400.7), as manifest dread makes it, still counts as the same copy of
//! its seat's list.

use mtg_bots_contract::ids::{CardId, Tables};
use mtg_bots_contract::lists::Remaining;
use mtg_bots_contract::view::PublicView;
use mtg_bots_contract::vocab::{Seat, Section};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::zone::ZoneType;
use mtg_engine::soak::{renew_hidden_object_id, Deck, Matchup};

use crate::config::EnvConfig;
use crate::env::Env;
use crate::presets::preset_lists;

const SEED: u64 = 7;
const LIGHTNING_BOLT: &str = "Lightning Bolt";

fn unseen_bolts(view: &PublicView) -> Remaining {
    let bolt: CardId = Tables::embedded()
        .cards
        .id(LIGHTNING_BOLT)
        .expect("Lightning Bolt has a row");
    view.own_list
        .entries()
        .iter()
        .find(|entry| entry.card == bolt && entry.remaining.section() == Section::Main)
        .map(|entry| entry.remaining)
        .expect("the list has Lightning Bolt")
}

#[test]
fn a_renewed_card_is_still_counted_once_it_is_seen() {
    let mut env = Env::new(
        &preset_lists(Matchup {
            first: Deck::EsperGoryos,
            second: Deck::IzzetProwess,
        }),
        SEED,
        &EnvConfig::default(),
    )
    .expect("the game starts");
    let owner = env.seats.id(Seat::Draw).to_owned();
    let first_bolt: ObjectId = env.state.player_zones[&owner]
        .library
        .iter()
        .copied()
        .find(|object| env.state.objects[object].definition.name == LIGHTNING_BOLT)
        .expect("Izzet Prowess plays Lightning Bolt");
    let Remaining::UnseenMain(before) = unseen_bolts(&env.observe(Seat::Draw)) else {
        panic!("a main deck entry");
    };

    let renewed =
        renew_hidden_object_id(&mut env.state, first_bolt).expect("the Bolt is in the library");
    assert_ne!(renewed, first_bolt);
    env.state.move_object(renewed, ZoneType::Graveyard);
    env.sync();
    assert_eq!(
        unseen_bolts(&env.observe(Seat::Draw)),
        Remaining::UnseenMain(before - 1)
    );
}

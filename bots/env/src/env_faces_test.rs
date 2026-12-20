//! Double-faced cards with the back face up, put into a real game: the
//! object is the row of its front face with `transformed` set, the agent's
//! deck tokens count it, and the opponent's copy counts as a revealed card
//! of its list by its front face.

use mtg_bots_contract::constants::num_slot;
use mtg_bots_contract::encode::encode;
use mtg_bots_contract::ids::{CardId, Tables};
use mtg_bots_contract::lists::Remaining;
use mtg_bots_contract::view::{Candidate, CandidateValues, DecisionPoint, ObjectView, PublicView};
use mtg_bots_contract::vocab::{CandKind, DecisionKind, Seat, Section};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::zone::ZoneType;
use mtg_engine::soak::{Deck, Matchup};

use crate::config::EnvConfig;
use crate::env::Env;
use crate::presets::preset_lists;

const SEED: u64 = 11;
/// A transforming double-faced card (CR 712.3) of Boros Energy.
const AJANI: &str = "Ajani, Nacatl Pariah";
/// A modal double-faced card (CR 712.4) of Landless Belcher with a land back
/// face.
const SPECIMEN: &str = "Hydroelectric Specimen";
/// The `transformed` slot of a transformed object, a flag with scale 1.
const TRANSFORMED: f32 = 1.0;

fn game(first: Deck, second: Deck) -> Env {
    Env::new(
        &preset_lists(Matchup { first, second }),
        SEED,
        &EnvConfig::default(),
    )
    .expect("the game starts")
}

fn card(name: &str) -> CardId {
    Tables::embedded()
        .cards
        .id(name)
        .unwrap_or_else(|| panic!("{name} has a row"))
}

fn find(env: &Env, seat: Seat, name: &str) -> ObjectId {
    env.state.player_zones[env.seats.id(seat)]
        .library
        .iter()
        .copied()
        .find(|object| env.state.objects[object].definition.name == name)
        .unwrap_or_else(|| panic!("{seat:?} has a {name}"))
}

/// Puts `seat`'s `name` onto the battlefield with its back face up.
fn back_face_up(env: &mut Env, seat: Seat, name: &str) {
    let object = find(env, seat, name);
    env.state.move_object(object, ZoneType::Battlefield);
    env.state
        .objects
        .get_mut(&object)
        .expect("the card")
        .transform();
    assert!(env.state.objects[&object].transformed, "{name} transforms");
    env.sync();
}

fn on_battlefield(view: &PublicView, card: CardId) -> &ObjectView {
    view.objects
        .iter()
        .find(|object| object.card == card)
        .expect("the card is on the battlefield as its front face's row")
}

fn revealed(view: &PublicView, card: CardId) -> u16 {
    view.opponent_revealed
        .entries()
        .find(|(revealed, _)| *revealed == card)
        .map_or(0, |(_, copies)| copies)
}

fn unseen(view: &PublicView, card: CardId) -> Remaining {
    view.own_list
        .entries()
        .iter()
        .find(|entry| entry.card == card && entry.remaining.section() == Section::Main)
        .map(|entry| entry.remaining)
        .expect("the list has the entry")
}

fn yes_no() -> DecisionPoint {
    let candidate = |kind| Candidate {
        kind,
        card: None,
        refs: [None, None],
        values: CandidateValues::default(),
    };
    DecisionPoint {
        kind: DecisionKind::YesNo,
        candidates: vec![candidate(CandKind::Yes), candidate(CandKind::No)],
    }
}

/// How many tokens of the encoded view have `transformed` set.
fn transformed_tokens(view: &PublicView) -> usize {
    let row = encode(view, &yes_no()).expect("the view encodes");
    row.tokens()
        .iter()
        .filter(|token| token.num[num_slot::TRANSFORMED] == TRANSFORMED)
        .count()
}

#[test]
fn a_flipped_ajani_is_the_agents_ajani() {
    let mut env = game(Deck::BorosEnergy, Deck::EldraziTron);
    let ajani = card(AJANI);
    let listed = env.list(Seat::Play).count(Section::Main, ajani);
    back_face_up(&mut env, Seat::Play, AJANI);
    let view = env.observe(Seat::Play);
    let object = on_battlefield(&view, ajani);
    assert!(object.transformed);
    assert_eq!(unseen(&view, ajani), Remaining::UnseenMain(listed - 1));
    assert_eq!(transformed_tokens(&view), 1);
}

#[test]
fn a_modal_card_played_as_its_land_face_is_the_agents_card() {
    let mut env = game(Deck::LandlessBelcher, Deck::EldraziTron);
    let specimen = card(SPECIMEN);
    let listed = env.list(Seat::Play).count(Section::Main, specimen);
    back_face_up(&mut env, Seat::Play, SPECIMEN);
    let view = env.observe(Seat::Play);
    let object = on_battlefield(&view, specimen);
    assert!(object.transformed);
    assert!(object.is_land, "the land face is up");
    assert_eq!(unseen(&view, specimen), Remaining::UnseenMain(listed - 1));
}

#[test]
fn the_opponents_land_face_reveals_its_card() {
    let mut env = game(Deck::EldraziTron, Deck::LandlessBelcher);
    let specimen = card(SPECIMEN);
    back_face_up(&mut env, Seat::Draw, SPECIMEN);
    let view = env.observe(Seat::Play);
    assert!(on_battlefield(&view, specimen).transformed);
    assert_eq!(revealed(&view, specimen), 1);
}

#[test]
fn the_opponents_flipped_ajani_reveals_ajani() {
    let mut env = game(Deck::EldraziTron, Deck::BorosEnergy);
    let ajani = card(AJANI);
    back_face_up(&mut env, Seat::Draw, AJANI);
    assert_eq!(revealed(&env.observe(Seat::Play), ajani), 1);
}

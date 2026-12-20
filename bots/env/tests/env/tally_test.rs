//! The deck tokens every view carries, checked against the engine's real
//! state at every policy decision of random games. The games cover draws,
//! library searches and the shuffles after them, scry, cards put back from
//! the hand, wishes from the sideboard and copies of other cards.

use std::collections::BTreeMap;
use std::thread;

use mtg_bots_contract::ids::{CardId, Tables};
use mtg_bots_contract::lists::Remaining;
use mtg_bots_contract::vocab::{Section, Vocabulary};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::state::{is_face_down, GameState};
use mtg_engine::game::zone::ZoneType;
use mtg_env::fuzz::play_random;
use mtg_env::{preset_lists, Deck, Env, EnvConfig, Matchup, Seat};

use crate::corpus::games;

/// Ruby Storm wishes for its sideboard Grapeshot, scries with Valakut
/// Awakening's put-back and cracks Scalding Tarn. Izzet Prowess casts
/// Preordain. Eldrazi Tron's Karn fetches from the sideboard. Amulet Titan's
/// Vesuva copies a land, and Instant Reanimator's Superior Spider-Man copies
/// a creature card.
const MATCHUPS: [(Deck, Deck); 6] = [
    (Deck::RubyStorm, Deck::IzzetProwess),
    (Deck::IzzetProwess, Deck::RubyStorm),
    (Deck::RubyStorm, Deck::RubyStorm),
    (Deck::EldraziTron, Deck::AmuletTitan),
    (Deck::AmuletTitan, Deck::InstantReanimator),
    (Deck::InstantReanimator, Deck::EldraziTron),
];
const GAMES_PER_MATCHUP: u64 = 3;

/// The events the corpus must reach, by the card whose resolution shows
/// it: a card that left the sideboard (a wish), a card in a graveyard after
/// a search, a scry or a put-back, and a permanent that is a copy.
#[derive(Debug, Default, Clone, Copy)]
struct Reached {
    draws: u64,
    wishes: u64,
    searches_then_shuffles: u64,
    scries: u64,
    put_backs: u64,
    copies: u64,
    views: u64,
}

const FETCHLANDS: [&str; 1] = ["Scalding Tarn"];
const SCRY_SPELLS: [&str; 1] = ["Preordain"];
const PUT_BACK_SPELLS: [&str; 1] = ["Valakut Awakening"];

fn name(state: &GameState, object: ObjectId) -> &str {
    state
        .objects
        .get(&object)
        .map_or("", |card| card.definition.name.as_str())
}

fn in_graveyard(state: &GameState, names: &[&str]) -> bool {
    state.player_zones.values().any(|zones| {
        zones
            .graveyard
            .iter()
            .any(|object| names.contains(&name(state, *object)))
    })
}

/// What the engine says each list entry of `seat` should show: the copies
/// in a zone the seat cannot see, and the sideboard copies still in the
/// sideboard. The copies are the ones the starting state holds.
fn truth(env: &Env, seat: Seat) -> BTreeMap<(Section, CardId), u16> {
    let tables = Tables::embedded();
    let start = env.starting_state();
    let state = env.state();
    let player = env.player_id(seat);
    let zones = &start.player_zones[player];
    let main = zones.library.iter().chain(&zones.hand);
    let copies = main.map(|object| (Section::Main, *object)).chain(
        zones
            .sideboard
            .iter()
            .map(|object| (Section::Sideboard, *object)),
    );
    let mut counts: BTreeMap<(Section, CardId), u16> = BTreeMap::new();
    for (section, object) in copies {
        let printed = start.objects[&object].definition.name.clone();
        let card = tables.cards.id(&printed).expect("a list card has a row");
        let hidden = match (section, state.find_zone(object).map(|(zone, _)| zone)) {
            (Section::Main, Some(ZoneType::Library)) => true,
            (Section::Main, Some(ZoneType::Exile)) => {
                state.objects[&object].controller() != player
                    && is_face_down(&state.objects[&object])
            }
            (Section::Main, _) => false,
            (Section::Sideboard, _) => state.player_zones[player].sideboard.contains(&object),
        };
        *counts.entry((section, card)).or_default() += u16::from(hidden);
    }
    counts
}

fn check(env: &Env, reached: &mut Reached, label: &str) {
    for seat in [Seat::Play, Seat::Draw] {
        let view = env.observe(seat);
        let expected = truth(env, seat);
        for entry in view.own_list.entries() {
            let (section, left) = match entry.remaining {
                Remaining::UnseenMain(left) => (Section::Main, left),
                Remaining::AvailableSideboard(left) => (Section::Sideboard, left),
            };
            assert_eq!(
                expected.get(&(section, entry.card)).copied().unwrap_or(0),
                left,
                "{label} {seat:?}: {section:?} card {}",
                entry.card.0
            );
        }
        let listed: u16 = view
            .own_list
            .entries()
            .iter()
            .map(|entry| entry.list_count)
            .sum();
        let list = env.list(seat);
        assert_eq!(
            listed,
            list.entries().map(|(_, _, count)| count).sum::<u16>(),
            "{label} {seat:?}"
        );
        let opponent = env.list(seat.opponent());
        for (card, copies) in view.opponent_revealed.entries() {
            let held =
                opponent.count(Section::Main, card) + opponent.count(Section::Sideboard, card);
            assert!(
                copies <= held,
                "{label} {seat:?}: {copies} revealed copies of card {} but the opponent's list holds {held}",
                card.0
            );
        }
    }
    let state = env.state();
    reached.views += 1;
    reached.draws += u64::from(state.turn_number > 1);
    reached.wishes += u64::from(Seat::ALL.iter().any(|seat| {
        let player = env.player_id(*seat);
        env.starting_state().player_zones[player].sideboard.len()
            > state.player_zones[player].sideboard.len()
    }));
    reached.searches_then_shuffles += u64::from(in_graveyard(state, &FETCHLANDS));
    reached.scries += u64::from(in_graveyard(state, &SCRY_SPELLS));
    reached.put_backs += u64::from(in_graveyard(state, &PUT_BACK_SPELLS));
    reached.copies += u64::from(
        state
            .battlefield
            .iter()
            .any(|object| state.objects[object].copied_card.is_some()),
    );
}

impl Reached {
    fn add(self, other: Self) -> Self {
        Self {
            draws: self.draws + other.draws,
            wishes: self.wishes + other.wishes,
            searches_then_shuffles: self.searches_then_shuffles + other.searches_then_shuffles,
            scries: self.scries + other.scries,
            put_backs: self.put_backs + other.put_backs,
            copies: self.copies + other.copies,
            views: self.views + other.views,
        }
    }
}

fn play_matchup(first: Deck, second: Deck) -> Reached {
    let config = EnvConfig::default();
    let mut reached = Reached::default();
    let lists = preset_lists(Matchup { first, second });
    for seed in 0..games(GAMES_PER_MATCHUP) {
        let label = format!("{first:?}/{second:?} seed {seed}");
        let (_, result) = play_random(&lists, seed, &config, |env| {
            check(env, &mut reached, &label);
        });
        if let Err(fault) = result {
            assert!(fault.context().is_some(), "{label}: {fault}");
        }
    }
    reached
}

#[test]
fn deck_tokens_and_revealed_cards_follow_the_engine() {
    let reached = thread::scope(|scope| {
        let games: Vec<_> = MATCHUPS
            .into_iter()
            .map(|(first, second)| scope.spawn(move || play_matchup(first, second)))
            .collect();
        games
            .into_iter()
            .map(|game| game.join().expect("a matchup thread finishes"))
            .fold(Reached::default(), Reached::add)
    });
    assert!(reached.views > 0);
    for (event, count) in [
        ("draws", reached.draws),
        ("wishes", reached.wishes),
        ("searches and shuffles", reached.searches_then_shuffles),
        ("scries", reached.scries),
        ("put-backs", reached.put_backs),
        ("copies", reached.copies),
    ] {
        assert!(count > 0, "the corpus never reached {event}: {reached:?}");
    }
}

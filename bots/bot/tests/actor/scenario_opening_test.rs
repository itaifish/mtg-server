//! The openings of the other seat: which seat each one fits, and what the
//! committed ones leave the Storm seat to see at the takeover.

use mtg_bot::scenario::deal::deal;
use mtg_bot::scenario::recipe::{parse, Opening, Recipes};
use mtg_bot::scenario::replay::play;
use mtg_bot::scenario::set::recipes;
use mtg_bot::scenario::text::TextError;
use mtg_bots_contract::vocab::Seat;
use mtg_engine::game::card::ObjectId;
use mtg_engine::soak::{Deck, Matchup};
use mtg_env::{Env, EnvConfig};

const QUIET: &str = "quiet";
const SET_UP: &str = "set up";
const GRAVEYARD: &str = "set up graveyard";
const REDUCER_SLOT: &str = "their reducer";
const CREATURE_SLOT: &str = "their creature";
const VENGEANCE: &str = "Goryo's Vengeance";
/// Both openings play a land on each of the other seat's first two turns.
const LANDS: usize = 2;
const SEEDS: u64 = 12;
const MIRROR: Matchup = Matchup {
    first: Deck::RubyStorm,
    second: Deck::RubyStorm,
};
const GORYOS_ON_THE_PLAY: Matchup = Matchup {
    first: Deck::EsperGoryos,
    second: Deck::RubyStorm,
};
const SEATED: &str = "\
recipe: example
deck: ruby-storm
turn 1: pass_priority
takeover

opening: either seat
opponent fill: pass_priority

opening: on the play
opponent seat: play
opponent fill: pass_priority
";

fn committed() -> Recipes {
    recipes().expect("the recipe file parses")
}

fn names(all: &Recipes, deck: Deck, seat: Seat) -> Vec<&str> {
    all.openings_for(deck, seat)
        .into_iter()
        .map(|opening| opening.name.as_str())
        .collect()
}

fn opening<'a>(all: &'a Recipes, name: &str) -> &'a Opening {
    all.openings
        .iter()
        .find(|opening| opening.name == name)
        .unwrap_or_else(|| panic!("no opening is named {name}"))
}

fn card_names<'a>(env: &Env, cards: impl IntoIterator<Item = &'a ObjectId>) -> Vec<String> {
    cards
        .into_iter()
        .map(|id| env.state().objects[id].definition.name.clone())
        .collect()
}

/// What the seat on the play holds once the Storm seat on the draw takes
/// over.
struct Shown {
    permanents: Vec<String>,
    lands: usize,
    graveyard: Vec<String>,
    hand: Vec<String>,
    /// The card the game drew for `slot`.
    pick: String,
}

/// Every game of the committed recipes against `opening` in `matchup`, with
/// the Storm seat on the draw, from `SEEDS` seeds and at every takeover
/// point.
fn shown(matchup: Matchup, opening: &str, slot: &str) -> Vec<Shown> {
    let all = committed();
    let config = EnvConfig::default();
    let mut games = vec![];
    for recipe in &all.recipes {
        let scenario = recipe.scenario(matchup, Seat::Draw, self::opening(&all, opening));
        for seed in 0..SEEDS {
            let dealt = deal(&scenario, seed, &config).expect("the recipe deals");
            let pick = dealt
                .picks
                .iter()
                .find(|(name, _)| name == slot)
                .map(|(_, card)| card.clone())
                .expect("the opening has the slot");
            for takeover in scenario.takeovers() {
                let env = play(&scenario, dealt.clone(), takeover).expect("the opening replays");
                let state = env.state();
                let player = env.player_id(Seat::Play);
                let zones = &state.player_zones[player];
                let controlled: Vec<&ObjectId> = state
                    .battlefield
                    .iter()
                    .filter(|id| state.objects[*id].controller.as_deref() == Some(player))
                    .collect();
                let view = env.observe(Seat::Draw);
                games.push(Shown {
                    permanents: card_names(&env, controlled),
                    lands: view
                        .objects
                        .iter()
                        .filter(|object| object.controller == Seat::Play && object.is_land)
                        .count(),
                    graveyard: card_names(&env, &zones.graveyard),
                    hand: card_names(&env, &zones.hand),
                    pick: pick.clone(),
                });
            }
        }
    }
    games
}

#[test]
fn an_opening_names_the_seat_it_fits() {
    let all = parse(SEATED).expect("the text parses");
    assert_eq!(all.openings[0].seat, None);
    assert_eq!(all.openings[1].seat, Some(Seat::Play));
    assert_eq!(
        names(&all, Deck::RubyStorm, Seat::Play),
        ["either seat", "on the play"]
    );
    assert_eq!(names(&all, Deck::RubyStorm, Seat::Draw), ["either seat"]);
}

#[test]
fn only_an_opening_takes_a_seat_line_and_the_seat_must_be_one() {
    assert!(matches!(
        parse("recipe: a\nseat: play\n"),
        Err(TextError::Line { line: 2, .. })
    ));
    assert!(matches!(
        parse("opening: a\nopponent seat: middle\n"),
        Err(TextError::Seat { line: 2, .. })
    ));
}

#[test]
fn a_seat_on_the_draw_only_plays_the_quiet_opening() {
    let all = committed();
    assert_eq!(names(&all, Deck::RubyStorm, Seat::Play), [QUIET, SET_UP]);
    assert_eq!(
        names(&all, Deck::EsperGoryos, Seat::Play),
        [QUIET, GRAVEYARD]
    );
    for deck in [Deck::RubyStorm, Deck::EsperGoryos] {
        assert_eq!(names(&all, deck, Seat::Draw), [QUIET]);
    }
    assert!(opening(&all, QUIET).script.slots.is_empty());
}

#[test]
fn the_set_up_opening_shows_two_lands_and_a_cost_reducer() {
    let games = shown(MIRROR, SET_UP, REDUCER_SLOT);
    assert!(!games.is_empty());
    for game in games {
        assert_eq!(game.lands, LANDS, "{:?}", game.permanents);
        assert!(
            game.permanents.contains(&game.pick),
            "{:?}",
            game.permanents
        );
    }
}

#[test]
fn the_graveyard_opening_shows_two_lands_and_a_creature_for_the_vengeance_in_hand() {
    let games = shown(GORYOS_ON_THE_PLAY, GRAVEYARD, CREATURE_SLOT);
    assert!(!games.is_empty());
    for game in games {
        assert_eq!(game.lands, LANDS, "{:?}", game.permanents);
        assert_eq!(game.permanents.len(), LANDS, "{:?}", game.permanents);
        assert!(game.graveyard.contains(&game.pick), "{:?}", game.graveyard);
        assert!(game.hand.iter().any(|card| card == VENGEANCE));
    }
}

//! Spell copies and permanents that copy another card, put into a real game:
//! a spell copy never counts as a revealed card of the opponent's list, a
//! copy permanent counts as the card it was printed as, and the copier's
//! deck tokens still count it as that card.

use mtg_bots_contract::constants::cat_slot;
use mtg_bots_contract::encode::encode;
use mtg_bots_contract::ids::{CardId, Tables};
use mtg_bots_contract::lists::Remaining;
use mtg_bots_contract::view::{Candidate, CandidateValues, DecisionPoint, PublicView};
use mtg_bots_contract::vocab::{CandKind, DecisionKind, Seat, Section, Vocabulary, Zone};
use mtg_engine::game::card::{CardInstance, CardType, ObjectId};
use mtg_engine::game::stack::{SpellTarget, StackEntry};
use mtg_engine::game::zone::ZoneType;
use mtg_engine::soak::{Deck, Matchup};

use crate::config::EnvConfig;
use crate::env::Env;
use crate::presets::preset_lists;

const SEED: u64 = 7;
const GRAPESHOT: &str = "Grapeshot";
const VESUVA: &str = "Vesuva";
const LIGHTNING_BOLT: &str = "Lightning Bolt";
/// Storm 6 puts six copies on the stack above the original.
const STORM: usize = 6;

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

/// The seat's object named `name` in its library or sideboard.
fn find(env: &Env, seat: Seat, name: &str) -> ObjectId {
    let zones = &env.state.player_zones[env.seats.id(seat)];
    zones
        .library
        .iter()
        .chain(&zones.sideboard)
        .copied()
        .find(|object| env.state.objects[object].definition.name == name)
        .unwrap_or_else(|| panic!("{seat:?} has a {name}"))
}

fn revealed(view: &PublicView, card: CardId) -> u16 {
    view.opponent_revealed
        .entries()
        .find(|(revealed, _)| *revealed == card)
        .map_or(0, |(_, copies)| copies)
}

fn remaining(view: &PublicView, section: Section, card: CardId) -> Remaining {
    view.own_list
        .entries()
        .iter()
        .find(|entry| entry.card == card && entry.remaining.section() == section)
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

/// The opponent's main deck copies of `name`.
fn copies(env: &Env, seat: Seat, name: &str) -> Vec<ObjectId> {
    env.state.player_zones[env.seats.id(seat)]
        .library
        .iter()
        .copied()
        .filter(|object| env.state.objects[object].definition.name == name)
        .collect()
}

/// One of the opponent's Lightning Bolts goes to the graveyard and on to
/// exile, so it stays in sight, and then a second Bolt reaches the
/// graveyard. The agent has seen two Bolts at once. When the first goes
/// back to the hidden library, the count keeps the two.
#[test]
fn a_card_that_moves_between_public_zones_stays_one_copy() {
    let mut env = game(Deck::EsperGoryos, Deck::IzzetProwess);
    let bolts = copies(&env, Seat::Draw, LIGHTNING_BOLT);
    let [first, second, ..] = bolts[..] else {
        panic!("Izzet Prowess plays two Lightning Bolts");
    };
    let bolt = card(LIGHTNING_BOLT);
    env.state.move_object(first, ZoneType::Graveyard);
    env.sync();
    assert_eq!(revealed(&env.observe(Seat::Play), bolt), 1);
    env.state.move_object(first, ZoneType::Exile);
    env.sync();
    assert_eq!(revealed(&env.observe(Seat::Play), bolt), 1, "the same Bolt");
    env.state.move_object(second, ZoneType::Graveyard);
    env.sync();
    assert_eq!(revealed(&env.observe(Seat::Play), bolt), 2);
    env.state.move_object(first, ZoneType::Library);
    env.sync();
    assert_eq!(revealed(&env.observe(Seat::Play), bolt), 2);
}

/// The opponent wishes for its sideboard Grapeshot and casts it with storm
/// 6. The agent sees seven Grapeshots on the stack, and the opponent's
/// list holds one.
#[test]
fn storm_copies_never_count_as_revealed_cards() {
    let mut env = game(Deck::EsperGoryos, Deck::RubyStorm);
    let caster = env.seats.id(Seat::Draw).to_owned();
    let target = vec![SpellTarget::Player(env.seats.id(Seat::Play).to_owned())];
    let original = find(&env, Seat::Draw, GRAPESHOT);
    env.state
        .player_zones
        .get_mut(&caster)
        .expect("zones")
        .sideboard
        .remove(&original);
    env.state.push_to_stack(StackEntry::spell(
        original,
        caster.clone(),
        target.clone(),
        0,
    ));
    let definition = env.state.objects[&original].definition.clone();
    for _ in 0..STORM {
        let copy_id = env.state.new_object_id();
        let mut copy = CardInstance::new(copy_id, caster.clone(), definition.clone());
        copy.is_copy = true;
        env.state.objects.insert(copy_id, copy);
        env.state.push_to_stack(StackEntry::spell(
            copy_id,
            caster.clone(),
            target.clone(),
            0,
        ));
    }
    env.sync();
    let agent = env.observe(Seat::Play);
    let grapeshot = card(GRAPESHOT);
    assert_eq!(
        agent
            .objects
            .iter()
            .filter(|object| object.card == grapeshot)
            .count(),
        STORM + 1
    );
    assert_eq!(revealed(&agent, grapeshot), 1);
    let row = encode(&agent, &yes_no()).expect("the stack encodes");
    let on_stack = row
        .tokens()
        .iter()
        .filter(|token| token.cat[cat_slot::ZONE] == i32::from(Zone::Stack.code()))
        .count();
    assert_eq!(on_stack, 1, "the seven Grapeshots are one group token");
    let caster_view = env.observe(Seat::Draw);
    assert_eq!(
        remaining(&caster_view, Section::Sideboard, grapeshot),
        Remaining::AvailableSideboard(0)
    );
}

/// Each seat plays the same land, and each seat's Vesuva copies the other
/// seat's copy of it. A seat sees two of the land under the opponent's
/// control, and counts one land and one Vesuva: the opponent's Vesuva is a
/// public card of its list. Each seat's deck tokens count its Vesuva as a
/// Vesuva on the battlefield.
#[test]
fn a_permanent_copying_the_other_seats_card_counts_as_its_printed_card() {
    let mut env = game(Deck::AmuletTitan, Deck::AmuletTitan);
    let vesuva = card(VESUVA);
    let land_name = {
        let library = &env.state.player_zones[env.seats.id(Seat::Play)].library;
        library
            .iter()
            .map(|object| &env.state.objects[object].definition)
            .find(|definition| {
                definition.name != VESUVA && definition.card_types.contains(&CardType::Land)
            })
            .map(|definition| definition.name.clone())
            .expect("a land in the library")
    };
    let mut lands = vec![];
    for seat in [Seat::Play, Seat::Draw] {
        let land = find(&env, seat, &land_name);
        env.state.move_object(land, ZoneType::Battlefield);
        lands.push(land);
    }
    for (seat, copied) in [(Seat::Play, lands[1]), (Seat::Draw, lands[0])] {
        let copier = find(&env, seat, VESUVA);
        env.state.move_object(copier, ZoneType::Battlefield);
        let copiable = env.state.objects[&copied].definition.clone();
        env.state
            .objects
            .get_mut(&copier)
            .expect("Vesuva")
            .become_copy(copiable);
    }
    env.sync();
    for seat in [Seat::Play, Seat::Draw] {
        let view = env.observe(seat);
        assert_eq!(revealed(&view, vesuva), 1, "{seat:?}");
        assert_eq!(
            revealed(&view, card(&land_name)),
            1,
            "{seat:?} sees the opponent's {land_name} once, not twice"
        );
        let listed = env.list(seat).count(Section::Main, vesuva);
        assert_eq!(
            remaining(&view, Section::Main, vesuva),
            Remaining::UnseenMain(listed - 1),
            "{seat:?}"
        );
    }
}

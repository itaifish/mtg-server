use mtg_bot::scenario::text::{parse, render, TextError};
use mtg_bot::scenario::{Deal, Step};
use mtg_bots_contract::vocab::Seat;
use mtg_engine::soak::Deck;

const NAME: &str = "example";
const SEEDED: &str = "\
# A comment.
play: ruby-storm
draw: esper-goryos
storm: play
deal: seed 42

t1 play: play_land Mountain #2
t2 draw: pass_priority
t3 play: cast_spell Ral, Monsoon Mage
";

/// Whether an error is the one a bad text gives.
type Check = fn(&TextError) -> bool;

fn step(seat: Seat, turn: u32, action: &str, pick: Option<usize>) -> Step {
    Step {
        seat,
        turn,
        action: action.to_owned(),
        pick,
    }
}

#[test]
fn a_seeded_scenario_reads_its_header_and_steps() {
    let scenario = parse(NAME, SEEDED).expect("the text parses");
    assert_eq!(scenario.name, NAME);
    assert_eq!(scenario.matchup.first, Deck::RubyStorm);
    assert_eq!(scenario.matchup.second, Deck::EsperGoryos);
    assert_eq!(scenario.storm_seat, Seat::Play);
    assert_eq!(scenario.deal, Deal::Seed(42));
    assert_eq!(
        scenario.steps,
        vec![
            step(Seat::Play, 1, "play_land Mountain", Some(2)),
            step(Seat::Draw, 2, "pass_priority", None),
            step(Seat::Play, 3, "cast_spell Ral, Monsoon Mage", None),
        ]
    );
}

#[test]
fn a_rendered_scenario_parses_back() {
    let scenario = parse(NAME, SEEDED).expect("the text parses");
    let written = render(&scenario, &["A comment.".to_owned()]);
    assert_eq!(parse(NAME, &written).expect("the output parses"), scenario);
}

#[test]
fn a_line_takes_over_at_any_point_of_its_last_turn() {
    let scenario = parse(NAME, SEEDED).expect("the text parses");
    assert_eq!(scenario.last_turn(), Some(3));
    assert_eq!(scenario.takeovers(), vec![2]);
}

#[test]
fn bad_text_names_its_line() {
    let table: [(&str, Check); 7] = [
        ("play: ruby-storm\nnonsense\n", |error| {
            matches!(error, TextError::Line { line: 2, .. })
        }),
        ("play: no-such-deck\n", |error| {
            matches!(error, TextError::Deck { line: 1, .. })
        }),
        ("t1 middle: pass_priority\n", |error| {
            matches!(error, TextError::Seat { line: 1, .. })
        }),
        ("deal: seed many\n", |error| {
            matches!(error, TextError::Deal { line: 1, .. })
        }),
        ("deal: stacked 7\n", |error| {
            matches!(error, TextError::Deal { line: 1, .. })
        }),
        ("t1 play: pass_priority #none\n", |error| {
            matches!(error, TextError::Pick { line: 1, .. })
        }),
        ("play: ruby-storm\nplay: ruby-storm\n", |error| {
            matches!(error, TextError::Repeated { line: 2, .. })
        }),
    ];
    for (text, expected) in table {
        let error = parse(NAME, text).expect_err("the text is bad");
        assert!(expected(&error), "{text:?} gave {error}");
    }
}

#[test]
fn a_scenario_needs_its_header_and_a_step() {
    let no_steps = "play: ruby-storm\ndraw: ruby-storm\nstorm: play\ndeal: seed 1\n";
    assert_eq!(parse(NAME, no_steps), Err(TextError::NoSteps));
    let no_storm = "play: ruby-storm\ndraw: ruby-storm\ndeal: seed 1\nt1 play: pass_priority\n";
    assert_eq!(parse(NAME, no_storm), Err(TextError::Missing("storm")));
    let no_deal = "play: ruby-storm\ndraw: ruby-storm\nstorm: play\nt1 play: pass_priority\n";
    assert_eq!(parse(NAME, no_deal), Err(TextError::Missing("deal")));
}

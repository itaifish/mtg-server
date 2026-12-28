use mtg_bot::scenario::recipe::{parse, Recipe, Recipes};
use mtg_bot::scenario::text::TextError;
use mtg_bot::scenario::{Deal, Kind};
use mtg_bots_contract::vocab::Seat;
use mtg_engine::soak::{Deck, Matchup};

const MIRROR: Matchup = Matchup {
    first: Deck::RubyStorm,
    second: Deck::RubyStorm,
};
const AGAINST_GORYOS: Matchup = Matchup {
    first: Deck::EsperGoryos,
    second: Deck::RubyStorm,
};
const TEXT: &str = "\
# A comment.
recipe: example
deck: ruby-storm
hand land: Mountain; Sacred Foundry
hand ritual: Pyretic Ritual
top finisher: Past in Flames
fill: yes; pass_priority
turn 1: play_land {land} #1
takeover
turn 2: cast_spell {ritual} #1
takeover

opening: quiet
opponent fill: play_land *; pass_priority

opening: set up
opponent deck: ruby-storm
opponent hand their land: Mountain
opponent fill: pass_priority
opponent turn 1: play_land {their land} #1
opponent turn 2: cast_spell Ruby Medallion
";

fn example() -> Recipes {
    parse(TEXT).expect("the text parses")
}

fn actions(recipe: &Recipe, all: &Recipes, matchup: Matchup, seat: Seat) -> Vec<String> {
    recipe
        .scenario(matchup, seat, &all.openings[1])
        .steps
        .iter()
        .map(|step| format!("t{} {:?} {}", step.turn, step.seat, step.action))
        .collect()
}

#[test]
fn a_recipe_file_lists_recipes_and_openings() {
    let all = example();
    let [recipe] = all.recipes.as_slice() else {
        panic!("one recipe");
    };
    assert_eq!(recipe.name, "example");
    assert_eq!(recipe.deck, Deck::RubyStorm);
    assert_eq!(recipe.script.slots.hand.len(), 2);
    assert_eq!(
        recipe.script.slots.hand[0].cards,
        ["Mountain", "Sacred Foundry"]
    );
    assert_eq!(recipe.script.slots.library_top[0].name, "finisher");
    assert_eq!(recipe.script.fill, ["yes", "pass_priority"]);
    assert_eq!(recipe.takeovers, [1, 2]);
    let names: Vec<&str> = all
        .openings
        .iter()
        .map(|opening| opening.name.as_str())
        .collect();
    assert_eq!(names, ["quiet", "set up"]);
    assert_eq!(all.openings[0].deck, None);
    assert_eq!(all.openings[1].deck, Some(Deck::RubyStorm));
}

#[test]
fn an_opening_with_no_deck_fits_every_deck() {
    let all = example();
    let fitting = |deck: Deck| -> Vec<&str> {
        all.openings_for(deck, Seat::Play)
            .into_iter()
            .map(|opening| opening.name.as_str())
            .collect()
    };
    assert_eq!(fitting(Deck::RubyStorm), ["quiet", "set up"]);
    assert_eq!(fitting(Deck::EsperGoryos), ["quiet"]);
}

#[test]
fn a_recipe_plays_in_every_seat_that_holds_its_deck() {
    let recipe = &example().recipes[0];
    assert_eq!(recipe.seats(MIRROR), [Seat::Play, Seat::Draw]);
    assert_eq!(recipe.seats(AGAINST_GORYOS), [Seat::Draw]);
    assert_eq!(
        Recipe::opponent_deck(AGAINST_GORYOS, Seat::Draw),
        Deck::EsperGoryos
    );
}

#[test]
fn on_the_draw_the_other_seat_plays_its_second_turn_before_the_takeover() {
    let all = example();
    let recipe = &all.recipes[0];
    assert_eq!(
        actions(recipe, &all, MIRROR, Seat::Draw),
        [
            "t1 Play play_land {their land}",
            "t2 Draw play_land {land}",
            "t3 Play cast_spell Ruby Medallion",
            "t4 Draw cast_spell {ritual}",
        ]
    );
    let scenario = recipe.scenario(MIRROR, Seat::Draw, &all.openings[1]);
    assert_eq!(scenario.takeovers(), [3, 4]);
    assert_eq!(scenario.last_turn(), Some(4));
}

#[test]
fn on_the_play_the_other_seat_has_had_one_turn() {
    let all = example();
    let recipe = &all.recipes[0];
    assert_eq!(
        actions(recipe, &all, MIRROR, Seat::Play),
        [
            "t1 Play play_land {land}",
            "t2 Draw play_land {their land}",
            "t3 Play cast_spell {ritual}",
        ]
    );
    let scenario = recipe.scenario(MIRROR, Seat::Play, &all.openings[1]);
    assert_eq!(scenario.takeovers(), [2, 3]);
}

#[test]
fn a_recipe_scenario_carries_the_slots_and_fill_of_each_seat() {
    let all = example();
    let scenario = all.recipes[0].scenario(MIRROR, Seat::Draw, &all.openings[1]);
    assert_eq!(scenario.kind(), Kind::Recipe);
    assert_eq!(scenario.name, "example");
    assert_eq!(scenario.opponent_opening.as_deref(), Some("set up"));
    assert_eq!(scenario.fixed_seed(), None);
    assert_eq!(scenario.fill[Seat::Draw.index()], ["yes", "pass_priority"]);
    assert_eq!(scenario.fill[Seat::Play.index()], ["pass_priority"]);
    let Deal::Recipe(deal) = &scenario.deal else {
        panic!("a recipe deal");
    };
    assert_eq!(deal.seats[Seat::Draw.index()].hand.len(), 2);
    assert_eq!(deal.seats[Seat::Play.index()].hand[0].name, "their land");
}

#[test]
fn a_recipe_needs_a_deck_a_step_and_a_takeover() {
    let table = [
        (
            "recipe: a\ndeck: ruby-storm\ntakeover\n",
            TextError::NoSteps,
        ),
        (
            "recipe: a\ndeck: ruby-storm\nturn 1: pass_priority\n",
            TextError::Missing("takeover"),
        ),
        (
            "recipe: a\nturn 1: pass_priority\ntakeover\n",
            TextError::Missing("deck"),
        ),
        ("deck: ruby-storm\n", TextError::Missing("recipe")),
    ];
    for (text, expected) in table {
        assert_eq!(parse(text), Err(expected), "{text:?}");
    }
    assert!(matches!(
        parse("recipe: a\nopponent deck: ruby-storm\n"),
        Err(TextError::Line { line: 2, .. })
    ));
}

#[test]
fn a_slot_name_in_a_recipe_and_an_opening_is_an_error() {
    let shared = TEXT.replace("their land", "land");
    assert_eq!(
        parse(&shared),
        Err(TextError::SharedSlot {
            slot: "land".to_owned(),
            recipe: "example".to_owned(),
            opening: "set up".to_owned(),
        })
    );
    let top = TEXT.replace("their land", "finisher");
    assert!(matches!(
        parse(&top),
        Err(TextError::SharedSlot { slot, .. }) if slot == "finisher"
    ));
}

#[test]
fn two_recipes_may_use_one_slot_name() {
    let second = "\
recipe: second
deck: ruby-storm
hand land: Mountain
turn 1: play_land {land} #1
takeover
";
    let all = parse(&format!("{TEXT}\n{second}")).expect("the text parses");
    assert_eq!(all.recipes.len(), 2);
}

#[test]
fn a_section_holds_its_deck_seat_and_fill_lines_once() {
    const RECIPE: &str = "recipe: a\ndeck: ruby-storm\nfill: yes\n";
    const OPENING: &str = "opening: b\nopponent deck: ruby-storm\nopponent seat: play\n\
                           opponent fill: yes\n";
    let table = [
        (RECIPE, "deck: ruby-storm", 4, "deck"),
        (RECIPE, "fill: pass_priority", 4, "fill"),
        (OPENING, "opponent deck: esper-goryos", 5, "opponent deck"),
        (OPENING, "opponent seat: play", 5, "opponent seat"),
        (OPENING, "opponent fill: pass_priority", 5, "opponent fill"),
    ];
    for (section, repeat, line, key) in table {
        let text = format!("{section}{repeat}\n");
        assert_eq!(
            parse(&text),
            Err(TextError::Repeated { line, key }),
            "{text:?}"
        );
    }
}

#[test]
fn each_section_may_hold_the_lines_that_another_section_holds() {
    let all = parse(&format!(
        "{TEXT}\nopening: third\nopponent deck: ruby-storm\n"
    ))
    .expect("the text parses");
    assert_eq!(all.openings.len(), 3);
}

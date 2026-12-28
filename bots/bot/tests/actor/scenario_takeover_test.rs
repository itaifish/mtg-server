//! Where a line scenario lets the policies take over: any point of its last
//! turn up to the one just before the finisher is cast.

use mtg_bot::scenario::text::parse;

const NAME: &str = "example";
/// The Storm seat casts Grapeshot twice on its last turn. Steps 0 and 1 are
/// before that turn, step 4 is the first cast and step 8 is the second.
const TWO_CASTS: &str = "\
play: ruby-storm
draw: ruby-storm
storm: play
deal: seed 1

t1 play: play_land Mountain
t2 draw: play_land Mountain
t3 play: play_land Mountain
t3 play: cast_spell Pyretic Ritual
t3 play: cast_spell Grapeshot
t3 play: target_player opponent
t3 play: choose_player opponent
t3 draw: pass_priority
t3 play: cast_spell Grapeshot
t3 play: target_player opponent
t3 play: choose_player opponent
";
const FIRST_CAST: usize = 4;
const LAST_TURN_START: usize = 2;
/// The other seat casts the only spell of the last turn.
const NO_FINISHER: &str = "\
play: ruby-storm
draw: ruby-storm
storm: play
deal: seed 1

t1 play: play_land Mountain
t1 draw: cast_spell Grapeshot
t1 play: pass_priority
t1 play: pass_priority
";

#[test]
fn the_last_takeover_point_is_the_one_before_the_first_cast_of_the_finisher() {
    let scenario = parse(NAME, TWO_CASTS).expect("the text parses");
    assert_eq!(scenario.finisher_cast(), Some(FIRST_CAST));
    let expected: Vec<usize> = (LAST_TURN_START..=FIRST_CAST).collect();
    assert_eq!(scenario.takeovers(), expected);
}

#[test]
fn a_line_with_no_finisher_takes_over_up_to_its_last_step() {
    let scenario = parse(NAME, NO_FINISHER).expect("the text parses");
    assert_eq!(scenario.finisher_cast(), None);
    let expected: Vec<usize> = (0..scenario.steps.len()).collect();
    assert_eq!(scenario.takeovers(), expected);
}

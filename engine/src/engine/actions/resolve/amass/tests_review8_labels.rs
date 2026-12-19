use super::army_option_labels;
use crate::game::card::{CardDefinition, CardType};
use crate::game::counter::CounterType;
use crate::game::state::tests_helper::{add_object, two_player_game};

fn army(state: &mut crate::game::state::GameState, name: &str) -> crate::game::card::ObjectId {
    let id = add_object(
        state,
        "alice",
        CardDefinition {
            name: name.into(),
            card_types: vec![CardType::Creature],
            power: Some(0),
            toughness: Some(0),
            ..Default::default()
        },
    );
    state.battlefield.insert(id);
    id
}

#[test]
fn equal_army_names_get_distinct_options() {
    let mut state = two_player_game();
    let first = army(&mut state, "Orc Army");
    let second = army(&mut state, "Orc Army");

    let labels = army_option_labels(&state, &[first, second]);

    assert_ne!(labels[0], labels[1]);
    assert_eq!(labels[0], "Orc Army (0 +1/+1 counters) #1");
    assert_eq!(labels[1], "Orc Army (0 +1/+1 counters) #2");

    state
        .objects
        .get_mut(&second)
        .unwrap()
        .add_counters(CounterType::plus_one_plus_one(), 2);
    let labels = army_option_labels(&state, &[first, second]);
    assert_ne!(labels[0], labels[1]);
    assert_eq!(labels[1], "Orc Army (2 +1/+1 counters)");
}

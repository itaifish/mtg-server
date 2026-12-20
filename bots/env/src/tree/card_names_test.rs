use super::{name_choices, OptionChoice};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn names_that_fit_are_offered_by_name() {
    let options = names(&["Ajani", "Bolt", "Abrade"]);
    assert_eq!(
        name_choices(&options, "", 3),
        vec![
            OptionChoice::Index(0),
            OptionChoice::Index(1),
            OptionChoice::Index(2)
        ]
    );
}

#[test]
fn too_many_names_become_a_choice_of_the_next_letter() {
    let options = names(&["Bolt", "Ajani", "Abrade", "Counterspell"]);
    assert_eq!(
        name_choices(&options, "", 2),
        vec![
            OptionChoice::Letter('A'),
            OptionChoice::Letter('B'),
            OptionChoice::Letter('C')
        ]
    );
    assert_eq!(
        name_choices(&options, "A", 2),
        vec![OptionChoice::Index(1), OptionChoice::Index(2)]
    );
}

#[test]
fn a_name_that_is_the_prefix_is_offered_beside_the_letters() {
    let options = names(&["Opt", "Optimus", "Opal", "Ophiomancer"]);
    assert_eq!(
        name_choices(&options, "Opt", 1),
        vec![OptionChoice::Index(0), OptionChoice::Letter('i')]
    );
}

/// Every name stays reachable and no step exceeds the limit, for a list
/// four times wider than the limit. A step offers at most one letter per
/// digit here, so a limit of 12 holds the ten digits.
#[test]
fn every_name_is_reachable_within_the_limit() {
    let limit = 12;
    let options: Vec<String> = (0..limit * 4).map(|n| format!("Card {n:03}")).collect();
    let mut reached = vec![];
    let mut prefixes = vec![String::new()];
    while let Some(prefix) = prefixes.pop() {
        let choices = name_choices(&options, &prefix, limit);
        assert!(
            choices.len() <= limit,
            "{prefix:?} offers {}",
            choices.len()
        );
        for choice in choices {
            match choice {
                OptionChoice::Index(index) => reached.push(index),
                OptionChoice::Letter(letter) => prefixes.push(format!("{prefix}{letter}")),
            }
        }
    }
    reached.sort_unstable();
    let all: Vec<u32> = (0..u32::try_from(options.len()).expect("small")).collect();
    assert_eq!(reached, all);
}

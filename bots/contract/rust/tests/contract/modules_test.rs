use mtg_bots_contract::features::{paths, semantic};
use mtg_bots_contract::modules::{embedded, is_module, parse, render, ModuleVariant};
use serde_json::json;

fn variant(wrapper: &str, module: &str) -> ModuleVariant {
    ModuleVariant {
        wrapper: wrapper.to_owned(),
        module: module.to_owned(),
    }
}

#[test]
fn the_module_list_round_trips_sorted() {
    let variants = [variant("Rule", "Ponza"), variant("Extended", "Burn")];
    let text = render(&variants);
    assert_eq!(text, "wrapper,module\nExtended,Burn\nRule,Ponza\n");
    assert_eq!(
        parse(&text).expect("parses"),
        vec![variant("Extended", "Burn"), variant("Rule", "Ponza")]
    );
}

#[test]
fn a_bad_module_list_fails() {
    assert!(parse("module\n").is_err());
    assert!(parse("wrapper,module\nRule\n").is_err());
    assert!(parse("wrapper,module\n,Ponza\n").is_err());
}

#[test]
fn a_module_counts_only_under_its_wrapper() {
    assert!(embedded().contains(&variant("Rule", "Ponza")));
    assert!(is_module("Ponza", Some("Rule")));
    assert!(!is_module("Ponza", Some("Battlefield")));
    assert!(!is_module("Ponza", None));
}

/// `{"Rule": {"Ponza": ..}}` loses the module layer and keeps the rule.
#[test]
fn a_rule_module_is_lifted_away() {
    let card = json!({"abilities": {"static": [{"Rule": {"Ponza": "UncastCreaturesAreExiled"}}]}});
    assert_eq!(
        semantic(&card),
        json!({"abilities": {"static": [{"Rule": "UncastCreaturesAreExiled"}]}})
    );
    assert!(paths(&card)
        .iter()
        .all(|path| !path.split('/').any(|segment| segment == "Ponza")));
}

/// The items of `casting/modes/options` count from 0, as a `mode`
/// candidate's `index` does, and the activated abilities of a zone count
/// from 1, as `ability_index` does.
#[test]
fn modes_and_activated_abilities_carry_their_position() {
    let card = json!({
        "casting": {"modes": {"options": [{"effect": "A"}, {"effect": "B"}]}},
        "abilities": {"activated": {"Battlefield": [{"effect": "C"}, {"effect": "D"}]}}
    });
    let emitted = paths(&card);
    for path in [
        "casting/modes/options/#0/effect/=A",
        "casting/modes/options/#1/effect/=B",
        "abilities/activated/Battlefield/#1/effect/=C",
        "abilities/activated/Battlefield/#2/effect/=D",
    ] {
        assert!(
            emitted.iter().any(|known| known == path),
            "{path}: {emitted:#?}"
        );
    }
}

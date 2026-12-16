//! The purposeful bot holds a sweeper back while it is ahead on creatures,
//! so it has to know a sweeper when it sees one.

use super::sweepers::hits_every_side;
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::free_spell;
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::{ControllerFilter, Effect, Selector, TargetSpec};

/// "Destroy all creatures" and "destroy each artifact, creature, and
/// enchantment with mana value ...".
const SWEEPERS: [&str; 2] = ["Supreme Verdict", "Wrath of the Skies"];
/// Spells that draw cards, or that have one target.
const OTHER_SPELLS: [&str; 4] = [
    "Preordain",
    "Lightning Bolt",
    "Prismatic Ending",
    "Orim's Chant",
];

fn card(name: &str) -> &'static CardDefinition {
    card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"))
}

fn destroy_each_creature_of(controller: ControllerFilter) -> CardDefinition {
    let effect = Effect::Destroy {
        target: TargetSpec::Each(Selector::Creatures {
            controller,
            filters: vec![],
        }),
    };
    free_spell(CardType::Sorcery, effect)
}

#[test]
fn the_sweepers_of_the_decks_hit_every_side() {
    for name in SWEEPERS {
        assert!(hits_every_side(card(name)), "{name}");
    }
}

#[test]
fn a_spell_that_is_no_sweeper_does_not_hit_every_side() {
    for name in OTHER_SPELLS {
        assert!(!hits_every_side(card(name)), "{name}");
    }
}

#[test]
fn a_sweep_is_found_inside_another_effect_and_only_when_it_takes_every_side() {
    let any_side = destroy_each_creature_of(ControllerFilter::Any);
    let nested = free_spell(
        CardType::Sorcery,
        Effect::Sequence(vec![any_side.spell_effect.clone().unwrap()]),
    );
    assert!(hits_every_side(&any_side));
    assert!(hits_every_side(&nested));
    for one_side in [ControllerFilter::You, ControllerFilter::Opponent] {
        assert!(!hits_every_side(&destroy_each_creature_of(one_side)));
    }
}

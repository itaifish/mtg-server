//! CR 113.7a: an ability on the stack exists apart from its source. Every
//! ability in the registry that sacrifices its source as a cost keeps its
//! effect on the stack after the source is gone, and resolves.

use super::tests_rakdos_support::settle;
use super::tests_support::{custom_permanent, game, in_graveyard, in_library, ALICE, BOB};
use super::{registry_cards, tokens};
use crate::engine::actions::tests_support::creature;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::ability::{all_activated, AbilityCost, AbilityEffect, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::mana::{ManaSymbol, ManaType, SymbolPayment};
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;
use crate::store::action::GameAction;

/// CR 111.10: the predefined tokens that sacrifice themselves.
const TOKENS: [&str; 4] = ["Treasure", "Eldrazi Spawn", "Clue", "Food"];
const BASIC_LANDS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
const MANA_TYPES: [ManaType; 6] = [
    ManaType::White,
    ManaType::Blue,
    ManaType::Black,
    ManaType::Red,
    ManaType::Green,
    ManaType::Colorless,
];
const PLENTY_OF_MANA: u32 = 20;
const LIBRARY_COPIES: usize = 2;

/// The abilities that the board of this test cannot activate, with what
/// each one needs.
const NOT_ACTIVATED: [(&str, usize, &str); 4] = [
    (
        "Mirrorpool",
        1,
        "an instant or sorcery spell you control on the stack",
    ),
    ("Field of Ruin", 1, "a nonbasic land an opponent controls"),
    (
        "Demolition Field",
        1,
        "a nonbasic land an opponent controls",
    ),
    ("Barbarian Ring", 1, "seven or more cards in your graveyard"),
];

struct Case {
    card: CardDefinition,
    index: usize,
    ability: ActivatedAbility,
}

impl Case {
    fn label(&self) -> String {
        format!("{} ability {}", self.card.name, self.index)
    }
}

fn sacrifices_itself(ability: &ActivatedAbility) -> bool {
    ability.costs.contains(&AbilityCost::SacrificeSelf)
}

/// Every ability of a registered card or a predefined token that
/// sacrifices its source from the battlefield.
fn cases() -> Vec<Case> {
    let token_cards = TOKENS.iter().map(|name| {
        let token = tokens::by_name(name).unwrap_or_else(|| panic!("no token named {name}"));
        CardDefinition::from(token)
    });
    let faces = registry_cards()
        .iter()
        .flat_map(|card| [Some(card.clone()), card.back_face.as_deref().cloned()])
        .flatten();
    faces
        .chain(token_cards)
        .flat_map(|card| {
            all_activated(&card, ZoneType::Battlefield)
                .into_iter()
                .enumerate()
                .filter(|(_, ability)| sacrifices_itself(ability))
                .map(|(index, ability)| Case {
                    card: card.clone(),
                    index,
                    ability,
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn of_type(name: &str, card_type: CardType) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        card_types: vec![card_type],
        ..Default::default()
    }
}

/// Alice controls the source of the case with the counters its costs
/// remove, and has mana of every type. Both players have a creature, an
/// artifact, an enchantment, a card in the graveyard and basic lands in
/// the library, so the ability has targets and something to find.
fn board(case: &Case) -> (GameState, ObjectId) {
    let mut state = game();
    for player in [ALICE, BOB] {
        custom_permanent(&mut state, player, creature(2, 2));
        custom_permanent(
            &mut state,
            player,
            of_type("Test Artifact", CardType::Artifact),
        );
        custom_permanent(
            &mut state,
            player,
            of_type("Test Enchantment", CardType::Enchantment),
        );
        in_graveyard(&mut state, player, BASIC_LANDS[0]);
        for _ in 0..LIBRARY_COPIES {
            in_library(&mut state, player, &BASIC_LANDS);
        }
    }
    let source = custom_permanent(&mut state, ALICE, case.card.clone());
    for cost in &case.ability.costs {
        if let AbilityCost::RemoveCounters { counter, count }
        | AbilityCost::RemoveCountersAmong { counter, count } = cost
        {
            let card = state.objects.get_mut(&source).unwrap();
            card.add_counters(counter.clone(), *count);
        }
    }
    let pool = &mut state.get_player_mut(ALICE).unwrap().mana_pool;
    for mana_type in MANA_TYPES {
        pool.add(mana_type, PLENTY_OF_MANA);
    }
    (state, source)
}

/// One payment for each symbol of the mana costs, from the pool of the
/// board.
fn payment(case: &Case) -> Vec<SymbolPayment> {
    case.ability
        .costs
        .iter()
        .filter_map(|cost| match cost {
            AbilityCost::Mana(cost) => Some(&cost.symbols),
            _ => None,
        })
        .flatten()
        .map(|symbol| {
            let paid_with = match symbol {
                ManaSymbol::Generic(amount) => vec![ManaType::Colorless; *amount as usize],
                ManaSymbol::Colored(color) => vec![ManaType::from(*color)],
                ManaSymbol::Colorless => vec![ManaType::Colorless],
                other => panic!("{}: no payment for {other}", case.label()),
            };
            SymbolPayment { paid_with }
        })
        .collect()
}

/// The first legal target of each target the ability takes. `None` when
/// the ability is not a legal action on the board.
fn first_targets(state: &GameState, source: ObjectId, index: usize) -> Option<Vec<SpellTarget>> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::ActivateAbility {
                object_id,
                ability_index,
                target_requirements,
                ..
            } if object_id == source && ability_index == index => Some(
                target_requirements
                    .iter()
                    .filter_map(|requirement| requirement.legal_targets.first().cloned())
                    .collect(),
            ),
            _ => None,
        })
}

fn mana_in_pool(state: &GameState) -> u32 {
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    MANA_TYPES
        .iter()
        .map(|mana_type| pool.available(*mana_type))
        .sum()
}

/// Activates a mana ability and checks that the mana arrived after the
/// source was sacrificed.
fn check_mana_ability(case: &Case) {
    let (mut state, source) = board(case);
    let before = mana_in_pool(&state);

    GameAction::ActivateManaAbility {
        object_id: source,
        ability_index: case.index,
        chosen_permanent: None,
        paying_for: None,
    }
    .apply(&mut state, ALICE)
    .unwrap_or_else(|error| panic!("{}: {error:?}", case.label()));

    assert!(!state.battlefield.contains(&source), "{}", case.label());
    assert!(mana_in_pool(&state) > before, "{}", case.label());
}

/// Activates an ability that uses the stack. Returns false when the board
/// has no way to activate it.
fn check_stack_ability(case: &Case) -> bool {
    let (mut state, source) = board(case);
    let Some(targets) = first_targets(&state, source, case.index) else {
        return false;
    };
    let AbilityEffect::Effect(expected) = &case.ability.effect else {
        panic!("{}: a mana effect on the stack", case.label());
    };

    GameAction::ActivateAbility {
        object_id: source,
        ability_index: case.index,
        targets,
        payment: payment(case),
        hold_priority: true,
    }
    .apply(&mut state, ALICE)
    .unwrap_or_else(|error| panic!("{}: {error:?}", case.label()));

    assert!(!state.battlefield.contains(&source), "{}", case.label());
    let on_stack = state.stack.entries().iter().any(|entry| {
        matches!(
            &entry.kind,
            StackEntryKind::Ability { source_id, effect, .. }
                if *source_id == source && effect.as_ref() == expected.as_ref()
        )
    });
    assert!(on_stack, "{}: the effect is not on the stack", case.label());

    settle(&mut state);
    assert!(state.stack.is_empty(), "{}", case.label());
    true
}

#[test]
fn every_ability_that_sacrifices_its_source_keeps_its_effect() {
    let cases = cases();
    let mut not_activated = vec![];
    let mut checked = 0;
    for case in &cases {
        if case.ability.is_mana_ability {
            check_mana_ability(case);
            checked += 1;
        } else if check_stack_ability(case) {
            checked += 1;
        } else {
            not_activated.push((case.card.name.clone(), case.index));
        }
    }

    let expected: Vec<(String, usize)> = NOT_ACTIVATED
        .iter()
        .map(|(name, index, _)| ((*name).to_string(), *index))
        .collect();
    assert_eq!(not_activated, expected);
    assert_eq!(checked + not_activated.len(), cases.len());
    assert!(checked > TOKENS.len());
}

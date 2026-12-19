use super::effect_label::{effect_label, effect_sentence};
use crate::game::card::CardType;
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedCondition, ExtendedEffect, ExtendedTargetKind};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, LibraryFilter, PlayerSpec, Selector, TargetKind,
    TargetSpec, TokenDefinition, TokenSource, Value, ANY_TARGET,
};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaType};
use crate::game::zone::ZoneType;

const FIRST_TARGET: usize = 0;

fn target(kinds: &[TargetKind]) -> TargetSpec {
    TargetSpec::Chosen {
        index: FIRST_TARGET,
        valid_kinds: kinds.to_vec(),
    }
}

fn restricted(kind: TargetKind, controller: ControllerFilter, filters: Vec<Filter>) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::Restricted {
        kind: Box::new(kind),
        controller,
        filters,
    })
}

fn your_creatures() -> Selector {
    Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![],
    }
}

fn draw(count: u32, player: PlayerSpec) -> Effect {
    Effect::DrawCards {
        count: Value::Constant(count),
        player,
    }
}

fn search(filter: LibraryFilter, destination: ZoneType, count: u32, tapped: bool) -> Effect {
    Effect::SearchLibrary {
        filter,
        destination,
        count,
        reveal: destination == ZoneType::Hand,
        tapped,
        shuffle: true,
    }
}

fn continuous(target: TargetSpec, modification: Modification) -> Effect {
    ExtendedEffect::Continuous {
        target,
        layer: Layer::Ability,
        modification,
        duration: Duration::UntilEndOfTurn,
    }
    .into()
}

fn sentence(effect: &Effect) -> String {
    effect_sentence(effect).unwrap_or_else(|| panic!("no sentence for {}", effect.name()))
}

#[test]
fn damage_names_its_amount_and_its_target() {
    let fixed = Effect::DealDamage {
        amount: Value::Constant(5),
        target: target(&ANY_TARGET),
    };
    let counted = Effect::DealDamage {
        amount: Value::Count(your_creatures()),
        target: target(&[TargetKind::Creature, TargetKind::Planeswalker]),
    };

    assert_eq!(sentence(&fixed), "Deal 5 damage to any target");
    assert_eq!(
        sentence(&counted),
        "Deal damage equal to the number of creatures you control to target creature or planeswalker"
    );
}

#[test]
fn a_player_other_than_the_controller_is_the_subject() {
    let gain = Effect::GainLife {
        amount: Value::Constant(3),
        player: PlayerSpec::Controller,
    };
    let lose = Effect::LoseLife {
        amount: Value::X,
        player: PlayerSpec::Opponent,
    };

    assert_eq!(sentence(&gain), "You gain 3 life");
    assert_eq!(sentence(&lose), "Each opponent loses X life");
    assert_eq!(sentence(&draw(1, PlayerSpec::Controller)), "Draw a card");
    assert_eq!(
        sentence(&draw(2, PlayerSpec::Each)),
        "Each player draws two cards"
    );
}

#[test]
fn a_target_named_twice_is_it_or_that_player_the_second_time() {
    let stun = Effect::Sequence(vec![
        Effect::Tap {
            target: target(&[TargetKind::Creature]),
        },
        Effect::AddCounters {
            target: target(&[TargetKind::Creature]),
            counter: CounterType::Stun,
            count: Value::Constant(2),
        },
    ]);
    let drain = Effect::Sequence(vec![
        draw(7, PlayerSpec::TargetPlayer(FIRST_TARGET)),
        Effect::LoseLife {
            amount: Value::Constant(7),
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        },
    ]);

    assert_eq!(
        sentence(&stun),
        "Tap target creature, then put two stun counters on it"
    );
    assert_eq!(
        sentence(&drain),
        "Target player draws seven cards, then that player loses 7 life"
    );
}

#[test]
fn a_declared_target_names_the_player_that_a_later_effect_takes() {
    let effect = Effect::Sequence(vec![
        ExtendedEffect::DeclareTarget {
            index: FIRST_TARGET,
            kinds: vec![TargetKind::Extended(ExtendedTargetKind::Opponent)],
        }
        .into(),
        Effect::Mill {
            count: Value::Constant(1),
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        },
    ]);

    assert_eq!(sentence(&effect), "Target opponent mills a card");
}

#[test]
fn counters_are_named_as_a_card_prints_them() {
    let on_source = Effect::AddCounters {
        target: TargetSpec::Source,
        counter: CounterType::plus_one_plus_one(),
        count: Value::Constant(1),
    };
    let on_each = Effect::AddCounters {
        target: TargetSpec::Each(Selector::Permanents {
            controller: ControllerFilter::You,
            filters: vec![Filter::HasSubtype("Cat".into())],
        }),
        counter: CounterType::Named("oil".into()),
        count: Value::X,
    };

    assert_eq!(
        sentence(&on_source),
        "Put a +1/+1 counter on this permanent"
    );
    assert_eq!(
        sentence(&on_each),
        "Put X oil counters on each Cat you control"
    );
}

#[test]
fn a_returned_card_goes_to_the_hand_of_its_owner() {
    let permanent = Effect::Bounce {
        target: target(&[
            restricted(TargetKind::Artifact, ControllerFilter::Opponent, vec![]),
            restricted(TargetKind::Creature, ControllerFilter::Opponent, vec![]),
        ]),
    };
    let card = Effect::Bounce {
        target: target(&[restricted(
            TargetKind::Extended(ExtendedTargetKind::CardInGraveyard),
            ControllerFilter::You,
            vec![],
        )]),
    };

    assert_eq!(
        sentence(&permanent),
        "Return target artifact or creature an opponent controls to its owner's hand"
    );
    assert_eq!(
        sentence(&card),
        "Return target card from your graveyard to your hand"
    );
}

#[test]
fn a_token_is_named_by_its_characteristics_or_by_its_name() {
    let elemental = TokenDefinition {
        name: "Elemental".into(),
        card_types: vec![CardType::Creature],
        subtypes: vec!["Elemental".into()],
        colors: vec![Color::Red],
        power: Some(1),
        toughness: Some(1),
        keywords: [(Keyword::Haste, 1)].into(),
        abilities: Default::default(),
    };
    let elementals = Effect::CreateToken {
        token: TokenSource::Defined(Box::new(elemental)),
        count: Value::Constant(2),
        player: PlayerSpec::Controller,
    };
    let food = Effect::CreateToken {
        token: TokenSource::Named("Food".into()),
        count: Value::Constant(1),
        player: PlayerSpec::Controller,
    };

    assert_eq!(
        sentence(&elementals),
        "Create two 1/1 red Elemental creature tokens with haste"
    );
    assert_eq!(sentence(&food), "Create a Food token");
}

#[test]
fn a_search_names_the_card_and_where_it_goes() {
    let fetch = LibraryFilter {
        card_types: vec![CardType::Land],
        any_subtypes: vec!["Swamp".into(), "Forest".into()],
        ..Default::default()
    };
    let basics = LibraryFilter {
        card_types: vec![CardType::Land],
        basic: true,
        ..Default::default()
    };
    let cheap = LibraryFilter {
        mana_value_at_most: Some(0),
        ..Default::default()
    };

    assert_eq!(
        sentence(&search(fetch, ZoneType::Battlefield, 1, false)),
        "Search your library for a Swamp or Forest card, put it onto the battlefield, then shuffle"
    );
    assert_eq!(
        sentence(&search(basics, ZoneType::Battlefield, 2, true)),
        "Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle"
    );
    assert_eq!(
        sentence(&search(cheap, ZoneType::Hand, 1, false)),
        "Search your library for a card with mana value 0, reveal it, put it into your hand, then shuffle"
    );
}

#[test]
fn mana_and_energy_are_written_as_symbols() {
    let mana = Effect::AddMana {
        mana_type: ManaType::Colorless,
        amount: Value::Constant(3),
        player: PlayerSpec::Controller,
    };
    let energy = Effect::GainEnergy {
        amount: Value::Constant(2),
        player: PlayerSpec::Controller,
    };

    assert_eq!(sentence(&mana), "Add {C}{C}{C}");
    assert_eq!(sentence(&energy), "You get {E}{E}");
}

#[test]
fn continuous_effects_on_the_same_object_make_one_sentence() {
    let becomes = Effect::Sequence(vec![
        continuous(
            TargetSpec::Source,
            Modification::AddTypes {
                card_types: vec![CardType::Creature],
                subtypes: vec!["Elemental".into()],
                supertypes: vec![],
            },
        ),
        continuous(
            TargetSpec::Source,
            Modification::SetColors(vec![Color::White, Color::Blue]),
        ),
        continuous(
            TargetSpec::Source,
            Modification::AddKeyword(Keyword::Flying),
        ),
        continuous(
            TargetSpec::Source,
            Modification::SetPT {
                power: 4,
                toughness: 4,
            },
        ),
    ]);
    let opposing = TargetSpec::Each(Selector::Permanents {
        controller: ControllerFilter::Opponent,
        filters: vec![],
    });
    let loses = Effect::Sequence(vec![
        continuous(
            opposing.clone(),
            Modification::RemoveKeyword(Keyword::Hexproof),
        ),
        continuous(
            opposing,
            Modification::RemoveKeyword(Keyword::Indestructible),
        ),
    ]);

    assert_eq!(
        sentence(&becomes),
        "This permanent becomes a 4/4 white and blue Elemental creature with flying until end of turn"
    );
    assert_eq!(
        sentence(&loses),
        "Each permanent your opponents control loses hexproof and indestructible until end of turn"
    );
}

#[test]
fn a_condition_follows_the_effect_it_decides() {
    let effect = Effect::Conditional {
        condition: Condition::Extended(ExtendedCondition::ControlPermanentOtherThanSource {
            selector: Selector::Permanents {
                controller: ControllerFilter::You,
                filters: vec![Filter::HasColor(Color::Blue)],
            },
        }),
        then_effect: Box::new(draw(1, PlayerSpec::Controller)),
        else_effect: None,
    };

    assert_eq!(
        sentence(&effect),
        "Draw a card if you control another blue permanent"
    );
}

#[test]
fn a_sequence_with_no_effects_says_that_nothing_happens() {
    assert_eq!(
        sentence(&Effect::Sequence(vec![])),
        "This ability does nothing"
    );
}

#[test]
fn an_effect_with_a_part_that_has_no_sentence_has_no_sentence() {
    let custom = Effect::Custom {
        name: "PlaceholderEffect".into(),
    };
    let effect = Effect::Sequence(vec![draw(1, PlayerSpec::Controller), custom]);

    assert_eq!(effect_sentence(&effect), None);
    assert_eq!(effect_label(&effect), "Sequence");
}

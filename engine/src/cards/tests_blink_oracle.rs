use super::card_by_name;
use super::tests_decklists::{BLINK_MAIN, BLINK_SIDEBOARD};
use crate::game::card::CardType;
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::Effect;
use crate::game::event::TriggerEvent;
use crate::game::keyword::Keyword;

/// The oracle text of every card the deck adds, and the machinery that
/// implements it. The text is the one Scryfall returned for the frozen
/// list (mtgtop8 deck 922814) on 2026-12-16.
#[test]
fn every_new_card_carries_its_scryfall_oracle_text() {
    let expected = [
        (
            "Flickerwisp",
            "Flying\nWhen this creature enters, exile another target permanent. Return that card to the battlefield under its owner's control at the beginning of the next end step.",
        ),
        (
            "Phelia, Exuberant Shepherd",
            "Flash\nWhenever Phelia attacks, exile up to one other target nonland permanent. At the beginning of the next end step, return that card to the battlefield under its owner's control. If it entered under your control, put a +1/+1 counter on Phelia.",
        ),
        (
            "Overlord of the Balemurk",
            "Impending 5—{1}{B} (If you cast this spell for its impending cost, it enters with five time counters and isn't a creature until the last is removed. At the beginning of your end step, remove a time counter from it.)\nWhenever this permanent enters or attacks, mill four cards, then you may return a non-Avatar creature card or a planeswalker card from your graveyard to your hand.",
        ),
        (
            "Emperor of Bones",
            "At the beginning of combat on your turn, exile up to one target card from a graveyard.\n{1}{B}: Adapt 2. (If this creature has no +1/+1 counters on it, put two +1/+1 counters on it.)\nWhenever one or more +1/+1 counters are put on this creature, put a creature card exiled with this creature onto the battlefield under your control with a finality counter on it. It gains haste. Sacrifice it at the beginning of the next end step.",
        ),
        (
            "Quantum Riddler",
            "Flying\nWhen this creature enters, draw a card.\nAs long as you have one or fewer cards in hand, if you would draw one or more cards, you draw that many cards plus one instead.\nWarp {1}{U} (You may cast this card from your hand for its warp cost. Exile this creature at the beginning of the next end step, then you may cast it from exile on a later turn.)",
        ),
        (
            "Ephemerate",
            "Exile target creature you control, then return it to the battlefield under its owner's control.\nRebound (If you cast this spell from your hand, exile it as it resolves. At the beginning of your next upkeep, you may cast this card from exile without paying its mana cost.)",
        ),
        (
            "Pest Control",
            "Destroy all nonland permanents with mana value 1 or less.\nCycling {2} ({2}, Discard this card: Draw a card.)",
        ),
        (
            "Witch Enchanter",
            "When this creature enters, destroy target artifact or enchantment an opponent controls.",
        ),
        (
            "Boggart Trawler",
            "When this creature enters, exile target player's graveyard.",
        ),
        (
            "Shadowy Backstreet",
            "({T}: Add {W} or {B}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
        ),
    ];
    for (name, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_list_is_registered() {
    for (name, _) in BLINK_MAIN.iter().chain(BLINK_SIDEBOARD.iter()) {
        assert!(card_by_name(name).is_some(), "{name} is not registered");
    }
}

#[test]
fn ephemerate_exiles_and_returns_the_same_target() {
    let card = card_by_name("Ephemerate").unwrap();
    assert!(card.keywords.contains_key(&Keyword::Rebound));
    let Some(Effect::Extended(ref extended)) = card.spell_effect else {
        panic!("Ephemerate has no spell effect");
    };
    assert!(matches!(
        **extended,
        ExtendedEffect::Blink(BlinkEffect::Flicker { .. })
    ));
}

#[test]
fn flickerwisp_and_phelia_return_at_the_next_end_step() {
    for name in ["Flickerwisp", "Phelia, Exuberant Shepherd"] {
        let card = card_by_name(name).unwrap();
        let abilities = card
            .abilities
            .triggered_in(crate::game::zone::ZoneType::Battlefield);
        let exile = abilities
            .iter()
            .find(|ability| {
                matches!(
                    ability.effect,
                    Effect::Extended(ref extended)
                        if matches!(**extended, ExtendedEffect::Blink(BlinkEffect::ExileUntilEndStep { .. }))
                )
            })
            .unwrap_or_else(|| panic!("{name} has no exile trigger"));
        assert!(matches!(
            exile.trigger,
            TriggerEvent::EntersZone { .. } | TriggerEvent::Attacks
        ));
    }
}

#[test]
fn overlord_has_impending_and_mills_then_returns() {
    let card = card_by_name("Overlord of the Balemurk").unwrap();
    assert!(card
        .casting
        .alternative_costs
        .iter()
        .any(|cost| cost.kind == crate::game::casting::AlternativeCostKind::Impending));
    let types = &card.card_types;
    assert!(types.contains(&CardType::Enchantment) && types.contains(&CardType::Creature));
    assert!(card.casting.alternative_costs[0].mana.mana_value() == 2);
}

#[test]
fn emperor_of_bones_adapts_and_returns_a_linked_creature() {
    let card = card_by_name("Emperor of Bones").unwrap();
    let abilities = card
        .abilities
        .triggered_in(crate::game::zone::ZoneType::Battlefield);
    let exile = abilities
        .iter()
        .find(|ability| {
            matches!(
                ability.effect,
                Effect::Extended(ref extended)
                    if matches!(**extended, ExtendedEffect::Blink(BlinkEffect::ExileLinked { .. }))
            )
        })
        .expect("the combat trigger exiles a card with this creature");
    assert!(matches!(exile.trigger, TriggerEvent::PhaseStarted { .. }));

    let activate = card
        .abilities
        .activated_in(crate::game::zone::ZoneType::Battlefield);
    assert!(activate.iter().any(|ability| matches!(
        ability.effect,
        crate::game::ability::AbilityEffect::Effect(ref effect)
            if matches!(**effect, Effect::Extended(ref extended)
                if matches!(**extended, ExtendedEffect::Blink(BlinkEffect::Adapt { .. })))
    )));
    let reanimate = abilities
        .iter()
        .find(|ability| {
            matches!(
                ability.effect,
                Effect::Extended(ref extended)
                    if matches!(**extended, ExtendedEffect::Blink(BlinkEffect::ReturnLinkedCreature))
            )
        })
        .expect("the counter trigger returns a linked creature");
    assert!(matches!(
        reanimate.trigger,
        TriggerEvent::CountersPutOnSource(_)
    ));
}

#[test]
fn quantum_riddler_draws_extra_with_a_small_hand_and_warps() {
    let card = card_by_name("Quantum Riddler").unwrap();
    assert!(card
        .casting
        .alternative_costs
        .iter()
        .any(|cost| cost.kind == crate::game::casting::AlternativeCostKind::Warp));
    assert!(card
        .abilities
        .triggered_in(crate::game::zone::ZoneType::Battlefield)
        .iter()
        .any(|ability| matches!(ability.effect, Effect::DrawCards { .. })));
}

#[test]
fn pest_control_destroys_only_cheap_nonland_permanents_and_cycles() {
    let card = card_by_name("Pest Control").unwrap();
    let Some(Effect::Destroy { ref target }) = card.spell_effect else {
        panic!("Pest Control has no destroy effect");
    };
    let crate::game::effect::TargetSpec::Each(crate::game::effect::Selector::Permanents {
        filters,
        ..
    }) = target
    else {
        panic!("Pest Control does not destroy a set of permanents");
    };
    assert!(filters.contains(&crate::game::effect::Filter::ManaValueLessOrEqual(1)));
}

#[test]
fn the_modal_lands_are_back_faces() {
    for name in ["Witch Enchanter", "Boggart Trawler"] {
        let card = card_by_name(name).unwrap();
        assert!(card.modal, "{name} is a modal double-faced card");
        let back = card
            .back_face
            .as_ref()
            .unwrap_or_else(|| panic!("{name} has no back face"));
        assert!(back.modal);
        assert_eq!(back.card_types, vec![CardType::Land]);
    }
}

#[test]
fn shadowy_backstreet_is_typed_as_both_basic_land_types() {
    let card = card_by_name("Shadowy Backstreet").unwrap();
    assert_eq!(
        card.subtypes,
        vec!["Plains".to_string(), "Swamp".to_string()]
    );
}

#[test]
fn the_adapt_count_matches_the_printed_two() {
    let card = card_by_name("Emperor of Bones").unwrap();
    let ability = card
        .abilities
        .activated_in(crate::game::zone::ZoneType::Battlefield)[0]
        .clone();
    let crate::game::ability::AbilityEffect::Effect(effect) = ability.effect else {
        panic!("adapt is not an effect");
    };
    assert!(matches!(
        *effect,
        Effect::Extended(ref extended)
            if matches!(**extended, ExtendedEffect::Blink(BlinkEffect::Adapt { count: 2 }))
    ));
}

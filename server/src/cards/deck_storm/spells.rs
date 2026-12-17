use std::collections::BTreeMap;

use super::super::builders::{any_target, chosen, cost, instant, sorcery, M1, M2, M3, M4, R};
use crate::cards::tokens::goblin;
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{
    AlternativeCost, AlternativeCostKind, CastingRules, CostComponent, Splice,
};
use crate::game::effect::combo::ComboEffect;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ExtendedValue};
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetSpec, TokenSource, Value,
};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaSymbol, ManaType};
use crate::game::zone::ZoneType;

const PYRETIC_ID: &str = "86ef6474-613f-41fb-931c-d4279b03ed99";
const MANAMORPHOSE_ID: &str = "89c83a6d-f6c8-4984-a888-0db62dfb93b1";
const RECKLESS_ID: &str = "584cf0fd-112a-4ca6-9c0e-1f3228a7d325";
const DESPERATE_ID: &str = "3620ab8f-b693-4225-bb96-5ca3cb3fa465";
const HEX_ID: &str = "2283729c-11db-471c-9f63-46092c97bd00";
const PAST_IN_FLAMES_ID: &str = "37a18736-5fe2-4897-809b-013497bdd890";
const TWINNED_ID: &str = "fa1cc78f-26bc-4d5d-973b-7cb7d7490973";
const WISH_ID: &str = "2ccbf0ee-c856-4f67-8579-811fe8571a2e";
const WRENN_ID: &str = "a7d8c99c-cd44-4bad-82e6-7c7cff9bd89f";
const GRAPESHOT_ID: &str = "ebd2d760-5ad8-4027-b124-171822f3edfe";
const EMPTY_WARRENS_ID: &str = "3a59c882-8bb8-49ba-862f-125020dd5bec";
const BROTHERHOOD_ID: &str = "fe7bf8ca-88ae-4c6d-8d71-ef170a87c0d0";
const ARCANE: &str = "Arcane";
const DESPERATE_SPLICE: [ManaSymbol; 2] = [M1, R];
const TWINNED_DISCARD: u32 = 1;
/// "If this spell wasn't cast from your hand, draw two cards instead."
const TWINNED_OTHERWISE: u32 = 2;
const GRAPESHOT_TARGET: usize = 0;
const STORM_INSTANCES: u32 = 1;
const RITUAL_MANA: u32 = 3;
const MANAMORPHOSE_MANA: u32 = 2;
const ONE_CARD: u32 = 1;
const IMPULSE_COUNT: u32 = 2;
const GRAPESHOT_DAMAGE: u32 = 1;
const WARREN_TOKENS: u32 = 2;
const BROTHERHOOD_DAMAGE: u32 = 3;
const DESTROY_MAX_MANA_VALUE: u32 = 3;
const PAST_IN_FLAMES_FLASHBACK: [ManaSymbol; 2] = [M4, R];
const TWINNED_HYBRID: ManaSymbol = ManaSymbol::Hybrid(Color::Blue, Color::Red);

const PYRETIC_TEXT: &str = "Add {R}{R}{R}.";
const MANAMORPHOSE_TEXT: &str = "Add two mana in any combination of colors.\nDraw a card.";
const RECKLESS_TEXT: &str =
    "Exile the top two cards of your library. Until the end of your next turn, you may play those cards.";
const DESPERATE_TEXT: &str = "Add {R}{R}{R}.\nSplice onto Arcane {1}{R} (As you cast an Arcane spell, you may reveal this card from your hand and pay its splice cost. If you do, add this card's effects to that spell.)";
const HEX_TEXT: &str = "Exile all the cards from your hand, then draw that many cards. Until the end of your next turn, you may play cards exiled this way.";
const PAST_IN_FLAMES_TEXT: &str = "Each instant and sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost.\nFlashback {4}{R} (You may cast this card from your graveyard for its flashback cost. Then exile it.)";
const TWINNED_TEXT: &str = "Draw a card. If this spell wasn't cast from your hand, draw two cards instead.\nFlashback—{1}{U/R}{U/R}, Discard a card. (You may cast this card from your graveyard for its flashback cost. Then exile it.)";
const WISH_TEXT: &str = "You may play a card you own from outside the game this turn.";
const WRENN_TEXT: &str =
    "Exile the top two cards of your library. Until the end of your next turn, you may play those cards.";
const GRAPESHOT_TEXT: &str = "Grapeshot deals 1 damage to any target.\nStorm (When you cast this spell, copy it for each spell cast before it this turn. You may choose new targets for the copies.)";
const EMPTY_WARRENS_TEXT: &str = "Create two 1/1 red Goblin creature tokens.\nStorm (When you cast this spell, copy it for each spell cast before it this turn.)";
const BROTHERHOOD_TEXT: &str = "Choose one —\n• Brotherhood's End deals 3 damage to each creature and each planeswalker.\n• Destroy all artifacts with mana value 3 or less.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        pyretic_ritual(),
        manamorphose(),
        reckless_impulse(),
        desperate_ritual(),
        hex_magic(),
        past_in_flames(),
        twinned_vision(),
        wish(),
        wrenns_resolve(),
        grapeshot(),
        empty_the_warrens(),
        brotherhoods_end(),
    ]
}

fn red_ritual(name: &str, oracle_id: &str, rules_text: &str) -> CardDefinition {
    CardDefinition {
        rules_text: rules_text.into(),
        ..instant(
            name,
            oracle_id,
            cost(&[M1, R]),
            &[Color::Red],
            Effect::AddMana {
                mana_type: ManaType::Red,
                amount: Value::Constant(RITUAL_MANA),
                player: PlayerSpec::Controller,
            },
        )
    }
}

fn pyretic_ritual() -> CardDefinition {
    red_ritual("Pyretic Ritual", PYRETIC_ID, PYRETIC_TEXT)
}

/// CR 702.47a: "Splice onto Arcane {1}{R}".
fn desperate_ritual() -> CardDefinition {
    let mut card = red_ritual("Desperate Ritual", DESPERATE_ID, DESPERATE_TEXT);
    card.subtypes = vec![ARCANE.into()];
    card.casting.splice = Some(Splice {
        onto_subtype: ARCANE.into(),
        cost: cost(&DESPERATE_SPLICE),
    });
    card
}

fn manamorphose() -> CardDefinition {
    CardDefinition {
        rules_text: MANAMORPHOSE_TEXT.into(),
        ..instant(
            "Manamorphose",
            MANAMORPHOSE_ID,
            cost(&[M1, ManaSymbol::Hybrid(Color::Red, Color::Green)]),
            &[Color::Red, Color::Green],
            Effect::Sequence(vec![
                ComboEffect::AddManaAnyColor {
                    remaining: MANAMORPHOSE_MANA,
                    player: PlayerSpec::Controller,
                }
                .into(),
                Effect::DrawCards {
                    count: Value::Constant(ONE_CARD),
                    player: PlayerSpec::Controller,
                },
            ]),
        )
    }
}

fn impulse(name: &str, oracle_id: &str, rules_text: &str) -> CardDefinition {
    CardDefinition {
        rules_text: rules_text.into(),
        ..sorcery(
            name,
            oracle_id,
            cost(&[M1, R]),
            &[Color::Red],
            ComboEffect::ImpulseDraw {
                count: IMPULSE_COUNT,
            }
            .into(),
        )
    }
}

fn reckless_impulse() -> CardDefinition {
    impulse("Reckless Impulse", RECKLESS_ID, RECKLESS_TEXT)
}

fn wrenns_resolve() -> CardDefinition {
    impulse("Wrenn's Resolve", WRENN_ID, WRENN_TEXT)
}

fn hex_magic() -> CardDefinition {
    CardDefinition {
        subtypes: vec![ARCANE.into()],
        rules_text: HEX_TEXT.into(),
        ..sorcery(
            "Hex Magic",
            HEX_ID,
            cost(&[M2, R]),
            &[Color::Red],
            ComboEffect::ExileHandThenDraw.into(),
        )
    }
}

fn past_in_flames() -> CardDefinition {
    CardDefinition {
        rules_text: PAST_IN_FLAMES_TEXT.into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost {
                kind: AlternativeCostKind::Flashback,
                mana: cost(&PAST_IN_FLAMES_FLASHBACK),
                from_zone: ZoneType::Graveyard,
                components: vec![],
                any_turn: false,
                your_turn_only: false,
            }],
            ..Default::default()
        },
        ..sorcery(
            "Past in Flames",
            PAST_IN_FLAMES_ID,
            cost(&[M3, R]),
            &[Color::Red],
            ComboEffect::GrantFlashback {
                card_types: vec![CardType::Instant, CardType::Sorcery],
            }
            .into(),
        )
    }
}

/// CR 702.34a: flashback for {1}{U/R}{U/R} and a discarded card.
fn twinned_vision() -> CardDefinition {
    let flashback = AlternativeCost {
        kind: AlternativeCostKind::Flashback,
        mana: cost(&[M1, TWINNED_HYBRID, TWINNED_HYBRID]),
        from_zone: ZoneType::Graveyard,
        components: vec![CostComponent::Discard(TWINNED_DISCARD)],
        any_turn: false,
        your_turn_only: false,
    };
    CardDefinition {
        rules_text: TWINNED_TEXT.into(),
        casting: CastingRules {
            alternative_costs: vec![flashback],
            ..Default::default()
        },
        ..instant(
            "Twinned Vision",
            TWINNED_ID,
            cost(&[M1, TWINNED_HYBRID]),
            &[Color::Blue, Color::Red],
            Effect::DrawCards {
                count: Value::Extended(ExtendedValue::ByCastZone {
                    from_hand: ONE_CARD,
                    otherwise: TWINNED_OTHERWISE,
                }),
                player: PlayerSpec::Controller,
            },
        )
    }
}

fn wish() -> CardDefinition {
    CardDefinition {
        rules_text: WISH_TEXT.into(),
        ..sorcery(
            "Wish",
            WISH_ID,
            cost(&[M2, R]),
            &[Color::Red],
            ComboEffect::PlayFromOutsideTheGame.into(),
        )
    }
}

fn storm_keyword() -> BTreeMap<Keyword, u32> {
    BTreeMap::from([(Keyword::Storm, STORM_INSTANCES)])
}

fn grapeshot() -> CardDefinition {
    CardDefinition {
        rules_text: GRAPESHOT_TEXT.into(),
        keywords: storm_keyword(),
        ..sorcery(
            "Grapeshot",
            GRAPESHOT_ID,
            cost(&[M1, R]),
            &[Color::Red],
            Effect::DealDamage {
                amount: Value::Constant(GRAPESHOT_DAMAGE),
                target: chosen(GRAPESHOT_TARGET, any_target()),
            },
        )
    }
}

fn empty_the_warrens() -> CardDefinition {
    CardDefinition {
        rules_text: EMPTY_WARRENS_TEXT.into(),
        keywords: storm_keyword(),
        ..sorcery(
            "Empty the Warrens",
            EMPTY_WARRENS_ID,
            cost(&[M3, R]),
            &[Color::Red],
            Effect::CreateToken {
                token: TokenSource::Defined(Box::new(goblin())),
                count: Value::Constant(WARREN_TOKENS),
                player: PlayerSpec::Controller,
            },
        )
    }
}

fn brotherhoods_end() -> CardDefinition {
    let creatures_and_planeswalkers = Selector::Permanents {
        controller: ControllerFilter::Any,
        filters: vec![Filter::Extended(ExtendedFilter::AnyOf(vec![
            Filter::Extended(ExtendedFilter::CardType(CardType::Creature)),
            Filter::Extended(ExtendedFilter::CardType(CardType::Planeswalker)),
        ]))],
    };
    let damage_each = Effect::DealDamage {
        amount: Value::Constant(BROTHERHOOD_DAMAGE),
        target: TargetSpec::Each(creatures_and_planeswalkers),
    };
    let destroy_artifacts = ExtendedEffect::DestroyEach {
        card_types: vec![CardType::Artifact],
        max_mana_value: Value::Constant(DESTROY_MAX_MANA_VALUE),
    }
    .into();
    CardDefinition {
        rules_text: BROTHERHOOD_TEXT.into(),
        ..sorcery(
            "Brotherhood's End",
            BROTHERHOOD_ID,
            cost(&[M1, R, R]),
            &[Color::Red],
            Effect::Choose {
                count: ONE_CARD,
                options: vec![damage_each, destroy_artifacts],
            },
        )
    }
}

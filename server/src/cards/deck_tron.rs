use super::builders::{cost, on_battlefield, subtypes, FIRST_TARGET, M1, M2, M3, M4};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::continuous::{
    AffectedSelector, Duration, Layer, Modification, RuleAbility, StaticCondition, StaticContinuous,
};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{
    ExtendedEffect, ExtendedFilter, ExtendedTargetKind, ExtendedValue, NameChoicePurpose,
};
use crate::game::effect::{
    target_requirements, ControllerFilter, Effect, Filter, LibraryFilter, PlayerSpec, Selector,
    TargetKind, TargetSpec, Value,
};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaCost, ManaSymbol, ManaType};
use crate::game::zone::ZoneType;

const X: ManaSymbol = ManaSymbol::X;
const M7: ManaSymbol = ManaSymbol::Generic(7);
const M8: ManaSymbol = ManaSymbol::Generic(8);
const ONE: Value = Value::Constant(1);
const CHARGE: &str = "charge";
const OIL: &str = "oil";
const STATION_CHARGE: u32 = 5;
const SYLEX_DAMAGE: u32 = 10;
const SYLEX_OIL_COST: u32 = 10;
const PLANESWALKER_UGIN: &str = "Ugin";
const PLANESWALKER_KARN: &str = "Karn";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        expedition_map(),
        karn_the_great_creator(),
        ugin_eye_of_the_storms(),
        mind_stone(),
        walking_ballista(),
        disruptor_flute(),
        the_filigree_sylex(),
        extinguisher_battleship(),
        grafdiggers_cage(),
        sundering_titan(),
        liquimetal_coating(),
        ensnaring_bridge(),
        the_stone_brain(),
        tormods_crypt(),
    ]
}

fn card(card_type: CardType, name: &str, oracle_id: &str, mana_cost: ManaCost) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        mana_cost: Some(mana_cost),
        card_types: vec![card_type],
        ..Default::default()
    }
}

fn artifact(name: &str, oracle_id: &str, mana_cost: ManaCost) -> CardDefinition {
    card(CardType::Artifact, name, oracle_id, mana_cost)
}

fn statics(abilities: Vec<StaticAbility>) -> Abilities {
    Abilities {
        static_abilities: on_battlefield(abilities),
        ..Default::default()
    }
}

fn triggered(
    trigger: TriggerEvent,
    filters: Vec<TriggerFilter>,
    effect: Effect,
    description: &str,
) -> TriggeredAbility {
    TriggeredAbility {
        trigger,
        filters,
        needs_targets: !target_requirements(&effect).is_empty(),
        target_optional: false,
        effect,
        description: description.into(),
    }
}

fn enters(effect: Effect, description: &str) -> TriggeredAbility {
    triggered(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::IsSelf],
        effect,
        description,
    )
}

fn chosen(index: usize, kinds: Vec<TargetKind>) -> TargetSpec {
    TargetSpec::Chosen {
        index,
        valid_kinds: kinds,
    }
}

fn filter(extended: ExtendedFilter) -> Filter {
    Filter::Extended(extended)
}

fn not(filter: Filter) -> Filter {
    Filter::Extended(ExtendedFilter::Not(Box::new(filter)))
}

fn card_type(card_type: CardType) -> Filter {
    filter(ExtendedFilter::CardType(card_type))
}

fn colored() -> Filter {
    filter(ExtendedFilter::Colored)
}

fn restricted(kind: TargetKind, controller: ControllerFilter, filters: Vec<Filter>) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::Restricted {
        kind: Box::new(kind),
        controller,
        filters,
    })
}

fn colored_permanent() -> TargetKind {
    restricted(
        TargetKind::Permanent,
        ControllerFilter::Any,
        vec![colored()],
    )
}

fn noncreature_permanent() -> TargetKind {
    restricted(
        TargetKind::Permanent,
        ControllerFilter::Any,
        vec![not(card_type(CardType::Creature))],
    )
}

fn noncreature_artifact() -> TargetKind {
    restricted(
        TargetKind::Artifact,
        ControllerFilter::Any,
        vec![not(card_type(CardType::Creature))],
    )
}

fn any_target() -> Vec<TargetKind> {
    vec![
        TargetKind::Player,
        TargetKind::Creature,
        TargetKind::Planeswalker,
    ]
}

fn charge() -> CounterType {
    CounterType::Named(CHARGE.into())
}

fn oil() -> CounterType {
    CounterType::Named(OIL.into())
}

fn enters_with(counter: CounterType, count: Value) -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersWithValue { counter, count },
        is_self_replacement: true,
    }
}

fn expedition_map() -> CardDefinition {
    let ability = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[ManaSymbol::Generic(2)])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        Effect::SearchLibrary {
            filter: LibraryFilter {
                card_types: vec![CardType::Land],
                ..Default::default()
            },
            destination: ZoneType::Hand,
            count: 1,
            reveal: true,
            tapped: false,
            shuffle: true,
        },
    );
    CardDefinition {
        rules_text: "{2}, {T}, Sacrifice this artifact: Search your library for a land card, reveal it, put it into your hand, then shuffle.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            ..Default::default()
        },
        ..artifact(
            "Expedition Map",
            "8fcf50cd-e6d0-4516-850f-d42ee75dcc3a",
            cost(&[M1]),
        )
    }
}

fn mind_stone() -> CardDefinition {
    let draw = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M1])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        Effect::DrawCards {
            count: ONE,
            player: PlayerSpec::Controller,
        },
    );
    CardDefinition {
        rules_text: "{T}: Add {C}.\n{1}, {T}, Sacrifice this artifact: Draw a card.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Colorless), draw]),
            ..Default::default()
        },
        ..artifact(
            "Mind Stone",
            "c97361b5-af16-4a7b-af85-a429dbaf4ad2",
            cost(&[M2]),
        )
    }
}

fn karn_the_great_creator() -> CardDefinition {
    let no_artifact_abilities = RuleAbility::CantActivateAbilities {
        controller: ControllerFilter::Opponent,
        card_types: vec![CardType::Artifact],
        except_mana_abilities: false,
    };
    let animate = ActivatedAbility::loyalty(
        1,
        ExtendedEffect::AnimateArtifact {
            target: chosen(FIRST_TARGET, vec![noncreature_artifact()]),
        }
        .into(),
    )
    .optional_target();
    let wish = ActivatedAbility::loyalty(-2, ExtendedEffect::WishForArtifact.into());
    CardDefinition {
        name: "Karn, the Great Creator".into(),
        oracle_id: "a20dd48d-d344-4db1-b0e9-a2b71c3cc9d1".into(),
        mana_cost: Some(cost(&[M4])),
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&[PLANESWALKER_KARN]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(5),
        rules_text: "Activated abilities of artifacts your opponents control can't be activated.\n+1: Until your next turn, up to one target noncreature artifact becomes an artifact creature with power and toughness each equal to its mana value.\n-2: You may reveal an artifact card you own from outside the game or choose a face-up artifact card you own in exile. Put that card into your hand.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![animate, wish]),
            static_abilities: on_battlefield(vec![no_artifact_abilities.into()]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn ugin_eye_of_the_storms() -> CardDefinition {
    let mut cast_trigger = triggered(
        TriggerEvent::SpellCast,
        vec![TriggerFilter::IsSelf],
        Effect::Exile {
            target: chosen(FIRST_TARGET, vec![colored_permanent()]),
        },
        "When you cast this spell, exile up to one target permanent that's one or more colors.",
    );
    cast_trigger.target_optional = true;
    let mut colorless_spell_trigger = triggered(
        TriggerEvent::SpellCast,
        vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::ObjectMatches(vec![not(colored())]),
        ],
        Effect::Exile {
            target: chosen(FIRST_TARGET, vec![colored_permanent()]),
        },
        "Whenever you cast a colorless spell, exile up to one target permanent that's one or more colors.",
    );
    colorless_spell_trigger.target_optional = true;
    let plus_two = ActivatedAbility::loyalty(
        2,
        Effect::Sequence(vec![
            Effect::GainLife {
                amount: Value::Constant(3),
                player: PlayerSpec::Controller,
            },
            Effect::DrawCards {
                count: ONE,
                player: PlayerSpec::Controller,
            },
        ]),
    );
    let zero = ActivatedAbility::loyalty(
        0,
        Effect::AddMana {
            mana_type: ManaType::Colorless,
            amount: Value::Constant(3),
            player: PlayerSpec::Controller,
        },
    );
    let minus_eleven = ActivatedAbility::loyalty(
        -11,
        ExtendedEffect::SearchLibraryForFreeCast {
            filter: LibraryFilter {
                not_card_types: vec![CardType::Land],
                colorless: true,
                ..Default::default()
            },
        }
        .into(),
    );
    let mut triggered_abilities = on_battlefield(vec![colorless_spell_trigger]);
    triggered_abilities.insert(ZoneType::Stack, vec![cast_trigger]);
    CardDefinition {
        name: "Ugin, Eye of the Storms".into(),
        oracle_id: "5c58353a-fd60-4528-bf0d-669626cda0b2".into(),
        mana_cost: Some(cost(&[M7])),
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&[PLANESWALKER_UGIN]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(7),
        rules_text: "When you cast this spell, exile up to one target permanent that's one or more colors.\nWhenever you cast a colorless spell, exile up to one target permanent that's one or more colors.\n+2: You gain 3 life and draw a card.\n0: Add {C}{C}{C}.\n-11: Search your library for any number of colorless nonland cards, exile them, then shuffle. Until end of turn, you may cast those cards without paying their mana costs.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![plus_two, zero, minus_eleven]),
            triggered: triggered_abilities,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn walking_ballista() -> CardDefinition {
    let add_counter = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[ManaSymbol::Generic(4)]))],
        Effect::AddCounters {
            target: TargetSpec::Source,
            counter: CounterType::plus_one_plus_one(),
            count: ONE,
        },
    );
    let ping = ActivatedAbility::on_stack(
        vec![AbilityCost::RemoveCounters {
            counter: CounterType::plus_one_plus_one(),
            count: 1,
        }],
        Effect::DealDamage {
            amount: ONE,
            target: chosen(FIRST_TARGET, any_target()),
        },
    );
    CardDefinition {
        rules_text: "This creature enters with X +1/+1 counters on it.\n{4}: Put a +1/+1 counter on this creature.\nRemove a +1/+1 counter from this creature: It deals 1 damage to any target.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![add_counter, ping]),
            static_abilities: on_battlefield(vec![enters_with(
                CounterType::plus_one_plus_one(),
                Value::XValue,
            )]),
            ..Default::default()
        },
        ..CardDefinition {
            name: "Walking Ballista".into(),
            oracle_id: "4b515bb0-f275-4400-8032-3173b799ab40".into(),
            mana_cost: Some(cost(&[X, X])),
            card_types: vec![CardType::Artifact, CardType::Creature],
            subtypes: subtypes(&["Construct"]),
            power: Some(0),
            toughness: Some(0),
            ..Default::default()
        }
    }
}

fn disruptor_flute() -> CardDefinition {
    let choose_name = enters(
        ExtendedEffect::ChooseCardName {
            purpose: NameChoicePurpose::DisruptorFlute,
        }
        .into(),
        "As this artifact enters, choose a card name.",
    );
    let cost_more = RuleAbility::NamedSpellsCostMore { amount: 3 };
    let silence = RuleAbility::CantActivateNamedAbilities {
        except_mana_abilities: true,
    };
    CardDefinition {
        rules_text: "Flash\nAs this artifact enters, choose a card name.\nSpells with the chosen name cost {3} more to cast.\nActivated abilities of sources with the chosen name can't be activated unless they're mana abilities.".into(),
        keywords: [(Keyword::Flash, 1)].into_iter().collect(),
        abilities: Abilities {
            triggered: on_battlefield(vec![choose_name]),
            static_abilities: on_battlefield(vec![cost_more.into(), silence.into()]),
            ..Default::default()
        },
        ..artifact(
            "Disruptor Flute",
            "d6c46906-1339-4440-8cd0-2bb9890d4975",
            cost(&[M2]),
        )
    }
}

fn the_filigree_sylex() -> CardDefinition {
    let add_oil = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf],
        Effect::AddCounters {
            target: TargetSpec::Source,
            counter: oil(),
            count: ONE,
        },
    );
    let sweep = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf, AbilityCost::SacrificeSelf],
        ExtendedEffect::DestroyNonlandWithManaValueOfSourceCounters { counter: oil() }.into(),
    );
    let blast = ActivatedAbility::on_stack(
        vec![
            AbilityCost::TapSelf,
            AbilityCost::RemoveCountersAmong {
                counter: oil(),
                count: SYLEX_OIL_COST,
            },
            AbilityCost::SacrificeSelf,
        ],
        Effect::DealDamage {
            amount: Value::Constant(SYLEX_DAMAGE),
            target: chosen(FIRST_TARGET, any_target()),
        },
    );
    CardDefinition {
        rules_text: "{T}: Put an oil counter on The Filigree Sylex.\n{T}, Sacrifice The Filigree Sylex: Destroy each nonland permanent with mana value equal to the number of oil counters on The Filigree Sylex.\n{T}, Remove ten oil counters from among permanents you control and sacrifice The Filigree Sylex: It deals 10 damage to any target.".into(),
        supertypes: vec![Supertype::Legendary],
        abilities: Abilities {
            activated: on_battlefield(vec![add_oil, sweep, blast]),
            ..Default::default()
        },
        ..artifact(
            "The Filigree Sylex",
            "38347ab3-ae43-4d10-b665-8520ace0eb76",
            cost(&[M2]),
        )
    }
}

fn extinguisher_battleship() -> CardDefinition {
    let enters_trigger = enters(
        Effect::Sequence(vec![
            Effect::Destroy {
                target: chosen(FIRST_TARGET, vec![noncreature_permanent()]),
            },
            Effect::DealDamage {
                amount: Value::Constant(4),
                target: TargetSpec::Each(Selector::Creatures {
                    controller: ControllerFilter::Any,
                    filters: vec![],
                }),
            },
        ]),
        "When this Spacecraft enters, destroy target noncreature permanent. Then this Spacecraft deals 4 damage to each creature.",
    );
    let station = ActivatedAbility::on_stack(
        vec![AbilityCost::TapAnotherCreature],
        Effect::AddCounters {
            target: TargetSpec::Source,
            counter: charge(),
            count: Value::Extended(ExtendedValue::PowerOfTappedCostCreature),
        },
    )
    .only_as_sorcery();
    let at_five = |layer, modification| StaticContinuous {
        layer,
        affected: AffectedSelector::Source,
        modification,
        condition: Some(StaticCondition::SourceCounterAtLeast {
            counter: charge(),
            count: STATION_CHARGE,
        }),
    };
    let animate: StaticAbility = at_five(
        Layer::Type,
        Modification::AddTypes {
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            supertypes: vec![],
        },
    )
    .into();
    let flying: StaticAbility =
        at_five(Layer::Ability, Modification::AddKeyword(Keyword::Flying)).into();
    let trample: StaticAbility =
        at_five(Layer::Ability, Modification::AddKeyword(Keyword::Trample)).into();
    CardDefinition {
        rules_text: "When this Spacecraft enters, destroy target noncreature permanent. Then this Spacecraft deals 4 damage to each creature.\nStation (Tap another creature you control: Put charge counters equal to its power on this Spacecraft. Station only as a sorcery. It's an artifact creature at 5+.)\n5+ | Flying, trample".into(),
        power: Some(10),
        toughness: Some(10),
        abilities: Abilities {
            activated: on_battlefield(vec![station]),
            triggered: on_battlefield(vec![enters_trigger]),
            static_abilities: on_battlefield(vec![animate, flying, trample]),
        },
        ..CardDefinition {
            name: "Extinguisher Battleship".into(),
            oracle_id: "cce3dcc3-57bb-4b95-8b70-337c67bb3c4e".into(),
            mana_cost: Some(cost(&[M8])),
            card_types: vec![CardType::Artifact],
            subtypes: subtypes(&["Spacecraft"]),
            ..Default::default()
        }
    }
}

fn grafdiggers_cage() -> CardDefinition {
    let no_entry = RuleAbility::CantEnterFrom {
        card_types: vec![CardType::Creature],
        zones: vec![ZoneType::Graveyard, ZoneType::Library],
    };
    let no_cast = RuleAbility::CantCastFrom(vec![ZoneType::Graveyard, ZoneType::Library]);
    CardDefinition {
        rules_text: "Creature cards in graveyards and libraries can't enter the battlefield.\nPlayers can't cast spells from graveyards or libraries.".into(),
        abilities: statics(vec![no_entry.into(), no_cast.into()]),
        ..artifact(
            "Grafdigger's Cage",
            "753cb2b2-24ce-484f-a2d0-be6fd2c67ebd",
            cost(&[M1]),
        )
    }
}

fn sundering_titan() -> CardDefinition {
    let enters = enters(
        ExtendedEffect::DestroyOneBasicLandOfEachType.into(),
        "When this creature enters or leaves the battlefield, choose a land of each basic land type, then destroy those lands.",
    );
    let leaves = TriggeredAbility {
        trigger: TriggerEvent::LeavesZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        effect: ExtendedEffect::DestroyOneBasicLandOfEachType.into(),
        needs_targets: false,
        target_optional: false,
        description: "When this creature enters or leaves the battlefield, choose a land of each basic land type, then destroy those lands.".into(),
    };
    CardDefinition {
        rules_text: "When this creature enters or leaves the battlefield, choose a land of each basic land type, then destroy those lands.".into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![enters, leaves]),
            ..Default::default()
        },
        ..CardDefinition {
            name: "Sundering Titan".into(),
            oracle_id: "d17d071d-dbee-4d65-8435-137f35cd89ca".into(),
            mana_cost: Some(cost(&[M8])),
            card_types: vec![CardType::Artifact, CardType::Creature],
            subtypes: subtypes(&["Golem"]),
            power: Some(7),
            toughness: Some(10),
            ..Default::default()
        }
    }
}

fn liquimetal_coating() -> CardDefinition {
    let ability = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf],
        ExtendedEffect::Continuous {
            target: chosen(FIRST_TARGET, vec![TargetKind::Permanent]),
            layer: Layer::Type,
            modification: Modification::AddTypes {
                card_types: vec![CardType::Artifact],
                subtypes: vec![],
                supertypes: vec![],
            },
            duration: Duration::UntilEndOfTurn,
        }
        .into(),
    );
    CardDefinition {
        rules_text: "{T}: Target permanent becomes an artifact in addition to its other types until end of turn.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            ..Default::default()
        },
        ..artifact(
            "Liquimetal Coating",
            "f4bdc551-c2eb-4a34-a3e3-b4a017c925af",
            cost(&[M2]),
        )
    }
}

fn ensnaring_bridge() -> CardDefinition {
    let rule: StaticAbility = RuleAbility::CantAttackIfPowerGreaterThanControllersHand.into();
    CardDefinition {
        rules_text:
            "Creatures with power greater than the number of cards in your hand can't attack."
                .into(),
        abilities: statics(vec![rule]),
        ..artifact(
            "Ensnaring Bridge",
            "dade5835-ccaf-45e3-b9a3-46017e0384b3",
            cost(&[M3]),
        )
    }
}

fn the_stone_brain() -> CardDefinition {
    let effect: Effect = Effect::Sequence(vec![
        ExtendedEffect::DeclareTarget {
            index: FIRST_TARGET,
            kinds: vec![TargetKind::Extended(ExtendedTargetKind::Opponent)],
        }
        .into(),
        ExtendedEffect::ExileNamedCards {
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        }
        .into(),
    ]);
    let ability = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M2])),
            AbilityCost::TapSelf,
            AbilityCost::ExileSelf,
        ],
        effect,
    )
    .only_as_sorcery();
    CardDefinition {
        rules_text: "{2}, {T}, Exile The Stone Brain: Choose a card name. Search target opponent's graveyard, hand, and library for up to four cards with that name and exile them. That player shuffles, then draws a card for each card exiled from their hand this way. Activate only as a sorcery.".into(),
        supertypes: vec![Supertype::Legendary],
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            ..Default::default()
        },
        ..artifact(
            "The Stone Brain",
            "b28dcb41-5e47-4719-892f-da009a5d50b4",
            cost(&[M2]),
        )
    }
}

fn tormods_crypt() -> CardDefinition {
    let ability = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf, AbilityCost::SacrificeSelf],
        ExtendedEffect::ExileGraveyard {
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        }
        .into(),
    );
    CardDefinition {
        rules_text: "{T}, Sacrifice this artifact: Exile target player's graveyard.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            ..Default::default()
        },
        ..artifact(
            "Tormod's Crypt",
            "1573f7f9-672c-421a-b1ac-3d0d8aea59ca",
            cost(&[]),
        )
    }
}

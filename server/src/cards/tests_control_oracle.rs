use super::card_by_name;
use crate::game::card::CardDefinition;
use crate::game::mana::Color;

/// Scryfall prints {0} for a mana cost with no symbols.
const ZERO_COST: &str = "{0}";
const TYPE_SEPARATOR: &str = " — ";
const WORD_SEPARATOR: &str = " ";

/// The Scryfall oracle text of a card or a face, fetched on 2026-12-16.
struct OracleCard {
    name: &'static str,
    mana_cost: &'static str,
    colors: &'static [Color],
    type_line: &'static str,
    text: &'static str,
}

const CONTROL_ORACLE: [OracleCard; 33] = [
    OracleCard {
        name: "Arid Mesa",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life, Sacrifice this land: Search your library for a Mountain or Plains card, put it onto the battlefield, then shuffle.",
    },
    OracleCard {
        name: "Celestial Colonnade",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "This land enters tapped.\n{T}: Add {W} or {U}.\n{3}{W}{U}: Until end of turn, this land becomes a 4/4 white and blue Elemental creature with flying and vigilance. It's still a land.",
    },
    OracleCard {
        name: "Consign to Memory",
        mana_cost: "{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "Replicate {1} (When you cast this spell, copy it for each time you paid its replicate cost. You may choose new targets for the copies.)\nCounter target triggered ability or colorless spell.",
    },
    OracleCard {
        name: "Day's Undoing",
        mana_cost: "{2}{U}",
        colors: &[Color::Blue],
        type_line: "Sorcery",
        text: "Each player shuffles their hand and graveyard into their library, then draws seven cards. If it's your turn, end the turn. (Exile all spells and abilities from the stack, including this card. Discard down to your maximum hand size. Damage wears off, and \"this turn\" and \"until end of turn\" effects end.)",
    },
    OracleCard {
        name: "Erode",
        mana_cost: "{W}",
        colors: &[Color::White],
        type_line: "Instant",
        text: "Destroy target creature or planeswalker. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle.",
    },
    OracleCard {
        name: "Flooded Strand",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life, Sacrifice this land: Search your library for a Plains or Island card, put it onto the battlefield, then shuffle.",
    },
    OracleCard {
        name: "Geier Reach Sanitarium",
        mana_cost: "",
        colors: &[],
        type_line: "Legendary Land",
        text: "{T}: Add {C}.\n{2}, {T}: Each player draws a card, then discards a card.",
    },
    OracleCard {
        name: "Godless Shrine",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Plains Swamp",
        text: "({T}: Add {W} or {B}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
    },
    OracleCard {
        name: "Hallowed Fountain",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Plains Island",
        text: "({T}: Add {W} or {U}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
    },
    OracleCard {
        name: "Island",
        mana_cost: "",
        colors: &[],
        type_line: "Basic Land — Island",
        text: "({T}: Add {U}.)",
    },
    OracleCard {
        name: "Isochron Scepter",
        mana_cost: "{2}",
        colors: &[],
        type_line: "Artifact",
        text: "Imprint — When this artifact enters, you may exile an instant card with mana value 2 or less from your hand.\n{2}, {T}: You may copy the exiled card. If you do, you may cast the copy without paying its mana cost.",
    },
    OracleCard {
        name: "Meticulous Archive",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Plains Island",
        text: "({T}: Add {W} or {U}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
    },
    OracleCard {
        name: "Monumental Henge",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "This land enters tapped unless you control a Plains.\n{T}: Add {W}.\n{2}{W}{W}, {T}: Look at the top five cards of your library. You may reveal a historic card from among them and put it into your hand. Put the rest on the bottom of your library in a random order. (Artifacts, legendaries, and Sagas are historic.)",
    },
    OracleCard {
        name: "Mystical Dispute",
        mana_cost: "{2}{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "This spell costs {2} less to cast if it targets a blue spell.\nCounter target spell unless its controller pays {3}.",
    },
    OracleCard {
        name: "Narset, Parter of Veils",
        mana_cost: "{1}{U}{U}",
        colors: &[Color::Blue],
        type_line: "Legendary Planeswalker — Narset",
        text: "Each opponent can't draw more than one card each turn.\n−2: Look at the top four cards of your library. You may reveal a noncreature, nonland card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
    },
    OracleCard {
        name: "Orim's Chant",
        mana_cost: "{W}",
        colors: &[Color::White],
        type_line: "Instant",
        text: "Kicker {W} (You may pay an additional {W} as you cast this spell.)\nTarget player can't cast spells this turn. If this spell was kicked, creatures can't attack this turn.",
    },
    OracleCard {
        name: "Otawara, Soaring City",
        mana_cost: "",
        colors: &[],
        type_line: "Legendary Land",
        text: "{T}: Add {U}.\nChannel — {3}{U}, Discard this card: Return target artifact, creature, enchantment, or planeswalker to its owner's hand. This ability costs {1} less to activate for each legendary creature you control.",
    },
    OracleCard {
        name: "Plains",
        mana_cost: "",
        colors: &[],
        type_line: "Basic Land — Plains",
        text: "({T}: Add {W}.)",
    },
    OracleCard {
        name: "Polluted Delta",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life, Sacrifice this land: Search your library for an Island or Swamp card, put it onto the battlefield, then shuffle.",
    },
    OracleCard {
        name: "Preordain",
        mana_cost: "{U}",
        colors: &[Color::Blue],
        type_line: "Sorcery",
        text: "Scry 2, then draw a card. (To scry 2, look at the top two cards of your library, then put any number of them on the bottom and the rest on top in any order.)",
    },
    OracleCard {
        name: "Prismatic Ending",
        mana_cost: "{X}{W}",
        colors: &[Color::White],
        type_line: "Sorcery",
        text: "Converge — Exile target nonland permanent if its mana value is less than or equal to the number of colors of mana spent to cast this spell.",
    },
    OracleCard {
        name: "Razorgrass Ambush",
        mana_cost: "{1}{W}",
        colors: &[Color::White],
        type_line: "Instant",
        text: "Razorgrass Ambush deals 3 damage to target attacking or blocking creature.",
    },
    OracleCard {
        name: "Razorgrass Field",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "As this land enters, you may pay 3 life. If you don't, it enters tapped.\n{T}: Add {W}.",
    },
    OracleCard {
        name: "Sanctifier en-Vec",
        mana_cost: "{W}{W}",
        colors: &[Color::White],
        type_line: "Creature — Human Cleric",
        text: "Protection from black and from red\nWhen this creature enters, exile all cards that are black or red from all graveyards.\nIf a black or red permanent, spell, or card not on the battlefield would be put into a graveyard, exile it instead.",
    },
    OracleCard {
        name: "Sanctum Prelate",
        mana_cost: "{1}{W}{W}",
        colors: &[Color::White],
        type_line: "Creature — Human Cleric",
        text: "As this creature enters, choose a number.\nNoncreature spells with mana value equal to the chosen number can't be cast.",
    },
    OracleCard {
        name: "Silence",
        mana_cost: "{W}",
        colors: &[Color::White],
        type_line: "Instant",
        text: "Your opponents can't cast spells this turn.",
    },
    OracleCard {
        name: "Sink into Stupor",
        mana_cost: "{1}{U}{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "Return target spell or nonland permanent an opponent controls to its owner's hand.",
    },
    OracleCard {
        name: "Soporific Springs",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "As this land enters, you may pay 3 life. If you don't, it enters tapped.\n{T}: Add {U}.",
    },
    OracleCard {
        name: "Solitude",
        mana_cost: "{3}{W}{W}",
        colors: &[Color::White],
        type_line: "Creature — Elemental Incarnation",
        text: "Flash\nLifelink\nWhen this creature enters, exile up to one other target creature. That creature's controller gains life equal to its power.\nEvoke—Exile a white card from your hand.",
    },
    OracleCard {
        name: "Supreme Verdict",
        mana_cost: "{1}{W}{W}{U}",
        colors: &[Color::Blue, Color::White],
        type_line: "Sorcery",
        text: "This spell can't be countered.\nDestroy all creatures.",
    },
    OracleCard {
        name: "Teferi, Time Raveler",
        mana_cost: "{1}{W}{U}",
        colors: &[Color::Blue, Color::White],
        type_line: "Legendary Planeswalker — Teferi",
        text: "Each opponent can cast spells only any time they could cast a sorcery.\n+1: Until your next turn, you may cast sorcery spells as though they had flash.\n−3: Return up to one target artifact, creature, or enchantment to its owner's hand. Draw a card.",
    },
    OracleCard {
        name: "Thundering Falls",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Island Mountain",
        text: "({T}: Add {U} or {R}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
    },
    OracleCard {
        name: "Wrath of the Skies",
        mana_cost: "{X}{W}{W}",
        colors: &[Color::White],
        type_line: "Sorcery",
        text: "You get X {E} (energy counters), then you may pay any amount of {E}. Destroy each artifact, creature, and enchantment with mana value less than or equal to the amount of {E} paid this way.",
    },
];

fn printed_cost(card: &CardDefinition) -> String {
    match &card.mana_cost {
        None => String::new(),
        Some(cost) if cost.symbols.is_empty() => ZERO_COST.into(),
        Some(cost) => cost.to_string(),
    }
}

/// CR 205.1a: supertypes, card types, then a dash and the subtypes.
fn type_line(card: &CardDefinition) -> String {
    let types: Vec<String> = card
        .supertypes
        .iter()
        .map(|supertype| format!("{supertype:?}"))
        .chain(
            card.card_types
                .iter()
                .map(|card_type| format!("{card_type:?}")),
        )
        .collect();
    let types = types.join(WORD_SEPARATOR);
    if card.subtypes.is_empty() {
        types
    } else {
        format!(
            "{types}{TYPE_SEPARATOR}{}",
            card.subtypes.join(WORD_SEPARATOR)
        )
    }
}

fn face(name: &str) -> CardDefinition {
    card_by_name(name)
        .or_else(|| {
            super::all_card_names()
                .into_iter()
                .filter_map(card_by_name)
                .filter_map(|card| card.back_face.as_deref())
                .find(|back| back.name == name)
        })
        .unwrap_or_else(|| panic!("no card or face named {name}"))
        .clone()
}

#[test]
fn every_control_card_has_its_oracle_text() {
    let mut mismatches = vec![];
    for oracle in &CONTROL_ORACLE {
        let actual = face(oracle.name).rules_text;
        if actual != oracle.text {
            mismatches.push(format!(
                "{}: actual {:?}, expected {:?}",
                oracle.name, actual, oracle.text
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn every_control_card_has_its_oracle_cost_colors_and_types() {
    let mut mismatches = vec![];
    for oracle in &CONTROL_ORACLE {
        let card = face(oracle.name);
        for (field, actual, expected) in [
            ("cost", printed_cost(&card), oracle.mana_cost.to_string()),
            (
                "colors",
                format!("{:?}", card.colors),
                format!("{:?}", oracle.colors),
            ),
            ("types", type_line(&card), oracle.type_line.to_string()),
        ] {
            if actual != expected {
                mismatches.push(format!(
                    "{} {field}: actual {actual:?}, expected {expected:?}",
                    oracle.name
                ));
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

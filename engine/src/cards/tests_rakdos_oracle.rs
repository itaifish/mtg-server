use super::card_by_name;
use crate::game::card::CardDefinition;
use crate::game::mana::Color;

/// Scryfall prints {0} for a mana cost with no symbols.
const ZERO_COST: &str = "{0}";
const TYPE_SEPARATOR: &str = " — ";
const WORD_SEPARATOR: &str = " ";

/// The Scryfall oracle text of a card or a face, fetched on 2026-12-15.
struct OracleCard {
    name: &'static str,
    mana_cost: &'static str,
    colors: &'static [Color],
    type_line: &'static str,
    text: &'static str,
}

const RAKDOS_ORACLE: [OracleCard; 29] = [
    OracleCard {
        name: "Blood Crypt",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Swamp Mountain",
        text: "({T}: Add {B} or {R}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
    },
    OracleCard {
        name: "Bloodstained Mire",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life, Sacrifice this land: Search your library for a Swamp or Mountain card, put it onto the battlefield, then shuffle.",
    },
    OracleCard {
        name: "Consign to Memory",
        mana_cost: "{U}",
        colors: &[Color::Blue],
        type_line: "Instant",
        text: "Replicate {1} (When you cast this spell, copy it for each time you paid its replicate cost. You may choose new targets for the copies.)\nCounter target triggered ability or colorless spell.",
    },
    OracleCard {
        name: "Dark Matter Manipulator",
        mana_cost: "{B}",
        colors: &[Color::Black],
        type_line: "Creature — Human Warlock",
        text: "When this creature enters, mill three cards.\nThis creature gets +2/+0 for every seven cards in your graveyard.",
    },
    OracleCard {
        name: "Detective's Phoenix",
        mana_cost: "{2}{R}",
        colors: &[Color::Red],
        type_line: "Enchantment Creature — Phoenix",
        text: "Bestow—{R}, Collect evidence 6. (To pay this bestow cost, pay {R} and exile cards with total mana value 6 or greater from your graveyard.)\nFlying, haste\nEnchanted creature gets +2/+2 and has flying and haste.\nYou may cast this card from your graveyard using its bestow ability.",
    },
    OracleCard {
        name: "End of the Hunt",
        mana_cost: "{1}{B}",
        colors: &[Color::Black],
        type_line: "Sorcery",
        text: "Target opponent exiles a creature or planeswalker they control with the greatest mana value among creatures and planeswalkers they control.",
    },
    OracleCard {
        name: "Fatal Push",
        mana_cost: "{B}",
        colors: &[Color::Black],
        type_line: "Instant",
        text: "Destroy target creature if it has mana value 2 or less.\nRevolt — Destroy that creature if it has mana value 4 or less instead if a permanent left the battlefield under your control this turn.",
    },
    OracleCard {
        name: "Fear of Missing Out",
        mana_cost: "{1}{R}",
        colors: &[Color::Red],
        type_line: "Enchantment Creature — Nightmare",
        text: "When this creature enters, discard a card, then draw a card.\nDelirium — Whenever this creature attacks for the first time each turn, if there are four or more card types among cards in your graveyard, untap target creature. After this phase, there is an additional combat phase.",
    },
    OracleCard {
        name: "Glistening Deluge",
        mana_cost: "{1}{B}{B}",
        colors: &[Color::Black],
        type_line: "Sorcery",
        text: "All creatures get -1/-1 until end of turn. Creatures that are green and/or white get an additional -2/-2 until end of turn.",
    },
    OracleCard {
        name: "Kaito, Bane of Nightmares",
        mana_cost: "{2}{U}{B}",
        colors: &[Color::Black, Color::Blue],
        type_line: "Legendary Planeswalker — Kaito",
        text: "Ninjutsu {1}{U}{B} ({1}{U}{B}, Return an unblocked attacker you control to hand: Put this card onto the battlefield from your hand tapped and attacking.)\nDuring your turn, as long as Kaito has one or more loyalty counters on him, he's a 3/4 Ninja creature and has hexproof.\n+1: You get an emblem with \"Ninjas you control get +1/+1.\"\n0: Surveil 2. Then draw a card for each opponent who lost life this turn.\n−2: Tap target creature. Put two stun counters on it.",
    },
    OracleCard {
        name: "Leyline of the Void",
        mana_cost: "{2}{B}{B}",
        colors: &[Color::Black],
        type_line: "Enchantment",
        text: "If this card is in your opening hand, you may begin the game with it on the battlefield.\nIf a card would be put into an opponent's graveyard from anywhere, exile it instead.",
    },
    OracleCard {
        name: "Lightning Bolt",
        mana_cost: "{R}",
        colors: &[Color::Red],
        type_line: "Instant",
        text: "Lightning Bolt deals 3 damage to any target.",
    },
    OracleCard {
        name: "Liliana of the Veil",
        mana_cost: "{1}{B}{B}",
        colors: &[Color::Black],
        type_line: "Legendary Planeswalker — Liliana",
        text: "+1: Each player discards a card.\n−2: Target player sacrifices a creature.\n−6: Separate all permanents target player controls into two piles. That player sacrifices all permanents in the pile of their choice.",
    },
    OracleCard {
        name: "Marsh Flats",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life, Sacrifice this land: Search your library for a Plains or Swamp card, put it onto the battlefield, then shuffle.",
    },
    OracleCard {
        name: "Meltdown",
        mana_cost: "{X}{R}",
        colors: &[Color::Red],
        type_line: "Sorcery",
        text: "Destroy each artifact with mana value X or less.",
    },
    OracleCard {
        name: "Mishra's Bauble",
        mana_cost: "{0}",
        colors: &[],
        type_line: "Artifact",
        text: "{T}, Sacrifice this artifact: Look at the top card of target player's library. Draw a card at the beginning of the next turn's upkeep.",
    },
    OracleCard {
        name: "Moonshadow",
        mana_cost: "{B}",
        colors: &[Color::Black],
        type_line: "Creature — Elemental",
        text: "Menace\nThis creature enters with six -1/-1 counters on it.\nWhenever one or more permanent cards are put into your graveyard from anywhere while this creature has a -1/-1 counter on it, remove a -1/-1 counter from this creature.",
    },
    OracleCard {
        name: "Nethergoyf",
        mana_cost: "{B}",
        colors: &[Color::Black],
        type_line: "Creature — Lhurgoyf",
        text: "Nethergoyf's power is equal to the number of card types among cards in your graveyard and its toughness is equal to that number plus 1.\nEscape—{2}{B}, Exile any number of other cards from your graveyard with four or more card types among them. (You may cast this card from your graveyard for its escape cost.)",
    },
    OracleCard {
        name: "Nihil Spellbomb",
        mana_cost: "{1}",
        colors: &[],
        type_line: "Artifact",
        text: "{T}, Sacrifice this artifact: Exile target player's graveyard.\nWhen this artifact is put into a graveyard from the battlefield, you may pay {B}. If you do, draw a card.",
    },
    OracleCard {
        name: "Ob Nixilis, the Adversary",
        mana_cost: "{1}{B}{R}",
        colors: &[Color::Black, Color::Red],
        type_line: "Legendary Planeswalker — Nixilis",
        text: "Casualty X. The copy isn't legendary and has starting loyalty X. (As you cast this spell, you may sacrifice a creature with power X. When you do, copy this spell. The copy becomes a token.)\n+1: Each opponent loses 2 life unless they discard a card. If you control a Demon or Devil, you gain 2 life.\n−2: Create a 1/1 red Devil creature token with \"When this token dies, it deals 1 damage to any target.\"\n−7: Target player draws seven cards and loses 7 life.",
    },
    OracleCard {
        name: "Polluted Delta",
        mana_cost: "",
        colors: &[],
        type_line: "Land",
        text: "{T}, Pay 1 life, Sacrifice this land: Search your library for an Island or Swamp card, put it onto the battlefield, then shuffle.",
    },
    OracleCard {
        name: "Raucous Theater",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Swamp Mountain",
        text: "({T}: Add {B} or {R}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
    },
    OracleCard {
        name: "Street Wraith",
        mana_cost: "{3}{B}{B}",
        colors: &[Color::Black],
        type_line: "Creature — Wraith",
        text: "Swampwalk (This creature can't be blocked as long as defending player controls a Swamp.)\nCycling—Pay 2 life. (Pay 2 life, Discard this card: Draw a card.)",
    },
    OracleCard {
        name: "Swamp",
        mana_cost: "",
        colors: &[],
        type_line: "Basic Land — Swamp",
        text: "({T}: Add {B}.)",
    },
    OracleCard {
        name: "Thoughtseize",
        mana_cost: "{B}",
        colors: &[Color::Black],
        type_line: "Sorcery",
        text: "Target player reveals their hand. You choose a nonland card from it. That player discards that card. You lose 2 life.",
    },
    OracleCard {
        name: "Troll of Khazad-dûm",
        mana_cost: "{5}{B}",
        colors: &[Color::Black],
        type_line: "Creature — Troll",
        text: "This creature can't be blocked except by three or more creatures.\nSwampcycling {1} ({1}, Discard this card: Search your library for a Swamp card, reveal it, put it into your hand, then shuffle.)",
    },
    OracleCard {
        name: "Undercity Sewers",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Island Swamp",
        text: "({T}: Add {U} or {B}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
    },
    OracleCard {
        name: "Vexing Bauble",
        mana_cost: "{1}",
        colors: &[],
        type_line: "Artifact",
        text: "Whenever a player casts a spell, if no mana was spent to cast it, counter that spell.\n{1}, {T}, Sacrifice this artifact: Draw a card.",
    },
    OracleCard {
        name: "Watery Grave",
        mana_cost: "",
        colors: &[],
        type_line: "Land — Island Swamp",
        text: "({T}: Add {U} or {B}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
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
fn every_rakdos_card_has_its_oracle_text() {
    let mut mismatches = vec![];
    for oracle in &RAKDOS_ORACLE {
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
fn every_rakdos_card_has_its_oracle_cost_colors_and_types() {
    let mut mismatches = vec![];
    for oracle in &RAKDOS_ORACLE {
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

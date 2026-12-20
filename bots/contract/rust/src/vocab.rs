//! The categorical vocabularies of `schema.json`. Each enum's codes are its
//! positions in the vocabulary list there, and `tests/vocab_test.rs` checks
//! the names match.

use crate::error::ContractError;

/// A closed set of values with stable integer codes.
pub trait Vocabulary: Sized + Copy + 'static {
    /// The vocabulary's key in `schema.json`. Codes from `NAMES.len()` up to
    /// the vocabulary's `capacity` there are spare, so a later value can be
    /// appended without changing an embedding size.
    const KEY: &'static str;
    /// Every value in code order.
    const ALL: &'static [Self];
    /// The `schema.json` names in code order, including a leading `none` when
    /// code 0 is reserved.
    const NAMES: &'static [&'static str];

    fn code(self) -> u8;

    fn name(self) -> &'static str {
        Self::NAMES[usize::from(self.code())]
    }

    fn from_name(name: &str) -> Result<Self, ContractError> {
        Self::ALL
            .iter()
            .copied()
            .find(|value| value.name() == name)
            .ok_or_else(|| ContractError::UnknownName {
                vocabulary: Self::KEY,
                name: name.to_owned(),
            })
    }

    fn from_code(code: u8) -> Result<Self, ContractError> {
        Self::ALL
            .iter()
            .copied()
            .find(|value| value.code() == code)
            .ok_or(ContractError::UnknownCode {
                vocabulary: Self::KEY,
                code: i64::from(code),
            })
    }
}

/// The code of an optional value: 0 for `None`, for vocabularies that reserve 0.
pub fn optional_code<V: Vocabulary>(value: Option<V>) -> u8 {
    value.map_or(0, Vocabulary::code)
}

macro_rules! vocabulary {
    ($(#[$meta:meta])* $name:ident, $key:literal, first = $first:literal, [$($none:literal,)?] { $($variant:ident = $label:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum $name {
            $($variant),+
        }

        impl Vocabulary for $name {
            const KEY: &'static str = $key;
            const ALL: &'static [Self] = &[$(Self::$variant),+];
            const NAMES: &'static [&'static str] = &[$($none,)? $($label),+];

            fn code(self) -> u8 {
                self as u8 + $first
            }
        }
    };
}

vocabulary!(
    /// The seat in a two-player game, by turn order. Code 0 is on the play.
    Seat, "seat", first = 0, [] { Play = "play", Draw = "draw" }
);

impl Seat {
    pub fn opponent(self) -> Self {
        match self {
            Self::Play => Self::Draw,
            Self::Draw => Self::Play,
        }
    }

    pub fn index(self) -> usize {
        usize::from(self.code())
    }
}

vocabulary!(
    /// The observing seat in the global token's `seat` slot, where 0 is "none".
    SeatSlot, "seat_slot", first = 1, ["none",] { Play = "play", Draw = "draw" }
);

impl From<Seat> for SeatSlot {
    fn from(seat: Seat) -> Self {
        match seat {
            Seat::Play => Self::Play,
            Seat::Draw => Self::Draw,
        }
    }
}

vocabulary!(
    /// A seat relative to the observing seat.
    RelativeSeat, "relative_seat", first = 1, ["none",] { Myself = "self", Opponent = "opponent" }
);

impl RelativeSeat {
    pub fn of(seat: Seat, observer: Seat) -> Self {
        if seat == observer {
            Self::Myself
        } else {
            Self::Opponent
        }
    }
}

vocabulary!(
    TokenType, "token_type", first = 1, ["pad",] {
        Global = "global", Player = "player", Object = "object", Group = "group", Prefix = "prefix",
        Deck = "deck"
    }
);

vocabulary!(
    /// CR 100.4: the part of a decklist a card starts the game in.
    Section, "section", first = 1, ["none",] { Main = "main", Sideboard = "sideboard" }
);

vocabulary!(
    /// CR 400.1 zones.
    Zone, "zone", first = 1, ["none",] {
        Battlefield = "battlefield", Stack = "stack", Hand = "hand", Library = "library",
        Graveyard = "graveyard", Exile = "exile", Command = "command"
    }
);

vocabulary!(
    /// CR 500.1 phases, flattened to their steps.
    Phase, "phase", first = 1, ["none",] {
        Untap = "untap", Upkeep = "upkeep", Draw = "draw", PrecombatMain = "precombat_main",
        BeginningOfCombat = "beginning_of_combat", DeclareAttackers = "declare_attackers",
        DeclareBlockers = "declare_blockers", FirstStrikeDamage = "first_strike_damage",
        CombatDamage = "combat_damage", EndOfCombat = "end_of_combat",
        PostcombatMain = "postcombat_main", End = "end", Cleanup = "cleanup", Pregame = "pregame"
    }
);

vocabulary!(
    /// The sub-point a decision belongs to. The cast sub-points follow
    /// CR 601.2b to 601.2h.
    DecisionKind, "decision_kind", first = 1, ["none",] {
        PriorityAction = "priority_action", CastWay = "cast_way", Mode = "mode",
        OptionalCost = "optional_cost", Number = "number", Target = "target",
        Division = "division", CostObject = "cost_object", ManaSource = "mana_source",
        Attacker = "attacker", AttackTarget = "attack_target", Blocker = "blocker",
        YesNo = "yes_no", ChooseObjects = "choose_objects", ChooseNumber = "choose_number",
        ChooseMode = "choose_mode", OrderObjects = "order_objects", Mulligan = "mulligan",
        ChooseColor = "choose_color", ChooseCardName = "choose_card_name",
        ChooseCreatureType = "choose_creature_type"
    }
);

vocabulary!(
    CandKind, "cand_kind", first = 1, ["none",] {
        PassPriority = "pass_priority", PlayLand = "play_land", CastSpell = "cast_spell",
        ActivateAbility = "activate_ability", WayNormal = "way_normal",
        WayFlashback = "way_flashback", WayEvoke = "way_evoke", WayEscape = "way_escape",
        WayDash = "way_dash", WayWarp = "way_warp", WayAlternativeCost = "way_alternative_cost",
        WayOther = "way_other", Mode = "mode", PayOptionalCost = "pay_optional_cost",
        SkipOptionalCost = "skip_optional_cost", Number = "number",
        TargetObject = "target_object", TargetPlayer = "target_player",
        DivisionAmount = "division_amount", CostObject = "cost_object",
        ManaSource = "mana_source", Done = "done", Attack = "attack",
        AttackTargetPlayer = "attack_target_player", AttackTargetObject = "attack_target_object",
        Block = "block", NoBlock = "no_block", Yes = "yes", No = "no",
        ChooseObject = "choose_object", ChoosePlayer = "choose_player", OrderNext = "order_next",
        Keep = "keep", Mulligan = "mulligan", Color = "color", NameCard = "name_card",
        CreatureType = "creature_type", NameCardLetter = "name_card_letter"
    }
);

vocabulary!(
    /// CR 105.1 colors, for a chosen color.
    Color, "color", first = 1, ["none",] {
        White = "white", Blue = "blue", Black = "black", Red = "red", Green = "green"
    }
);

vocabulary!(
    CombatRole, "combat", first = 1, ["none",] { Attacking = "attacking", Blocking = "blocking" }
);

vocabulary!(
    StackKind, "stack_kind", first = 1, ["none",] {
        Spell = "spell", ActivatedAbility = "activated_ability", TriggeredAbility = "triggered_ability"
    }
);

vocabulary!(
    /// How the actor chose the actions of a shard's episodes.
    Mode, "mode", first = 0, [] { BehaviorCloning = "bc", SelfPlay = "selfplay", Probe = "probe" }
);

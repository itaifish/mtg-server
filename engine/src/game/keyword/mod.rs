use serde::{Deserialize, Serialize};

/// CR 702: keyword abilities. A keyword that a permanent can have several
/// different instances of (protection, landwalk) carries a parameter.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Keyword {
    Ascend,
    Dash,
    Deathtouch,
    Defender,
    DoubleStrike,
    Exert,
    FirstStrike,
    /// CR 702.102
    Fuse,
    Flash,
    Flying,
    Haste,
    Hexproof,
    Imprint,
    Indestructible,
    Lifelink,
    Menace,
    Mobilize,
    Prowess,
    Reach,
    /// CR 702.88
    Rebound,
    /// CR 702.85
    Cascade,
    Scry,
    /// CR 702.40
    Storm,
    Surveil,
    Trample,
    Transform,
    Vigilance,

    /// CR 702.16: protection from a quality, such as "protection from red".
    Protection(String),
    /// CR 702.14: landwalk, such as "forestwalk".
    Landwalk(String),
    /// CR 702.21
    Ward(u32),

    /// CR 509.1b: "can't be blocked". It is not a keyword of CR 702, and the
    /// engine keeps it with the keywords so an effect can grant it.
    Unblockable,
    /// CR 509.1b: "can block only creatures with flying".
    CanBlockOnlyFlyers,
    /// CR 509.1b: "can't be blocked except by N or more creatures".
    BlockedOnlyByAtLeast(u32),
    /// CR 508.1d: "attacks each combat if able". It is not a keyword of
    /// CR 702, and the engine keeps it with the keywords so a static
    /// ability can grant it.
    AttacksEachCombat,
    /// CR 702.93
    Undying,
    /// CR 509.1b: "can't block".
    CantBlock,
    /// CR 508.1c: "can't attack".
    CantAttack,
}

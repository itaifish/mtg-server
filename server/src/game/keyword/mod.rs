use serde::{Deserialize, Serialize};

/// CR 702: keyword abilities. A keyword that a permanent can have several
/// different instances of (protection, landwalk) carries a parameter.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Keyword {
    Deathtouch,
    Defender,
    DoubleStrike,
    FirstStrike,
    Flash,
    Flying,
    Haste,
    Hexproof,
    Indestructible,
    Lifelink,
    Menace,
    Reach,
    Trample,
    Vigilance,

    /// CR 702.16: protection from a quality, such as "protection from red".
    Protection(String),
    /// CR 702.14: landwalk, such as "forestwalk".
    Landwalk(String),
    /// CR 702.21
    Ward(u32),
}

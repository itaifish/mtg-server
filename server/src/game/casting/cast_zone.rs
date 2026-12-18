use serde::{Deserialize, Serialize};

use crate::game::zone::ZoneType;

/// The zones an alternative cost can be paid in as the card is cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StoredCastZone", into = "StoredCastZone")]
pub enum CastZone {
    /// The cost names the zone, such as warp's "cast this card from your
    /// hand" (CR 702.185a) or flashback's graveyard (CR 702.34a).
    Only(ZoneType),
    /// CR 113.6d: the cost functions on the stack, so it can be paid in
    /// every zone the card can be cast from, such as spectacle from exile
    /// with Ragavan, Nimble Pilferer.
    Any,
}

fn is_false(value: &bool) -> bool {
    !value
}

/// The stored form. A cost that can be paid in every zone also names the
/// hand, so a build that reads only `from_zone` still loads the card and
/// casts it from the hand for that cost.
#[derive(Serialize, Deserialize)]
struct StoredCastZone {
    from_zone: ZoneType,
    #[serde(default, skip_serializing_if = "is_false")]
    any_cast_zone: bool,
}

impl From<StoredCastZone> for CastZone {
    fn from(stored: StoredCastZone) -> Self {
        if stored.any_cast_zone {
            Self::Any
        } else {
            Self::Only(stored.from_zone)
        }
    }
}

impl From<CastZone> for StoredCastZone {
    fn from(zone: CastZone) -> Self {
        match zone {
            CastZone::Only(from_zone) => Self {
                from_zone,
                any_cast_zone: false,
            },
            CastZone::Any => Self {
                from_zone: ZoneType::Hand,
                any_cast_zone: true,
            },
        }
    }
}

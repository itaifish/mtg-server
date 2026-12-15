/// The CloudWatch namespace of every metric the server emits. The CDK
/// alarms and dashboard in `infra/lib/infra-stack.ts` read the same names.
pub const NAMESPACE: &str = "MtgServer";

pub const STAGE_DIMENSION: &str = "Stage";
pub const OPERATION_DIMENSION: &str = "Operation";
pub const STATUS_DIMENSION: &str = "Status";

/// CloudWatch aggregates each metric once per dimension set, so an alarm can
/// read the stage-wide value and a dashboard can split it by operation.
pub const REQUEST_DIMENSION_SETS: &[&[&str]] = &[
    &[STAGE_DIMENSION],
    &[STAGE_DIMENSION, OPERATION_DIMENSION],
    &[STAGE_DIMENSION, OPERATION_DIMENSION, STATUS_DIMENSION],
];
pub const STAGE_DIMENSION_SETS: &[&[&str]] = &[&[STAGE_DIMENSION]];

const COUNT: &str = "Count";
const MILLISECONDS: &str = "Milliseconds";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metric {
    pub name: &'static str,
    pub unit: &'static str,
}

pub const REQUESTS: Metric = Metric {
    name: "Requests",
    unit: COUNT,
};
/// 1 for a response with a 5xx status, otherwise 0, so its average is the
/// fault rate.
pub const FAULTS: Metric = Metric {
    name: "Faults",
    unit: COUNT,
};
pub const LATENCY: Metric = Metric {
    name: "Latency",
    unit: MILLISECONDS,
};
pub const VERSION_CONFLICT_RETRIES: Metric = Metric {
    name: "VersionConflictRetries",
    unit: COUNT,
};
pub const UNIMPLEMENTED_HITS: Metric = Metric {
    name: "UnimplementedHits",
    unit: COUNT,
};
pub const DATABASE_ERRORS: Metric = Metric {
    name: "DatabaseErrors",
    unit: COUNT,
};
/// Games with a successful request in the last `ACTIVE_GAME_WINDOW`.
pub const ACTIVE_GAMES: Metric = Metric {
    name: "ActiveGames",
    unit: COUNT,
};

#[cfg(test)]
pub const ALL_METRICS: [Metric; 7] = [
    REQUESTS,
    FAULTS,
    LATENCY,
    VERSION_CONFLICT_RETRIES,
    UNIMPLEMENTED_HITS,
    DATABASE_ERRORS,
    ACTIVE_GAMES,
];

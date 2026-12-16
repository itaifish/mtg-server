use std::fmt;

/// A rule the game state breaks after an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Invariant {
    /// CR 400.1: every object is in exactly one zone.
    ZoneMembership,
    /// CR 704.5a: a player at 0 or less life loses before anyone gets
    /// priority.
    UnprocessedLife,
    /// CR 405.1: every spell on the stack is a card in the stack zone.
    StackInconsistent,
    /// CR 500.4: mana empties from each pool between steps and phases.
    ManaPoolNotEmptied,
    /// CR 502.4: no player receives priority during the untap step.
    PriorityInUntapStep,
    /// Cards never appear or vanish; only tokens do.
    CardCountChanged,
    DuplicateId,
    /// The store writes the state as JSON and reads it back on every request.
    SerializationRoundTrip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FailureKind {
    Panic,
    /// The engine listed an action as legal and then refused it.
    ListedActionRejected,
    /// No answer within the bounds of a pending decision was accepted.
    DecisionRejected,
    /// Nobody could act for `STALL_LIMIT` steps.
    SoftLock,
    /// No player came closer to losing in the `STALLED_TURNS` turns before
    /// the turn cap or in the `PLAY_ON_TURNS` turns after it.
    TurnCap,
    StepCap,
    Invariant(Invariant),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    pub(crate) kind: FailureKind,
    pub(crate) message: String,
}

impl Failure {
    pub(crate) fn new(kind: FailureKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.kind, self.message)
    }
}

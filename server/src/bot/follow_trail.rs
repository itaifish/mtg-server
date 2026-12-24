/// What a seat followed, so a test can compare two seats.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FollowTrail {
    /// The action count of each state the seat followed, in order.
    pub followed: Vec<u64>,
    /// How many logged actions each read of the log gave the seat.
    pub reads: Vec<usize>,
}

use mtg_engine::soak::Deck;

use super::seat::{BotSeat, Caught, LogRead};
use super::tests_support::{RowHashPolicy, Table, BOT, BOT_SEED};

/// A seat that read the log a few actions at a time over a whole game
/// followed the same states, in the same order, as a seat that read the
/// whole log at the end.
#[test]
fn a_live_seat_follows_every_state_a_seat_rebuilt_from_the_log_follows() {
    let mut table = Table::new(Deck::BorosEnergy, Deck::RubyStorm);
    assert!(table.play(Some(&RowHashPolicy)));
    table.follow_bot();
    let mut rebuilt = BotSeat::new(BOT, BOT_SEED);

    let caught = rebuilt.follow(
        LogRead::FromStart(table.log.clone().map(Box::new)),
        &table.state,
    );

    assert_eq!(caught, Caught::Up);
    let live = table.bot.trail().expect("the live seat follows the game");
    let whole = rebuilt.trail().expect("the rebuilt seat follows the game");
    assert_eq!(live.followed, whole.followed);
    assert_eq!(whole.followed.len(), table.logged_count());
    assert_eq!(whole.reads, [table.logged_count()]);
    assert!(live.reads.len() > 1, "the live seat read the log once");
    assert_eq!(live.reads.iter().sum::<usize>(), table.logged_count());
}

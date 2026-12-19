use mtg_bot::players::{BotKind, Player, PlayerError};

use crate::support::checkpoint;

#[test]
fn labels_round_trip() {
    let players = [
        Player::Bot(BotKind::Purposeful),
        Player::Bot(BotKind::Random),
        Player::Checkpoint(checkpoint(12)),
    ];
    for player in players {
        assert_eq!(
            player.to_string().parse::<Player>().expect("parses"),
            player
        );
    }
    assert_eq!(
        Player::Bot(BotKind::Purposeful).to_string(),
        "bot:purposeful@1"
    );
    assert_eq!(
        Player::Checkpoint(checkpoint(12)).to_string(),
        "checkpoint:test-run-u00000012"
    );
}

#[test]
fn an_unknown_bot_or_another_bot_version_is_rejected() {
    assert!(matches!(
        "bot:clever@1".parse::<Player>(),
        Err(PlayerError::UnknownBot { .. })
    ));
    assert!(matches!(
        "bot:purposeful@2".parse::<Player>(),
        Err(PlayerError::BotVersion { .. })
    ));
    assert!(matches!(
        "someone".parse::<Player>(),
        Err(PlayerError::Label(_))
    ));
}

use uuid::Uuid;

const GAMES_SEGMENT: &str = "games";

/// The game id in a `/games/{gameId}/...` path. Only a UUID counts, so a
/// caller cannot put arbitrary text into the logs or the active game count.
pub fn game_id_from_path(path: &str) -> Option<Uuid> {
    let mut segments = path.split('/').filter(|segment| !segment.is_empty());
    if segments.next()? != GAMES_SEGMENT {
        return None;
    }
    Uuid::try_parse(segments.next()?).ok()
}

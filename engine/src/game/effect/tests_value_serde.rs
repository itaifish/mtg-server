use super::Value;

const STORED_X_VALUE: &str = "\"XValue\"";

#[test]
fn the_x_value_keeps_the_name_stored_games_use() {
    assert_eq!(serde_json::to_string(&Value::X).unwrap(), STORED_X_VALUE);
    assert_eq!(
        serde_json::from_str::<Value>(STORED_X_VALUE).unwrap(),
        Value::X
    );
}

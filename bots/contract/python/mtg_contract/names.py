"""Column and metadata key names. `tests/names_test.py` checks they match `schema.json`."""

from enum import StrEnum


class ColumnName(StrEnum):
    EPISODE_ID = "episode_id"
    SEAT = "seat"
    STEP = "step"
    GAME_STEP = "game_step"
    TURN = "turn"
    DECISION_KIND = "decision_kind"
    LIST_SHA256 = "list_sha256"
    OPPONENT_LIST_SHA256 = "opponent_list_sha256"
    PRESET_DECK_ID = "preset_deck_id"
    OPPONENT_PRESET_DECK_ID = "opponent_preset_deck_id"
    GAME_SEED = "game_seed"
    POLICY_SEED = "policy_seed"
    TOKENS_CAT = "tokens_cat"
    TOKENS_NUM = "tokens_num"
    CAND_KIND = "cand_kind"
    CAND_CARD = "cand_card"
    CAND_PART = "cand_part"
    CAND_REF = "cand_ref"
    CAND_NUM = "cand_num"
    ACTION = "action"
    BEHAVIOR_LOGP = "behavior_logp"
    VALUE = "value"
    REWARD = "reward"
    TERMINAL = "terminal"
    TURN_CAP = "turn_cap"
    POLICY_VERSION = "policy_version"
    CHECKPOINT_ID = "checkpoint_id"
    OPPONENT = "opponent"


class MetadataKey(StrEnum):
    ENGINE_COMMIT = "engine_commit"
    MACRO_VERSION = "macro_version"
    RUN_ID = "run_id"
    ACTOR_ID = "actor_id"
    MODE = "mode"
    DECK_TABLE_ROWS = "deck_table_rows"
    DECK_TABLE_SHA256 = "deck_table_sha256"


class StampKey(StrEnum):
    SCHEMA_VERSION = "schema_version"
    ENCODER_VERSION = "encoder_version"
    FEATURES_VERSION = "features_version"
    CARD_TABLE_ROWS = "card_table_rows"
    CARD_TABLE_SHA256 = "card_table_sha256"
    CARD_FEATURES_ROWS = "card_features_rows"
    CARD_FEATURES_SHA256 = "card_features_sha256"
    CARD_PARTS_ROWS = "card_parts_rows"
    CARD_PARTS_SHA256 = "card_parts_sha256"


class ParityColumn(StrEnum):
    LOGITS = "logits"
    EXPECTED_VALUE = "expected_value"

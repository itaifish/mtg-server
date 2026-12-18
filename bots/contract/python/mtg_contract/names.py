"""Column and metadata key names. `tests/names_test.py` checks they match `schema.json`."""

from enum import StrEnum


class ColumnName(StrEnum):
    EPISODE_ID = "episode_id"
    SEAT = "seat"
    STEP = "step"
    TURN = "turn"
    DECISION_KIND = "decision_kind"
    DECK_ID = "deck_id"
    OPPONENT_DECK_ID = "opponent_deck_id"
    SEED = "seed"
    TOKENS_CAT = "tokens_cat"
    TOKENS_NUM = "tokens_num"
    CAND_KIND = "cand_kind"
    CAND_REF = "cand_ref"
    CAND_NUM = "cand_num"
    ACTION = "action"
    BEHAVIOR_LOGP = "behavior_logp"
    VALUE = "value"
    REWARD = "reward"
    TERMINAL = "terminal"
    TRUNCATED = "truncated"
    POLICY_VERSION = "policy_version"
    CHECKPOINT_ID = "checkpoint_id"
    OPPONENT_CHECKPOINT_ID = "opponent_checkpoint_id"


class MetadataKey(StrEnum):
    SCHEMA_VERSION = "schema_version"
    ENCODER_VERSION = "encoder_version"
    ENGINE_COMMIT = "engine_commit"
    MACRO_VERSION = "macro_version"
    RUN_ID = "run_id"
    ACTOR_ID = "actor_id"
    MODE = "mode"

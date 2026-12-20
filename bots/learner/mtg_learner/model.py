"""The policy and value network over the contract's tokens and candidates."""

from __future__ import annotations

from dataclasses import dataclass

import torch
import torch.nn.functional as F  # noqa: N812
from mtg_contract.ids import UNKNOWN_CARD
from mtg_contract.parts import UNKNOWN_PART
from torch import Tensor, nn

from mtg_learner.config import ModelConfig
from mtg_learner.layout import TokenLayout, token_layout
from mtg_learner.trained_features import TrainedFeatures

QKV = 3
CARD_FEATURES = "card_features"
CARD_PARTS = "card_parts"


@dataclass(frozen=True)
class Init:
    embedding_std: float = 0.02
    policy_out_std: float = 0.01
    value_out_std: float = 1.0


INIT = Init()


@dataclass(frozen=True)
class PolicyOutput:
    """`logits` is float32 [B, C], raw at padded candidates. `value` is float32 [B]."""

    logits: Tensor
    value: Tensor


def gather_tokens(hidden: Tensor, index: Tensor) -> Tensor:
    """Reads the token rows `index` names, with `REF_SHIFT` already applied.

    Index 0 means no reference and reads a zero row, so a missing reference adds nothing.
    """
    batch, _, width = hidden.shape
    ext = torch.cat([hidden.new_zeros(batch, 1, width), hidden], dim=1)
    expanded = index.unsqueeze(-1).expand(-1, -1, width)
    return torch.gather(ext, 1, expanded)


class Block(nn.Module):
    """A pre-LayerNorm transformer layer with masked scaled dot product attention."""

    def __init__(self, config: ModelConfig) -> None:
        super().__init__()
        if config.d_model % config.heads:
            raise ValueError(f"d_model {config.d_model} does not split into {config.heads} heads")
        self.heads = config.heads
        self.attn_norm = nn.LayerNorm(config.d_model, eps=config.layer_norm_eps)
        self.qkv = nn.Linear(config.d_model, QKV * config.d_model)
        self.attn_out = nn.Linear(config.d_model, config.d_model)
        self.ff_norm = nn.LayerNorm(config.d_model, eps=config.layer_norm_eps)
        self.ff_in = nn.Linear(config.d_model, config.feed_forward)
        self.ff_out = nn.Linear(config.feed_forward, config.d_model)

    def forward(self, x: Tensor, attend: Tensor) -> Tensor:
        batch, tokens, width = x.shape
        qkv = self.qkv(self.attn_norm(x)).reshape(batch, tokens, QKV, self.heads, -1)
        query, key, value = qkv.permute(2, 0, 3, 1, 4).unbind(0)
        attended = F.scaled_dot_product_attention(query, key, value, attn_mask=attend)
        x = x + self.attn_out(attended.transpose(1, 2).reshape(batch, tokens, width))
        out: Tensor = x + self.ff_out(F.gelu(self.ff_in(self.ff_norm(x))))
        return out


class PolicyNet(nn.Module):
    """The forward pass takes the ONNX inputs of `schema.json` in their listed order.

    `features` is the feature table the network trains with, this build's by default. Its rows
    are a buffer, so the ONNX export writes them as a constant and a checkpoint never reads a
    newer table. A card id at or above its row count reads as `<unknown>`. The projection's input
    width is the table's column count, so a network from another `features_version` is built from
    the table its checkpoint saved.
    """

    vocabulary_columns: Tensor
    vocabulary_offsets: Tensor
    card_features: Tensor
    card_parts: Tensor

    def __init__(
        self,
        config: ModelConfig,
        layout: TokenLayout | None = None,
        features: TrainedFeatures | None = None,
    ) -> None:
        super().__init__()
        self.config = config
        self.layout = layout or token_layout()
        self.features = features or TrainedFeatures.local()
        width = config.d_model
        table = self.features.model_input()
        self.register_buffer(CARD_FEATURES, table, persistent=True)
        parts = self.features.parts.model_input()
        self.register_buffer(CARD_PARTS, parts, persistent=True)
        self.register_buffer(
            "vocabulary_columns",
            torch.tensor(self.layout.vocabulary_columns, dtype=torch.int64),
            persistent=False,
        )
        self.register_buffer(
            "vocabulary_offsets",
            torch.tensor(self.layout.vocabulary_offsets, dtype=torch.int64),
            persistent=False,
        )
        self.vocabulary = nn.Embedding(self.layout.vocabulary_rows, width)
        self.cards = nn.Embedding(self.layout.card_rows, width)
        self.card_projection = nn.Linear(table.shape[1], width, bias=False)
        self.part_projection = nn.Linear(parts.shape[1], width, bias=False)
        self.token_num = nn.Linear(self.layout.f_num, width)
        self.pointers = nn.ModuleList(
            nn.Linear(width, width, bias=False) for _ in self.layout.pointer_columns
        )
        self.blocks = nn.ModuleList(Block(config) for _ in range(config.layers))
        self.final_norm = nn.LayerNorm(width, eps=config.layer_norm_eps)

        self.cand_kinds = nn.Embedding(self.layout.cand_kind_rows, width)
        self.cand_num = nn.Linear(self.layout.cand_num, width)
        self.cand_refs = nn.ModuleList(nn.Linear(width, width, bias=False) for _ in range(2))
        self.policy_global = nn.Linear(width, config.head_hidden)
        self.policy_cand = nn.Linear(width, config.head_hidden, bias=False)
        self.policy_out = nn.Linear(config.head_hidden, 1)

        self.value_hidden = nn.Linear(width, config.head_hidden)
        self.value_out = nn.Linear(config.head_hidden, 1)
        self._init_weights()

    def _init_weights(self) -> None:
        for table in (self.vocabulary, self.cards, self.cand_kinds):
            nn.init.normal_(table.weight, std=INIT.embedding_std)
        nn.init.normal_(self.policy_out.weight, std=INIT.policy_out_std)
        nn.init.zeros_(self.policy_out.bias)
        nn.init.orthogonal_(self.value_out.weight, gain=INIT.value_out_std)
        nn.init.zeros_(self.value_out.bias)

    def project_cards(self) -> Tensor:
        """The feature projection of every row of the table, [rows, d_model]. Projecting the
        table once and gathering rows costs rows x F_CARD x d_model multiply-adds a forward pass,
        where projecting each token's gathered row would cost B x T x F_CARD x d_model and hold a
        [B, T, F_CARD] tensor for the backward pass."""
        projected: Tensor = self.card_projection(self.card_features)
        return projected

    def embed_card(self, card_id: Tensor, projected: Tensor) -> Tensor:
        """The id embedding plus the projected feature row, for every slot that names a card.
        `projected` is `project_cards()`."""
        rows = self.card_features.shape[0]
        known = torch.where(card_id < rows, card_id, torch.full_like(card_id, UNKNOWN_CARD))
        embedded: Tensor = self.cards(known) + F.embedding(known, projected)
        return embedded

    def embed_part(self, cand_part: Tensor) -> Tensor:
        """The projection of the `card_parts.csv` row of the mode or ability each candidate
        picks. A row at or above the table's row count reads as `<unknown>`; row 0, no part,
        is all zeros and adds nothing."""
        rows = self.card_parts.shape[0]
        known = torch.where(cand_part < rows, cand_part, torch.full_like(cand_part, UNKNOWN_PART))
        embedded: Tensor = F.embedding(known, self.part_projection(self.card_parts))
        return embedded

    def encode_tokens(
        self, tokens_cat: Tensor, tokens_num: Tensor, token_mask: Tensor, projected: Tensor
    ) -> Tensor:
        codes = tokens_cat.index_select(2, self.vocabulary_columns) + self.vocabulary_offsets
        embedded = (
            self.vocabulary(codes).sum(dim=2)
            + self.embed_card(tokens_cat[:, :, self.layout.card_column], projected)
            + self.token_num(tokens_num)
        )
        hidden = embedded
        for column, project in zip(self.layout.pointer_columns, self.pointers, strict=True):
            hidden = hidden + project(gather_tokens(embedded, tokens_cat[:, :, column]))
        attend = token_mask[:, None, None, :]
        for block in self.blocks:
            hidden = block(hidden, attend)
        normed: Tensor = self.final_norm(hidden)
        return normed

    def forward(  # noqa: PLR0913, PLR0917
        self,
        tokens_cat: Tensor,
        tokens_num: Tensor,
        token_mask: Tensor,
        cand_kind: Tensor,
        cand_card: Tensor,
        cand_part: Tensor,
        cand_ref: Tensor,
        cand_num: Tensor,
        cand_mask: Tensor,
    ) -> tuple[Tensor, Tensor]:
        """Returns float32 logits [B, C] and value [B]. `cand_mask` is accepted so the graph
        takes every ONNX input; padded logits are raw and every reader masks them."""
        del cand_mask
        projected = self.project_cards()
        hidden = self.encode_tokens(tokens_cat, tokens_num, token_mask, projected)
        summary = hidden[:, 0]
        cand = (
            self.cand_kinds(cand_kind)
            + self.embed_card(cand_card, projected)
            + self.embed_part(cand_part)
            + self.cand_num(cand_num)
        )
        for slot, project in enumerate(self.cand_refs):
            cand = cand + project(gather_tokens(hidden, cand_ref[:, :, slot]))
        joint = self.policy_global(summary).unsqueeze(1) + self.policy_cand(cand)
        logits = self.policy_out(F.gelu(joint)).squeeze(-1)

        value = torch.tanh(self.value_out(F.gelu(self.value_hidden(summary))).squeeze(-1))
        return logits.float(), value.float()

    def output(self, *inputs: Tensor) -> PolicyOutput:
        logits, value = self(*inputs)
        return PolicyOutput(logits, value)


def parameter_count(model: nn.Module) -> int:
    return sum(parameter.numel() for parameter in model.parameters())


def transformer_parameter_count(model: PolicyNet) -> int:
    return sum(parameter_count(block) for block in model.blocks)

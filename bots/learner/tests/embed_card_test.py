"""Projecting the feature table once and gathering rows gives the same embedding and gradients as
projecting each token's gathered feature row."""

from __future__ import annotations

import torch
from mtg_contract.ids import UNKNOWN_CARD
from torch import Tensor

from mtg_learner.config import ModelConfig
from mtg_learner.model import PolicyNet

TINY = ModelConfig(d_model=16, layers=1, heads=2, feed_forward=32, head_hidden=16)
SEED = 11
BATCH, TOKENS = 4, 9
ATOL = 1e-5


def per_token(model: PolicyNet, card_id: Tensor) -> Tensor:
    """The embedding with each token's feature row gathered before the projection."""
    rows = model.card_features.shape[0]
    known = torch.where(card_id < rows, card_id, torch.full_like(card_id, UNKNOWN_CARD))
    embedded: Tensor = model.cards(known) + model.card_projection(model.card_features[known])
    return embedded


def test_the_table_projection_matches_the_per_token_projection() -> None:
    torch.manual_seed(SEED)
    model = PolicyNet(TINY)
    rows = model.card_features.shape[0]
    card_id = torch.randint(0, rows + 5, (BATCH, TOKENS))

    gathered = model.embed_card(card_id, model.project_cards())
    gathered.square().sum().backward()  # type: ignore[no-untyped-call]
    grad = model.card_projection.weight.grad
    assert grad is not None
    table_grad = grad.clone()
    model.zero_grad()

    reference = per_token(model, card_id)
    reference.square().sum().backward()  # type: ignore[no-untyped-call]
    assert torch.allclose(gathered, reference, atol=ATOL)
    assert model.card_projection.weight.grad is not None
    assert torch.allclose(table_grad, model.card_projection.weight.grad, atol=ATOL)

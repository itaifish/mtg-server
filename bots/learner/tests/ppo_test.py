import torch

from mtg_learner.config import PpoConfig
from mtg_learner.distributions import masked_log_softmax
from mtg_learner.ppo import StepTargets, normalize_per_deck, ppo_loss

CONFIG = PpoConfig(entropy_coef=0.0, value_coef=0.0)
MEAN_ATOL = 1e-6
STD_ATOL = 1e-5


def _targets(prox_logp: torch.Tensor, advantage: torch.Tensor, rho: torch.Tensor) -> StepTargets:
    rows = len(advantage)
    return StepTargets(
        action=torch.zeros(rows, dtype=torch.int64),
        prox_logp=prox_logp,
        advantage=advantage,
        rho=rho,
        value_target=torch.zeros(rows),
    )


def test_at_ratio_one_the_loss_is_the_rho_weighted_advantage() -> None:
    mask = torch.ones(3, 2, dtype=torch.bool)
    log_probs = masked_log_softmax(torch.tensor([[0.5, 0.0], [1.0, -1.0], [0.0, 0.0]]), mask)
    advantage = torch.tensor([1.0, -2.0, 0.5])
    rho = torch.tensor([1.0, 0.5, 0.25])
    loss = ppo_loss(
        log_probs, mask, torch.zeros(3), _targets(log_probs[:, 0], advantage, rho), CONFIG
    )
    torch.testing.assert_close(loss.policy, -(rho * advantage).mean())
    assert float(loss.clip_fraction) == 0.0


def test_a_ratio_past_the_clip_with_positive_advantage_has_no_gradient() -> None:
    mask = torch.ones(1, 2, dtype=torch.bool)
    logits = torch.tensor([[2.0, 0.0]], requires_grad=True)
    log_probs = masked_log_softmax(logits, mask)
    prox = log_probs.detach()[:, 0] - 0.5
    loss = ppo_loss(
        log_probs, mask, torch.zeros(1), _targets(prox, torch.ones(1), torch.ones(1)), CONFIG
    )
    loss.total.backward()  # type: ignore[no-untyped-call]
    assert logits.grad is not None
    assert float(logits.grad.abs().sum()) == 0.0
    assert float(loss.clip_fraction) == 1.0


def test_advantages_are_normalized_within_each_deck() -> None:
    advantage = torch.tensor([1.0, 3.0, 10.0, 20.0, 30.0])
    deck = torch.tensor([0, 0, 4, 4, 4])
    out = normalize_per_deck(advantage, deck, 1e-8)
    for code in (0, 4):
        rows = out[deck == code]
        assert abs(float(rows.mean())) < MEAN_ATOL
        assert abs(float(rows.std(unbiased=False)) - 1.0) < STD_ATOL

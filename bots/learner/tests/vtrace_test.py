"""Fixed-tensor checks of the V-trace recurrences against independent NumPy references."""

import numpy as np
import pytest
import torch
from numpy.typing import NDArray

from mtg_learner.vtrace import Recurrence, vtrace

type Floats = NDArray[np.float64]

LENGTHS = (5, 1, 8, 3)
ATOL = 1e-5


def _episodes(rng: np.random.Generator) -> tuple[Floats, Floats]:
    rows = sum(LENGTHS)
    rewards = np.zeros(rows)
    ends = np.cumsum(LENGTHS) - 1
    rewards[ends] = rng.choice([-1.0, 0.0, 1.0], size=len(LENGTHS))
    values = rng.uniform(-0.9, 0.9, size=rows)
    return rewards, values


def cleanrl_gae(rewards: Floats, values: Floats, gamma: float, lam: float) -> Floats:
    """CleanRL's ppo.py GAE loop over a flat buffer, with `dones` marking the last rows."""
    rows = len(rewards)
    dones = np.zeros(rows)
    dones[np.cumsum(LENGTHS) - 1] = 1.0
    advantages = np.zeros(rows)
    lastgaelam = 0.0
    for t in reversed(range(rows)):
        nextnonterminal = 1.0 - dones[t]
        nextvalues = values[t + 1] if t + 1 < rows else 0.0
        delta = rewards[t] + gamma * nextvalues * nextnonterminal - values[t]
        lastgaelam = delta + gamma * lam * nextnonterminal * lastgaelam
        advantages[t] = lastgaelam
    return advantages


def explicit_vtrace(
    rewards: Floats, values: Floats, ratio: Floats, rec: Recurrence
) -> tuple[Floats, Floats]:
    """The closed form of Espeholt et al., eq. 1, with `c_i = lambda * min(c_bar, ratio_i)`:
    `v_s = V_s + sum_t gamma^(t-s) (prod_{i<t} c_i) rho_t delta_t`, per episode."""
    targets = np.zeros_like(values)
    advantages = np.zeros_like(values)
    start = 0
    for length in LENGTHS:
        r = rewards[start : start + length]
        v = values[start : start + length]
        p = ratio[start : start + length]
        nxt = np.append(v[1:], 0.0)
        delta = r + rec.gamma * nxt - v
        rho = np.minimum(rec.rho_bar, p)
        c = rec.lam * np.minimum(rec.c_bar, p)
        diff = np.zeros(length)
        for s in range(length):
            total, trace = 0.0, 1.0
            for t in range(s, length):
                total += rec.gamma ** (t - s) * trace * rho[t] * delta[t]
                trace *= c[t]
            diff[s] = total
        targets[start : start + length] = v + diff
        next_diff = np.append(diff[1:], 0.0)
        advantages[start : start + length] = delta + rec.gamma * rec.lam * next_diff
        start += length
    return targets, advantages


def _run(rewards: Floats, values: Floats, log_ratio: Floats, rec: Recurrence) -> tuple[Floats, ...]:
    out = vtrace(
        torch.tensor(rewards, dtype=torch.float64),
        torch.tensor(values, dtype=torch.float64),
        torch.tensor(log_ratio, dtype=torch.float64),
        torch.tensor(LENGTHS),
        rec,
    )
    return out.value_target.numpy(), out.advantage.numpy(), out.rho.numpy()


@pytest.mark.parametrize("gamma", [1.0, 0.99])
def test_lag_zero_matches_cleanrl_gae(gamma: float) -> None:
    rewards, values = _episodes(np.random.default_rng(1))
    rec = Recurrence(gamma=gamma, lam=0.95, rho_bar=1.0, c_bar=1.0)
    targets, advantages, rho = _run(rewards, values, np.zeros_like(values), rec)
    gae = cleanrl_gae(rewards, values, gamma, rec.lam)
    np.testing.assert_allclose(advantages, gae, atol=ATOL)
    np.testing.assert_allclose(targets - values, gae, atol=ATOL)
    np.testing.assert_allclose(rho, 1.0)


def test_lambda_one_matches_the_vtrace_closed_form() -> None:
    rng = np.random.default_rng(2)
    rewards, values = _episodes(rng)
    log_ratio = rng.normal(scale=0.6, size=len(values))
    rec = Recurrence(gamma=1.0, lam=1.0, rho_bar=1.0, c_bar=1.0)
    targets, advantages, _ = _run(rewards, values, log_ratio, rec)
    expected_targets, expected_advantages = explicit_vtrace(rewards, values, np.exp(log_ratio), rec)
    np.testing.assert_allclose(targets, expected_targets, atol=ATOL)
    np.testing.assert_allclose(advantages, expected_advantages, atol=ATOL)


def test_off_policy_ratios_above_and_below_one() -> None:
    rng = np.random.default_rng(3)
    rewards, values = _episodes(rng)
    ratio = np.where(np.arange(len(values)) % 2 == 0, 1.7, 0.4)
    rec = Recurrence(gamma=1.0, lam=0.95, rho_bar=1.0, c_bar=1.0)
    targets, advantages, rho = _run(rewards, values, np.log(ratio), rec)
    expected_targets, expected_advantages = explicit_vtrace(rewards, values, ratio, rec)
    np.testing.assert_allclose(targets, expected_targets, atol=ATOL)
    np.testing.assert_allclose(advantages, expected_advantages, atol=ATOL)
    np.testing.assert_allclose(rho, np.minimum(1.0, ratio))
    gae = cleanrl_gae(rewards, values, rec.gamma, rec.lam)
    assert not np.allclose(advantages, gae, atol=ATOL)


def test_the_last_row_never_bootstraps() -> None:
    rec = Recurrence(gamma=1.0, lam=0.95, rho_bar=1.0, c_bar=1.0)
    out = vtrace(
        torch.tensor([0.0, 0.0]),
        torch.tensor([0.3, 0.8]),
        torch.zeros(2),
        torch.tensor([2]),
        rec,
    )
    assert float(out.value_target[1]) == pytest.approx(0.0)
    assert float(out.advantage[1]) == pytest.approx(-0.8)

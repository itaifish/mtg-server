"""Spot first for the GPU group of a training step, with On-Demand when Spot has no capacity.

A training step starts the GPU group on Spot. When the group wants an instance and has none, and
either a launch failed for lack of capacity or `spot_wait_seconds` passed, the group switches to
On-Demand. The switch happens only while the group has no instance, because EC2 Auto Scaling
replaces a running instance to match a new purchase option, and a replaced GPU host loses the
work it had not checkpointed. The group stays On-Demand until the next training step starts.

The same check runs during `watch`, so a Spot interruption whose replacement cannot launch also
falls back. The learner then resumes from the last checkpoint pushed to S3.
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime, timedelta
from typing import Final

from mtg_ops.clock import Clock
from mtg_ops.cloud import Cloud, Purchase
from mtg_ops.stack import FLEETS, Fleet


@dataclass(frozen=True)
class _CapacityTiming:
    # Spend under the $500 limit matters less than wall time, so the wait for Spot is short.
    spot_wait_seconds: float = 300.0


CAPACITY_TIMING: Final = _CapacityTiming()


class GpuCapacity:
    def __init__(self, cloud: Cloud, clock: Clock, printer: Callable[[str], None]) -> None:
        self.cloud = cloud
        self.clock = clock
        self.say = printer
        self.asg_name = FLEETS[Fleet.GPU].asg_name
        self._empty_since: datetime | None = None

    def prefer_spot(self) -> None:
        """Puts the empty GPU group back on Spot before a training step scales it."""
        self._empty_since = None
        if self.cloud.purchase(self.asg_name) is Purchase.SPOT:
            return
        if self.cloud.describe_group(self.asg_name).instance_ids:
            self.say(f"{self.asg_name} still has an instance, so it stays On-Demand.")
            return
        self.cloud.set_purchase(self.asg_name, Purchase.SPOT)
        self.say(f"{self.asg_name} launches Spot instances again.")

    def check(self) -> None:
        """Switches the GPU group to On-Demand when it wants an instance that Spot cannot give."""
        group = self.cloud.describe_group(self.asg_name)
        if group.desired == 0 or group.instance_ids:
            self._empty_since = None
            return
        now = self.clock.now()
        if self._empty_since is None:
            self._empty_since = now
        if self.cloud.purchase(self.asg_name) is Purchase.ON_DEMAND:
            return
        failures = self.cloud.capacity_failures(self.asg_name, self._empty_since)
        waited = now - self._empty_since >= timedelta(seconds=CAPACITY_TIMING.spot_wait_seconds)
        if not failures and not waited:
            return
        reason = (
            failures[-1]
            if failures
            else f"no Spot instance after {CAPACITY_TIMING.spot_wait_seconds:.0f} seconds"
        )
        self.cloud.set_purchase(self.asg_name, Purchase.ON_DEMAND)
        self.say(f"{self.asg_name} switches to On-Demand: {reason}")

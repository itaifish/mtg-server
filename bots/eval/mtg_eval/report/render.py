"""Writes the report as `report.json` and `report.md`."""

import json
from dataclasses import asdict
from pathlib import Path
from typing import Any, Final

from mtg_eval.elo.ladder import Ladder, Rating
from mtg_eval.paired import Estimate
from mtg_eval.report.build import Report, TimeoutRow

JSON_NAME: Final = "report.json"
MARKDOWN_NAME: Final = "report.md"
JSON_INDENT: Final = 2


def _estimate(estimate: Estimate | None) -> dict[str, float] | None:
    return None if estimate is None else asdict(estimate)


def _timeouts(rows: tuple[TimeoutRow, ...]) -> list[dict[str, Any]]:
    return [
        {
            "label": row.label,
            "trials": row.trials,
            "timeouts": row.timeouts,
            "rate": row.rate,
            "upper_95": row.upper,
            "passes_1_percent_gate": row.passes,
        }
        for row in rows
    ]


def _ladder(ladder: Ladder | None) -> dict[str, Any] | None:
    if ladder is None:
        return None
    return {
        "players": {player: asdict(rating) for player, rating in ladder.players.items()},
        "decks": {str(deck): asdict(rating) for deck, rating in ladder.decks.items()},
        "seat": asdict(ladder.seat),
        "residual_points": {cell.label(): value for cell, value in ladder.residuals.items()},
        "games": ladder.games,
        "resamples": ladder.resamples,
    }


def report_json(report: Report) -> dict[str, Any]:
    """Scores are points. Ratings are pool Elo with the random bot pinned at 500."""
    return {
        "eval_id": report.eval_id,
        "rules": [
            {"rule": str(r.rule), "verdict": str(r.verdict), "detail": r.detail}
            for r in report.rules
        ],
        "uplift_points": [
            {
                "seat_cell": u.cell.label(),
                "both": _estimate(u.both.points()),
                "play": _estimate(u.play.points()),
                "draw": _estimate(u.draw.points()),
            }
            for u in report.uplift
        ],
        "probe_gain_points": [
            {"side": p.side, "at_1m": _estimate(p.at_1m), "at_2m": _estimate(p.at_2m)}
            for p in report.probes
        ],
        "eval_timeouts": _timeouts(report.eval_timeouts),
        "shard_timeouts": _timeouts(report.shard_timeouts),
        "faults": asdict(report.faults),
        "ladder": _ladder(report.ladder),
    }


def _cell(estimate: Estimate | None) -> str:
    if estimate is None:
        return "not measured"
    return f"{estimate.mean:.2f} [{estimate.low:.2f}, {estimate.high:.2f}]"


def _rating(rating: Rating) -> str:
    return f"{rating.value:.0f} [{rating.low:.0f}, {rating.high:.0f}]"


def _table(header: list[str], rows: list[list[str]]) -> list[str]:
    lines = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
    lines.extend("| " + " | ".join(row) + " |" for row in rows)
    return [*lines, ""]


def report_markdown(report: Report) -> str:
    lines = [f"# Experiment 1 report: {report.eval_id}", ""]
    lines += _table(
        ["Rule", "Verdict", "Detail"],
        [[str(r.rule), str(r.verdict), r.detail] for r in report.rules],
    )
    if report.uplift:
        lines += ["## Uplift (points, 95% paired t interval)", ""]
        lines += _table(
            ["Seat-cell", "Both seats", "Play seat", "Draw seat"],
            [
                [
                    u.cell.label(),
                    _cell(u.both.points()),
                    _cell(u.play.points()),
                    _cell(u.draw.points()),
                ]
                for u in report.uplift
            ],
        )
    if report.probes:
        lines += ["## Probe gains (points)", ""]
        lines += _table(
            ["Side", "1M", "2M"], [[p.side, _cell(p.at_1m), _cell(p.at_2m)] for p in report.probes]
        )
    for title, rows in (
        ("Evaluation timeouts per seat-cell", report.eval_timeouts),
        ("Self-play turn caps per seat-cell and seat", report.shard_timeouts),
    ):
        if rows:
            lines += [f"## {title}", ""]
            lines += _table(
                ["Seat-cell", "Games", "Timeouts", "Rate", "95% upper", "1% gate"],
                [
                    [
                        row.label,
                        str(row.trials),
                        str(row.timeouts),
                        f"{row.rate:.4f}",
                        f"{row.upper:.4f}",
                        "pass" if row.passes else "fail",
                    ]
                    for row in rows
                ],
            )
    ladder = report.ladder
    if ladder is not None:
        lines += ["## Pool Elo (random bot pinned at 500, 95% bootstrap interval)", ""]
        lines += _table(
            ["Player", "Pool Elo"], [[p, _rating(r)] for p, r in ladder.players.items()]
        )
        lines += _table(
            ["Deck", "Deck term"], [[str(d), _rating(r)] for d, r in ladder.decks.items()]
        )
        lines += [f"Seat term (play): {_rating(ladder.seat)}", ""]
        lines += _table(
            ["Seat-cell", "Residual (match points)"],
            [[cell.label(), f"{value:.2f}"] for cell, value in ladder.residuals.items()],
        )
    return "\n".join(lines)


def write_report(report: Report, directory: Path) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    (directory / JSON_NAME).write_text(json.dumps(report_json(report), indent=JSON_INDENT) + "\n")
    (directory / MARKDOWN_NAME).write_text(report_markdown(report))

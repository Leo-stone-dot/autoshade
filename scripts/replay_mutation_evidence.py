#!/usr/bin/env python3
"""Replay the mutation evidence table against the current tree.

Every evidence row may carry an executable mutation: the exact literal to
replace in one production file, and what to replace it with. This script
applies it, runs the recorded test command and requires it to FAIL, restores
the file byte-for-byte, runs the command again and requires it to PASS.

Rows without `find` are prose-only: they describe a mutation nobody can
re-run. `--require-all` turns that debt into a failure, so the count can only
shrink.

    python3 scripts/replay_mutation_evidence.py            # replay what it can
    python3 scripts/replay_mutation_evidence.py --require-all
    python3 scripts/replay_mutation_evidence.py --only tests/store_behavior.rs::a_half_applied
"""

from __future__ import annotations

import argparse
import csv
import shlex
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EVIDENCE = ROOT / "docs" / "main_test_mutation_evidence.tsv"
REQUIRED = [
    "current_test",
    "production",
    "mutation",
    "result",
    "command",
    "date",
    "main_case",
    "note",
]
EXECUTABLE = ["find", "replace"]
TIMEOUT_S = 1800


def unescape(text: str) -> str:
    out: list[str] = []
    i = 0
    while i < len(text):
        if text[i] == "\\" and i + 1 < len(text):
            nxt = text[i + 1]
            if nxt == "n":
                out.append("\n")
                i += 2
                continue
            if nxt == "t":
                out.append("\t")
                i += 2
                continue
            if nxt == "\\":
                out.append("\\")
                i += 2
                continue
        out.append(text[i])
        i += 1
    return "".join(out)


def run(command: str) -> tuple[int, str]:
    result = subprocess.run(
        shlex.split(command),
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=TIMEOUT_S,
    )
    tail = (result.stdout + result.stderr).strip().splitlines()[-6:]
    return result.returncode, "\n".join(tail)


def replay(row: dict[str, str]) -> tuple[str, str]:
    path = ROOT / row["production"]
    find = unescape(row["find"])
    replace = unescape(row["replace"])
    original = path.read_text(encoding="utf-8")
    if original.count(find) != 1:
        return "bad-mutation", f"{row['production']}: literal occurs {original.count(find)} times"
    try:
        path.write_text(original.replace(find, replace, 1), encoding="utf-8")
        code, tail = run(row["command"])
        if code == 0:
            return "survived", f"the test stayed green under its own mutation:\n{tail}"
    finally:
        path.write_text(original, encoding="utf-8")
    code, tail = run(row["command"])
    if code != 0:
        return "broken-green", f"the restored tree does not pass:\n{tail}"
    return "ok", ""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--require-all", action="store_true")
    parser.add_argument("--only", default=None)
    args = parser.parse_args()

    with EVIDENCE.open(encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle, delimiter="\t")
        fields = reader.fieldnames or []
        missing = [name for name in REQUIRED if name not in fields]
        if missing:
            print(f"evidence table is missing columns: {missing}", file=sys.stderr)
            return 1
        rows = list(reader)

    replayable = [r for r in rows if r.get("find", "").strip()]
    prose_only = [r for r in rows if not r.get("find", "").strip()]
    if args.only:
        replayable = [r for r in replayable if args.only in r["current_test"]]
        prose_only = []

    failures = 0
    for row in replayable:
        status, why = replay(row)
        mark = "PASS" if status == "ok" else "FAIL"
        print(f"{mark} {status:12} {row['current_test']}")
        if status != "ok":
            failures += 1
            print(f"     {why}", file=sys.stderr)

    print(
        f"replayed={len(replayable)} passed={len(replayable) - failures} "
        f"failed={failures} prose-only={len(prose_only)}"
    )
    if failures:
        return 1
    if args.require_all and prose_only:
        print(
            "prose-only evidence rows are not replayable: give each a find/replace pair",
            file=sys.stderr,
        )
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

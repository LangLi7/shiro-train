#!/usr/bin/env python3
"""Liest Trainings-JSONL und gibt eine Zeile je Lauf aus: Kaltstart, Schrittzeit, Durchsatz.

Warum es das gibt
-----------------
Die Schrittzeit stand bisher als eine Zahl in einer Doku, ohne den Befehl, der sie
erzeugt hat, und ohne Trennung von Startphase und Schritt. Beides ist noetig:
der Kaltstart (Modellbau, erster Kernel) ist einmalig, die Schrittzeit ist der
Kostentreiber, und in frueheren Runden wurden beide verwechselt
(docs/research/2026-11-25-kaltstart.md).

Der Logger schreibt je Ereignis `t_ms` (Millisekunden seit dem Anlegen des
Loggers). Damit gilt:
    run_start.t_ms            = Startphase bis zum Ende des Modellbaus
    erster step.t_ms - start  = der erste Schritt samt Kernel-Kompilierung
    Median der steps ab 2     = die eingeschwungene Schrittzeit

Aufruf:
    python scripts/stepbench.py out/bench-pb6/logs/*.jsonl
    python scripts/stepbench.py --tsv out/bench-pb6/messung.tsv logs/*.jsonl

Der erste Schritt wird aus dem Median genommen, weil er Autotune und
Kompilierung enthaelt. Mit --keep-first bleibt er drin.
"""

from __future__ import annotations

import argparse
import glob
import json
import statistics
import sys
from pathlib import Path

GFLOP_PER_STEP = 6.0  # 6 N D: forward + backward, die uebliche Naeherung


def lire(path: Path) -> list[dict]:
    events = []
    with path.open("r", encoding="utf-8") as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                events.append(json.loads(line))
            except json.JSONDecodeError:
                continue
    return events


def analyse(path: Path, keep_first: bool) -> dict | None:
    events = lire(path)
    start = next((e for e in events if e.get("event") == "run_start"), None)
    steps = [e for e in events if e.get("event") == "step" and "ms" in e]
    if start is None or not steps:
        return None

    params = start.get("params") or 0
    batch = start.get("batch_size") or 0
    seq = start.get("seq_len") or 0
    tokens = batch * seq

    measured = steps if keep_first else steps[1:]
    if not measured:
        measured = steps
    ms = [float(s["ms"]) for s in measured]
    median_ms = statistics.median(ms)

    # Kaltstart nur, wenn der Logger schon Zeitstempel schreibt.
    init_ms = start.get("t_ms")
    first_step_ms = None
    if init_ms is not None and steps[0].get("t_ms") is not None:
        first_step_ms = float(steps[0]["t_ms"]) - float(init_ms)

    seconds = median_ms / 1000.0
    return {
        "file": path.name,
        "run": start.get("run", "?"),
        "params": params,
        "tokens": tokens,
        "steps": len(steps),
        "init_s": None if init_ms is None else float(init_ms) / 1000.0,
        "first_step_s": None if first_step_ms is None else first_step_ms / 1000.0,
        "median_ms": median_ms,
        "min_ms": min(ms),
        "max_ms": max(ms),
        "tok_s": tokens / seconds if seconds > 0 else 0.0,
        "gflops": GFLOP_PER_STEP * params * tokens / seconds / 1e9 if seconds > 0 else 0.0,
    }


def fmt(value, digits=1, suffix=""):
    if value is None:
        return "-"
    return f"{value:,.{digits}f}{suffix}"


def main() -> int:
    ap = argparse.ArgumentParser(description="Kaltstart und Schrittzeit aus Trainings-JSONL")
    ap.add_argument("files", nargs="+", help="JSONL-Dateien oder Globs")
    ap.add_argument("--tsv", help="Ergebnis zusaetzlich als TSV-Zeile an diese Datei anhaengen")
    ap.add_argument("--keep-first", action="store_true", help="ersten Schritt im Median lassen")
    args = ap.parse_args()

    paths: list[Path] = []
    for pattern in args.files:
        found = sorted(glob.glob(pattern))
        paths.extend(Path(p) for p in (found or [pattern]))

    rows = [r for r in (analyse(p, args.keep_first) for p in paths if p.is_file()) if r]
    if not rows:
        print("Keine auswertbare JSONL gefunden (run_start + step fehlen).", file=sys.stderr)
        return 2

    header = (
        f"{'Lauf':<16} {'Param':>12} {'Tok/Schritt':>11} {'Kaltstart':>10} "
        f"{'Schritt 1':>10} {'Median':>9} {'Tok/s':>9} {'GFLOPS':>8}"
    )
    print(header)
    print("-" * len(header))
    for r in rows:
        print(
            f"{r['run'][:16]:<16} {r['params']:>12,} {r['tokens']:>11,} "
            f"{fmt(r['init_s'], 1, ' s'):>10} {fmt(r['first_step_s'], 1, ' s'):>10} "
            f"{fmt(r['median_ms'], 0, ' ms'):>9} {fmt(r['tok_s'], 0):>9} {fmt(r['gflops'], 0):>8}"
        )

    if args.tsv:
        target = Path(args.tsv)
        new = not target.exists()
        with target.open("a", encoding="utf-8") as fh:
            if new:
                fh.write(
                    "run\tparams\ttokens_per_step\tinit_s\tfirst_step_s\t"
                    "median_step_ms\tmin_step_ms\tmax_step_ms\ttok_s\tgflops\tfile\n"
                )
            for r in rows:
                fh.write(
                    f"{r['run']}\t{r['params']}\t{r['tokens']}\t"
                    f"{fmt(r['init_s'], 3)}\t{fmt(r['first_step_s'], 3)}\t"
                    f"{r['median_ms']:.3f}\t{r['min_ms']:.3f}\t{r['max_ms']:.3f}\t"
                    f"{r['tok_s']:.1f}\t{r['gflops']:.1f}\t{r['file']}\n"
                )
        print(f"\nTSV: {target}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

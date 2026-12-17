"""Berechnet den Upload-Plan: welche lokale Datei fehlt in welchem HF-Repo.

Nur lesend. Verglichen wird der ZIELPFAD im Repo, nicht der Dateiname: sonst
gilt ein `manifest.json` in irgendeinem Ordner als Nachweis fuer jedes andere
`manifest.json` (genau dieser Fehler steckte in der ersten Fassung).

Die Zuordnung ist dieselbe wie in hf_sichern.py:
  checkpoints/<datei>       -> shiro-checkpoints  <datei>        (flach)
  models/<ordner>/<datei>   -> shiro-checkpoints  <datei>        (flach)
  out/<pfad>                -> shiro-checkpoints  out/<pfad>
  data/<pfad>               -> shiro-korpora      <pfad>
"""
from __future__ import annotations

import json
from pathlib import Path

from huggingface_hub import HfApi

ROOT = Path(__file__).resolve().parent.parent
CHECKPOINTS_REPO = "ChangChi7/shiro-checkpoints"
KORPUS_REPO = "ChangChi7/shiro-korpora"
api = HfApi()

STAND = ROOT / "tmp_hf_stand.json"
PLAN = ROOT / "tmp_hf_plan.json"


def human(n: float) -> str:
    for unit in ("B", "KB", "MB", "GB"):
        if abs(n) < 1000 or unit == "GB":
            return "%.1f %s" % (n, unit)
        n /= 1000
    return "%.1f GB" % n


def fetch(repo: str, kind: str) -> dict:
    info = api.repo_info(repo_id=repo, repo_type=kind, files_metadata=True)
    return {s.rfilename: (s.size or 0) for s in (info.siblings or [])}


def target_for(group: str, rel: str) -> tuple:
    """(repo, repo_type, path_in_repo) - dieselbe Regel wie im Uploader."""
    if group in ("checkpoints", "models"):
        return CHECKPOINTS_REPO, "model", Path(rel).name
    if group == "out":
        return CHECKPOINTS_REPO, "model", rel
    if group == "data":
        return KORPUS_REPO, "dataset", rel[len("data/"):]
    raise ValueError(group)


def main() -> None:
    remote = {
        ("model", CHECKPOINTS_REPO): fetch(CHECKPOINTS_REPO, "model"),
        ("dataset", KORPUS_REPO): fetch(KORPUS_REPO, "dataset"),
    }
    (ROOT / "tmp_hf_stand.json").write_text(
        json.dumps({("%s|%s" % k): {"kind": k[0], "count": len(v), "bytes": sum(v.values()),
                                     "files": v} for k, v in remote.items()},
                   indent=1, ensure_ascii=False), encoding="utf-8")

    plan = {}
    gesamt_dateien = gesamt_bytes = 0
    print("=== Luecke je Gruppe (Zielpfad-Vergleich)\n")
    for group in ("checkpoints", "models", "out", "data"):
        base = ROOT / group
        fehlt, da, bytes_f = [], 0, 0
        kollision = {}
        for p in sorted(base.rglob("*")):
            if not p.is_file() or ".cache" in p.parts or p.name == ".gitkeep":
                continue
            rel = str(p.relative_to(ROOT)).replace("\\", "/")
            repo, kind, target = target_for(group, rel)
            files = remote[(kind, repo)]
            if target in files and files[target] == p.stat().st_size:
                da += 1
                continue
            if target in files:
                kollision[target] = (files[target], p.stat().st_size)
            fehlt.append(rel)
            bytes_f += p.stat().st_size
        plan[group] = {"fehlt": fehlt, "fehlt_bytes": bytes_f, "schon_da": da,
                       "groessen_abweichend": kollision}
        gesamt_dateien += len(fehlt)
        gesamt_bytes += bytes_f
        print("%-12s fehlt: %4d (%8s) | schon auf HF: %4d | Zielpfad mit anderer Groesse: %d" % (
            group, len(fehlt), human(bytes_f), da, len(kollision)))

    print("\n=== fehlend in data/ (je Ordner)")
    seen = {}
    for rel in plan["data"]["fehlt"]:
        key = rel.split("/")[1]
        seen[key] = seen.get(key, 0) + 1
    for k, v in sorted(seen.items(), key=lambda kv: -kv[1]):
        print("  %-24s %3d Dateien" % (k, v))

    print("\nGESAMT fehlt: %s in %d Dateien" % (human(gesamt_bytes), gesamt_dateien))
    PLAN.write_text(json.dumps(plan, indent=1, ensure_ascii=False), encoding="utf-8")
    print("JSON: tmp_hf_plan.json")


if __name__ == "__main__":
    main()

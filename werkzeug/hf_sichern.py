"""Laedt hoch, was laut tmp_hf_plan.json auf dem Hub fehlt.

Resumierbar: der Fortschritt steht in tmp_hf_upload.jsonl, und vorhandene
Dateien werden vor dem Start erneut geprueft. Kein Loeschen, nur Hinzufuegen.

    python werkzeug/hf_sichern.py [--gruppe checkpoints|models|out|data|alle]
"""
from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

from huggingface_hub import CommitOperationAdd, HfApi

ROOT = Path(__file__).resolve().parent.parent
PLAN = ROOT / "tmp_hf_plan.json"
LOG = ROOT / "tmp_hf_upload.jsonl"

CHECKPOINTS_REPO = "ChangChi7/shiro-checkpoints"
KORPUS_REPO = "ChangChi7/shiro-korpora"

api = HfApi()


def human(n: float) -> str:
    for unit in ("B", "KB", "MB", "GB"):
        if abs(n) < 1000 or unit == "GB":
            return "%.1f %s" % (n, unit)
        n /= 1000
    return "%.1f GB" % n


def log(entry: dict) -> None:
    entry["ts"] = time.strftime("%Y-%m-%dT%H:%M:%S")
    with LOG.open("a", encoding="utf-8") as fh:
        fh.write(json.dumps(entry, ensure_ascii=False) + "\n")


def remote_paths(repo: str, repo_type: str) -> set:
    try:
        info = api.repo_info(repo_id=repo, repo_type=repo_type, files_metadata=True)
    except Exception as exc:  # noqa: BLE001
        print("!! repo_info %s: %s" % (repo, exc), flush=True)
        return set()
    return {s.rfilename for s in (info.siblings or [])}


def target_for(group: str, rel_from_root: str) -> tuple:
    """(repo, repo_type, path_in_repo) fuer eine lokale Datei."""
    if group == "checkpoints":
        return CHECKPOINTS_REPO, "model", Path(rel_from_root).name
    if group == "models":
        return CHECKPOINTS_REPO, "model", Path(rel_from_root).name
    if group == "out":
        return CHECKPOINTS_REPO, "model", rel_from_root  # schon mit out/ davor
    if group == "data":
        return KORPUS_REPO, "dataset", rel_from_root[len("data/"):]
    raise ValueError(group)


def collect(group: str, plan: dict) -> list:
    """Liste von (lokal, repo, repo_type, path_in_repo, groesse)."""
    items = []
    for rel in plan[group]["fehlt"]:
        local = ROOT / rel
        if not local.is_file():
            print("  uebersprungen, fehlt lokal: %s" % rel, flush=True)
            continue
        repo, kind, target = target_for(group, rel)
        items.append((local, repo, kind, target, local.stat().st_size))
    return items


def upload_batch(items: list) -> None:
    """Ein Commit mit mehreren Dateien; bei Fehlschlag einzeln."""
    ops = [CommitOperationAdd(path_in_repo=target, path_or_fileobj=str(local))
           for local, _repo, _kind, target, _size in items]
    repo_id, repo_type = items[0][1], items[0][2]
    try:
        api.create_commit(repo_id=repo_id, repo_type=repo_type, operations=ops,
                          commit_message="backup: %d Datei(en) aus dem Arbeitsstand" % len(items))
    except Exception as exc:  # noqa: BLE001
        print("  Stapel fehlgeschlagen (%s), einzeln weiter" % exc, flush=True)
        for local, _r, _k, target, _size in items:
            for versuch in range(3):
                try:
                    api.create_commit(
                        repo_id=repo_id, repo_type=repo_type,
                        operations=[CommitOperationAdd(path_in_repo=target,
                                                       path_or_fileobj=str(local))],
                        commit_message="backup: %s" % target)
                    break
                except Exception as eins:  # noqa: BLE001
                    print("    %s Versuch %d: %s" % (target, versuch + 1, eins), flush=True)
                    time.sleep(5 * (versuch + 1))
            else:
                log({"status": "fehler", "datei": str(local), "ziel": target})
                continue


def run(group: str, plan: dict) -> None:
    items = collect(group, plan)
    if not items:
        print("%s: nichts zu tun" % group, flush=True)
        return
    repo_id, repo_type = items[0][1], items[0][2]
    vorhanden = remote_paths(repo_id, repo_type)
    offen = [it for it in items if it[3] not in vorhanden]
    gesamt = sum(it[4] for it in offen)
    print("%s: %d Datei(en), %s -> %s (%s)" % (
        group, len(offen), human(gesamt), repo_id, repo_type), flush=True)
    if not offen:
        return

    stapel, stapel_bytes = [], 0
    fertig, fertig_bytes = 0, 0
    start = time.time()
    for it in offen:
        stapel.append(it)
        stapel_bytes += it[4]
        if stapel_bytes >= 1_500_000_000 or len(stapel) >= 40:
            upload_batch(stapel)
            for local, _r, _k, target, size in stapel:
                log({"status": "ok", "gruppe": group, "datei": str(local), "ziel": target, "bytes": size})
            fertig += len(stapel)
            fertig_bytes += stapel_bytes
            dauer = max(time.time() - start, 1)
            print("  %3d/%d  %s  (%.1f MB/s)" % (
                fertig, len(offen), human(fertig_bytes), fertig_bytes / dauer / 1e6), flush=True)
            stapel, stapel_bytes = [], 0
    if stapel:
        upload_batch(stapel)
        for local, _r, _k, target, size in stapel:
            log({"status": "ok", "gruppe": group, "datei": str(local), "ziel": target, "bytes": size})
        fertig += len(stapel)
        fertig_bytes += stapel_bytes
        print("  %3d/%d  %s" % (fertig, len(offen), human(fertig_bytes)), flush=True)
    print("%s: fertig, %s hochgeladen in %.0f s" % (group, human(fertig_bytes), time.time() - start), flush=True)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--gruppe", default="alle",
                    choices=["alle", "checkpoints", "models", "out", "data"])
    args = ap.parse_args()
    if not PLAN.exists():
        print("tmp_hf_plan.json fehlt - erst werkzeug/hf_plan.py laufen lassen")
        return 2
    plan = json.loads(PLAN.read_text(encoding="utf-8"))
    gruppen = ["checkpoints", "models", "out", "data"] if args.gruppe == "alle" else [args.gruppe]
    for g in gruppen:
        run(g, plan)
    return 0


if __name__ == "__main__":
    sys.exit(main())

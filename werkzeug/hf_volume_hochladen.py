"""Laedt runpod-volume/ als Spiegel nach ChangChi7/shiro-checkpoints.

Zielpfad: runpod-volume/<pfad wie im Volume>. Vorhandene Ziele mit gleicher
Groesse werden uebersprungen. Kein Loeschen.
"""
from __future__ import annotations

import json
import time
from pathlib import Path

from huggingface_hub import CommitOperationAdd, HfApi

ROOT = Path(__file__).resolve().parent.parent
QUELLE = ROOT / "runpod-volume"
REPO = "ChangChi7/shiro-checkpoints"
PRAEFIX = "runpod-volume/"
LOG = ROOT / "tmp_hf_volume.jsonl"
api = HfApi()


def human(n: float) -> str:
    for unit in ("B", "KB", "MB", "GB"):
        if abs(n) < 1000 or unit == "GB":
            return "%.1f %s" % (n, unit)
        n /= 1000
    return "%.1f GB" % n


def main() -> None:
    info = api.repo_info(repo_id=REPO, repo_type="model", files_metadata=True)
    remote = {s.rfilename: (s.size or 0) for s in info.siblings or []}

    offen = []
    for p in sorted(QUELLE.rglob("*")):
        if not p.is_file() or p.name == "_listing-from-pod.json":
            continue
        rel = str(p.relative_to(QUELLE)).replace("\\", "/")
        ziel = PRAEFIX + rel
        if remote.get(ziel) == p.stat().st_size:
            continue
        offen.append((p, ziel, p.stat().st_size))

    gesamt = sum(x[2] for x in offen)
    print("%d Datei(en), %s -> %s (%s)" % (len(offen), human(gesamt), REPO, PRAEFIX), flush=True)
    if not offen:
        return

    stapel, stapel_bytes, fertig = [], 0, 0
    start = time.time()

    def sende(batch: list) -> None:
        ops = [CommitOperationAdd(path_in_repo=ziel, path_or_fileobj=str(p))
               for p, ziel, _ in batch]
        try:
            api.create_commit(repo_id=REPO, repo_type="model", operations=ops,
                              commit_message="backup: runpod-volume %d Datei(en)" % len(batch))
        except Exception as exc:  # noqa: BLE001
            print("  Stapel fehlgeschlagen: %s, einzeln" % exc, flush=True)
            for p, ziel, _ in batch:
                try:
                    api.create_commit(repo_id=REPO, repo_type="model",
                                      operations=[CommitOperationAdd(path_in_repo=ziel,
                                                                     path_or_fileobj=str(p))],
                                      commit_message="backup: runpod-volume %s" % ziel)
                except Exception as eins:  # noqa: BLE001
                    print("    FEHLER %s: %s" % (ziel, eins), flush=True)

    for i, eintrag in enumerate(offen, 1):
        stapel.append(eintrag)
        stapel_bytes += eintrag[2]
        if stapel_bytes >= 500_000_000 or len(stapel) >= 100 or i == len(offen):
            sende(stapel)
            fertig += len(stapel)
            with LOG.open("a", encoding="utf-8") as fh:
                fh.write(json.dumps({"ts": time.strftime("%Y-%m-%dT%H:%M:%S"), "gruppe": "runpod-volume",
                                     "dateien": [z for _, z, _ in stapel]}, ensure_ascii=False) + "\n")
            print("  %3d/%d  %s  (%.0f s)" % (fertig, len(offen), human(sum(x[2] for x in offen[:fertig])),
                                              time.time() - start), flush=True)
            stapel, stapel_bytes = [], 0
    print("fertig in %.0f s" % (time.time() - start), flush=True)


if __name__ == "__main__":
    main()

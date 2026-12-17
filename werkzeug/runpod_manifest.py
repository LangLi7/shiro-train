"""Schreibt runpod-volume/MANIFEST.json: was auf dem Global-Volume lag und was
davon byte-identisch schon im HF-Repo liegt."""
from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ZIEL = ROOT / "runpod-volume"
LISTE = ZIEL / "_listing-from-pod.json"

DOPPELT = {
    "500m-gross16k/ckpt/gross16k-step012000.state": {
        "sha256": "19d7cbf47b674e9a3721988cb3a0d90ea058e2d59691ba97c8b9c08144fa9392",
        "gleich_wie": "gross16k-step012000.state",
    },
    "500m-10500/ckpt/steps10500-step010500.state": {
        "sha256": "6348ec55d8ff5f6e7bb6a0d678647e2907e67c2fb9bf67af99bbcc5098775b3b",
        "gleich_wie": "steps10500-step10500.state",
    },
    "500m-10500/ckpt/steps10500-step10500.safetensors": {
        "sha256": "6dede9530092ca4b835e6d84aa9a07bd3509d277788ce34c7d114d8b58d02b68",
        "gleich_wie": "steps10500-step10500.safetensors",
    },
}


def main() -> None:
    eintraege = json.loads(LISTE.read_text(encoding="utf-8"))
    eintraege = [e for e in eintraege if e["path"] != "_listing-from-pod.json"]
    manifest = {
        "quelle": "Runpod Global Volume 'shiro-projekt' (cmwoyonz5000007l2eazekkze), EUR-IS-1",
        "abzug": "2026-12-17",
        "volume_dateien": len(eintraege),
        "volume_bytes": sum(e["size"] for e in eintraege),
        "nicht_enthalten": {
            p: dict(DOPPELT[p], grund="byte-identisch mit einer Datei im selben Repo (SHA-256 verglichen)")
            for p in DOPPELT
        },
        "eintraege": eintraege,
    }
    (ZIEL / "MANIFEST.json").write_text(
        json.dumps(manifest, indent=1, ensure_ascii=False), encoding="utf-8")
    print("MANIFEST.json: %d Volume-Dateien, %.2f GB, %d bewusst nicht enthalten" % (
        manifest["volume_dateien"], manifest["volume_bytes"] / 1e9, len(DOPPELT)))


if __name__ == "__main__":
    main()

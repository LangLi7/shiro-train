"""Holt Dateien aus dem Runpod-Global-Volume ueber den Pod-Proxy.

Der S3-Weg faellt aus (Runpod: das S3-API kann nur Network-Volumes), deshalb
laeuft im Pod ein `http.server` und hier wird per HTTPS geladen. Der Proxy kappt
jede Anfrage nach ~100 s und drosselt schnell aufeinanderfolgende Anfragen mit
403 - deshalb Range-Fortsetzung, Retry mit Pause und ein eigener User-Agent.

    python werkzeug/runpod_holen.py --max-mb 50
    python werkzeug/runpod_holen.py --pfad 500m-gross16k/ckpt/gross16k-step016000.state
"""
from __future__ import annotations

import argparse
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ZIEL = ROOT / "runpod-volume"
LISTE = ZIEL / "_listing-from-pod.json"
BASIS = "https://htymszk6e9tlsu-8000.proxy.runpod.net/"
UA = "shiro-transfer/1.0 (runpod global volume abzug)"


def human(n: float) -> str:
    for unit in ("B", "KB", "MB", "GB"):
        if abs(n) < 1000 or unit == "GB":
            return "%.1f %s" % (n, unit)
        n /= 1000
    return "%.1f GB" % n


def laden(rel: str, groesse: int) -> bool:
    ziel = ZIEL / rel
    ziel.parent.mkdir(parents=True, exist_ok=True)
    if ziel.exists() and ziel.stat().st_size == groesse:
        return True
    url = BASIS + urllib.parse.quote(rel)
    fehlschlaege = 0
    while fehlschlaege < 30:
        schon = ziel.stat().st_size if ziel.exists() else 0
        if schon == groesse:
            return True
        req = urllib.request.Request(url, headers={"User-Agent": UA})
        if schon:
            req.add_header("Range", "bytes=%d-" % schon)
        try:
            with urllib.request.urlopen(req, timeout=90) as antwort:
                with ziel.open("ab") as fh:
                    while True:
                        block = antwort.read(4 << 20)
                        if not block:
                            break
                        fh.write(block)
        except urllib.error.HTTPError as exc:
            if exc.code == 404:
                print("  404 bei %s" % rel, flush=True)
                return False
            fehlschlaege += 1
            time.sleep(min(30, 2 * fehlschlaege))
            continue
        except (urllib.error.URLError, TimeoutError, OSError, ConnectionError):
            fehlschlaege += 1
            time.sleep(2)
            continue
    return ziel.exists() and ziel.stat().st_size == groesse


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--max-mb", type=float, default=1e9)
    ap.add_argument("--pfad", default="")
    ap.add_argument("--ohne", nargs="*", default=[])
    ap.add_argument("--pause", type=float, default=0.05)
    args = ap.parse_args()

    eintraege = json.loads(LISTE.read_text(encoding="utf-8"))
    offen, bytes_offen = [], 0
    for e in eintraege:
        rel, groesse = e["path"], e["size"]
        if rel == "_listing-from-pod.json" or groesse == 0 or rel in args.ohne:
            continue
        if args.pfad and rel != args.pfad:
            continue
        if groesse > args.max_mb * 1_000_000:
            continue
        ziel = ZIEL / rel
        if ziel.exists() and ziel.stat().st_size == groesse:
            continue
        offen.append((rel, groesse))
        bytes_offen += groesse

    print("%d Datei(en), %s" % (len(offen), human(bytes_offen)), flush=True)
    start = time.time()
    geladen = 0
    fehler = []
    for i, (rel, groesse) in enumerate(offen, 1):
        ok = laden(rel, groesse)
        if ok:
            geladen += groesse
        else:
            fehler.append(rel)
        if i % 50 == 0 or i == len(offen):
            dauer = max(time.time() - start, 1)
            print("  %3d/%d  %s geladen  %d Fehler  (%.1f MB/s)" % (
                i, len(offen), human(geladen), len(fehler), geladen / dauer / 1e6), flush=True)
        time.sleep(args.pause)
    print("fertig in %.0f s, %s, Fehler: %d" % (time.time() - start, human(geladen), len(fehler)), flush=True)
    if fehler:
        print("FEHLERLISTE:", ", ".join(fehler[:20]), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())

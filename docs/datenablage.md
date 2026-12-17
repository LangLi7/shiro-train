---
stand: 2026-12-17
tags:
  - shiro/daten
  - shiro/huggingface
---

# Datenablage: wo alles liegt (Stand 17.12.2026)

## Kurzfassung

Alles, was vorher nur lokal oder auf dem RunPod-Volume lag, liegt jetzt auf
Hugging Face. Das RunPod-Global-Volume ist leer und geloescht, es laufen keine
Pods. Drei Orte, klar getrennt:

| Ort | Was | Umfang |
|---|---|---|
| **Hugging Face** `ChangChi7/shiro-checkpoints` (privat) | Modellgewichte, Trainingsstaende, Messlaeufe (`out/`), Runpod-Spiegel (`runpod-volume/`) | 1028 Dateien, 63,05 GB |
| **Hugging Face** `ChangChi7/shiro-korpora` (dataset, oeffentlich) | Korpora, Datenformat (`DATENFORMAT.md`) | 730 Dateien, 3,22 GB |
| **GitHub** `LangLi7/shiro-train` | Quellcode, Konfigurationen, Dokumentation, kleine Manifeste | Repo |
| **Lokal** `D:\...\Shiro` | Arbeitsstand: Rust-Build, Arbeitskopien, `models/`, `out/`, `data/` | ~65 GB, davon ~40 GB Arbeitsdaten |

Der Arbeitsstand bleibt lokal, weil er beim Entwickeln gebraucht wird. Gesichert
ist er zusaetzlich an den zwei Orten oben - lokal ist nie die einzige Kopie.

## RunPod: leer und geloescht (17.12.2026)

Das **Global-Volume `shiro-projekt`** (`cmwoyonz5000007l2eazkekze`, 22,97 GB,
728 Dateien, 2,07 $/Monat) ist uebertragen und danach geloescht. Der
Transfer-Pod (2 vCPU `cpu3c`, 0,06 $/h, `python:3.11-slim`) ist ebenfalls
beendet. Auf dem Konto gibt es damit **keine Pods und keine Volumes** mehr; die
einzigen Kosten dieser Aktion waren der Pod fuer rund 45 Minuten (~0,05 $).

### Warum es keinen S3-Weg gab

Runpod dokumentiert es selbst: *"The S3-compatible API supports network volumes
only. It doesn't work with global volumes. To move files into or out of a global
volume, attach it to a Pod."* Deshalb: CPU-Pod mit `mounts.global`, im Pod
`python -m http.server 8000 --directory /data`, von hier ueber den Pod-Proxy
gezogen. Der Proxy kappt jede Anfrage nach ~100 s und drosselt schnelle Folgen
mit 403 - der Abzug arbeitet deshalb mit Range-Fortsetzung, Wiederholung und
eigenem User-Agent.

### Was nicht gespiegelt wurde, weil es schon da war

Drei grosse Dateien des Volumes sind **byte-identisch** mit Dateien, die im
selben Repo liegen. Beweis ist der SHA-256, auf dem Volume gerechnet und mit dem
LFS-Objekt auf Hugging Face verglichen:

| Volume-Datei | SHA-256 | gleich wie im Repo |
|---|---|---|
| `500m-gross16k/ckpt/gross16k-step012000.state` | `19d7cbf4...fa9392` | `gross16k-step012000.state` |
| `500m-10500/ckpt/steps10500-step010500.state` | `6348ec55...775b3b` | `steps10500-step10500.state` |
| `500m-10500/ckpt/steps10500-step10500.safetensors` | `6dede953...2b68` | `steps10500-step10500.safetensors` |

Alle uebrigen 725 Dateien liegen als Spiegel unter `runpod-volume/` (gleiche
Pfade wie im Volume). `runpod-volume/MANIFEST.json` listet alle 728 Eintraege mit
Groesse und nennt die drei ausgelassenen.

Die beiden wirklich neuen grossen Staende sind `gross16k-step016000.state`
(6,11 GB) und `gross16k-step16000.safetensors` (2,04 GB), dazu `bin/shiro`
(139 MB) und 722 kleine Dateien: Logs, Configs, Korpora (`korpus-17`,
`korpus-gross`, `korpus-mix`, `korpus-neu`, `corpus`), `blindtest`,
`shiro-code` und `target/`-Reste.

## Nachweis

- **Volumen-Pruefung:** 728 von 728 Volume-Dateien haben ein Gegenstueck auf
  Hugging Face (725 gespiegelt, 3 per SHA-256 als identisch belegt), 22,97 GB.
- **Arbeitsstand-Pruefung:** `werkzeug/hf_plan.py` vergleicht lokal gegen
  Hugging Face ueber den **Zielpfad**, nicht ueber den Dateinamen. Ergebnis:
  `checkpoints` 0 fehlend, `out` 0 fehlend, `data` 0 fehlend (bis auf
  `data/README.md`, das als `DATENFORMAT.md` liegt). Bei `models` sind 17
  Dateien offen; darunter zwei 2,03-GB-Download-Caches, die per SHA-256 als
  identisch mit `g16k12/...` und `g16k16/...` im Repo belegt sind. Die
  Micro-Modelle, `shiro-linux-cuda` und die uebrigen Kleinigkeiten liegen unter
  `models/...` im Repo.

### Zwei Fallen, die beim Messen aufgefallen sind

1. **Namensgleichheit ist kein Nachweis.** Die erste Lueckenmessung verglich
   Dateinamen ueber alle Repos. Damit galt jedes `manifest.json` als Beleg fuer
   jedes andere - 190 Korpus-Dateien und 52 in `out/` blieben unentdeckt. Erst
   der Zielpfad-Vergleich (`werkzeug/hf_plan.py`) hat sie gefunden.
2. **`size` ist bei Xet-Dateien nicht die Dateigroesse.** Hugging Face meldet
   fuer `runpod-volume/.../gross16k-step016000.state` 2,4 GB, obwohl die Datei
   6,11 GB hat; massgeblich ist der LFS-SHA-256, und der stimmt. Wer nur die
   Groesse vergleicht, haelt eine vollstaendige Datei fuer unvollstaendig.

## Werkzeuge (unter `werkzeug/`)

| Skript | Aufgabe |
|---|---|
| `hf_plan.py` | Luecke messen: lokal gegen Hub, Vergleich ueber den Zielpfad |
| `hf_sichern.py` | hochladen, was fehlt (`--gruppe checkpoints\|models\|out\|data`) |
| `hf_volume_hochladen.py` | `runpod-volume/` als Spiegel hochladen |
| `runpod_holen.py` | Dateien aus dem Global-Volume ueber den Pod-Proxy ziehen |
| `runpod_manifest.py` | `runpod-volume/MANIFEST.json` schreiben |

Alle sind wiederholbar: sie ueberspringen, was schon da ist, und loeschen nichts.

## Offen

- **`shiro-checkpoints` ist privat.** Privater Speicher kostet ab einem
  Kontingent Geld, oeffentlicher nicht. Ein Umschalten auf oeffentlich spart
  diese Kosten, ist aber eine Sichtbarkeitsentscheidung: Gewichte, Logs und
  Trainingskonfiguration werden fuer jeden lesbar, und zurueckholen laesst sich
  eine einmalige Veroeffentlichung nicht. `docs/modell-ablage-huggingface.md`
  haelt die fruehere Linie fest ("kein oeffentliches, solange die Datenlage
  ungeklaert ist") - die Entscheidung liegt beim Nutzer.
- **Der lokale Arbeitsstand bleibt gross** (~40 GB in `models/`, `out/`, `data/`).
  Er ist gesichert, koennte also bis auf einen kleinen Rest weg - aber das ist
  eine Aufraeumfrage, keine Sicherungsfrage.

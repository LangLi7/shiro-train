# GPU-Baseline messen

Der Trainingslogger des Projekts schreibt bereits Loss, Schrittzeit und Bytes/s
als JSONL. Der externe Harness ergänzt die Gerätemessung für einen echten Burn-
Trainingslauf.

## Aufruf

```bash
scripts/benchmark-gpu.sh CONFIG OUTPUT_DIR [STEPS] [SAMPLE_MS]
```

Beispiel für einen kurzen Baseline-Lauf:

```bash
scripts/benchmark-gpu.sh configs/train500-mix.toml /workspace/bench/fp32 20 250
```

`OUTPUT_DIR` muss ein eigenes Experimentverzeichnis sein. Der Harness setzt
`SHIRO_CHECKPOINTS` und `SHIRO_LOGS` auf Unterordner dieses Verzeichnisses und
verändert keine bestehenden Checkpoints.

## Ausgaben

- `nvidia-smi.csv`: Zeitstempel, GPU-Speicherbelegung, Auslastung und Leistung.
- `train.stdout.log`: vollständige CLI-Ausgabe.
- `benchmark.env`: Konfiguration, Git-Commit und Laufstatus.
- `logs/*.jsonl`: Loss, Schrittzeit und Bytes/s aus dem bestehenden Logger.

Die Speicherwerte aus `nvidia-smi` sind Gerätemesswerte. Sie entsprechen nicht
automatisch Burn-Allocatorwerten für „allocated“ oder „reserved“. Diese beiden
Zähler bleiben offen, solange der verwendete Burn-0.22-Pfad sie nicht anbietet.

## Vergleichsregeln

Für Baseline und spätere Varianten müssen Modellkonfiguration, Checkpoint,
Datensatz, Seed, Schrittzahl und effektive Batchgröße gleich bleiben. Pro
Optimierung wird ein eigenes `OUTPUT_DIR` verwendet. Historische Checkpoints
werden nicht überschrieben.

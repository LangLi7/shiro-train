# Schrittzeit messen: was stimmt und was nicht

Stand 25.11.2026. Alle Zahlen sind auf dieser Maschine gemessen, mit Befehl und
Commit. Wo eine Zahl von einem anderen Gerät stammt, steht das dabei.

## Die Frage

Die Dokumentation führt seit Runde 269 zwei Erklärungen für 1,54 s/Schritt:

1. Burn starte je Tensor-Operation einen Kernel, ~320 pro Schritt — das
   erkläre die Zeit.
2. Das `burn/fusion`-Feature sei nicht nutzbar, weil es `burn-remote 0.22.0`
   ziehe, das auf crates.io fehle.

Wenn (1) stimmt, hilft Fusion. Wenn nicht, hilft nur weniger Arbeit oder eine
schnellere Zahlenform. Die beiden Erklärungen ziehen in verschiedene
Richtungen — deshalb wurden sie geprüft, bevor ein Hebel gebaut wird.

## Der Aufbau

Gerät: RTX 3060 12 GB, Treiber 621.40, CUDA-Build `target-win-cuda/release`,
`shiro 0.1.0`. Ausgangspunkt `02872e2` (Arbeitsbaum mit unversionierten
Configs, siehe Hinweis unten).

```powershell
shiro train --config out/bench-pb6/bench25m.toml --backend cuda
```

Die Config ist `configs/bench-tokens.toml` (shiro-25m) nachgebaut, 25 Schritte,
Daten `data/gross-100k/train`, danach aus dem JSONL der Median ab Schritt 2
(Schritt 1 ist Autotune und wird verworfen).

## Die Messreihe

| Variante | Parameter | Batch × Seq | Median je Schritt | je 1024 Token |
|---|---|---|---|---|
| 25M, log 1 | 24 388 352 | 8 × 1024 | 1 092 ms | 137 ms |
| 25M, log 1 | 24 388 352 | 1 × 1024 | 153 ms | 153 ms |
| 4,6M, log 1 | 4 656 640 | 8 × 1024 | 494 ms | 62 ms |
| 25M, log 5 | 24 388 352 | 8 × 1024 | 1 189 ms | 149 ms |
| 25M, log 100 | 24 388 352 | 8 × 1024 | ~1 130 ms | ~141 ms |

**Der Befund, auf den es ankommt:** Achtmal mehr Token kosten achtmal mehr
Zeit (1 092 gegen 153 ms), aber nicht achtmal mehr Kernel. Die Zeit ist
**linear in den Token und ohne messbaren Fixanteil**.

Damit ist Erklärung (1) widerlegt. 320 Kernel-Starts kosten bei 5 µs je Start
1,6 ms — 0,1 % eines Schritts. Die Zahl 320 war richtig gezählt und als
Ursache falsch gedeutet.

## Drei Aussagen, die nicht halten

### 1. „Fusion ist nicht nutzbar"

`burn-0.22.0/Cargo.toml` definiert `fusion = ["ir", "burn-core/fusion", …]`,
`burn-core-0.22.0/Cargo.toml` löst es auf `dep:burn-fusion` und
`burn-cuda?/fusion` auf. `burn-remote` kommt darin **nicht** vor; es ist eine
optionale Abhängigkeit von `burn-dispatch` und steht **nicht** in `Cargo.lock`.

`burn-cuda-0.22.0` hat `default = ["std", "fusion", "autotune", …]`, und
`burn-core/cuda = ["burn-tensor/cuda", "dep:burn-cuda"]` zieht `burn-cuda`
**mit Default-Features**. Fusion ist im CUDA-Build also bereits aktiv.

Der Kommentar in `Cargo.toml` (Zeilen 17–22) ist damit an beiden Stellen
falsch und wurde berichtigt.

### 2. „Burn 0.22 hat keinen Autocast"

Geprüft über alle `burn-*`-Crates im Registry-Cache: **null Treffer** für
`autocast`. Die Sperre in `src/config.rs:404` ist korrekt.

### 3. „Ohne Autocast ist die Zahlenform nicht erreichbar"

`burn-cubecl-0.22.0/src/kernel/base.rs` beschreibt die Register-Promotion
wörtlich: *„the selection paths promote them with `adjust_dtypes` when the tile
matmul needs an accelerator (f32 to tf32, flex32 to f16)"*. Der TF32-Pfad
existiert im Stack. Ob er für die Aufmerksamkeitsformen mit `head_dim 64`
greift, ist **nicht gemessen** — das ist die offene Frage, nicht die Zahlenform
selbst.

## Wo die Zeit wirklich hingeht

Die A100-Referenz aus dem Infrastruktur-Bericht: 509M, 6 × 1024, **1,54 s**,
3 930 Token/s, 12,2 TFLOPS effektiv.

| Messpunkt | Token/s | TFLOPS | Anteil der FP32-Spitze |
|---|---|---|---|
| A100, 509M | 3 930 | 12,2 | **62 %** von 19,5 |
| RTX 3060, 24M | ~7 500 | 0,79 | 6 % von 12,7 |

**62 % der FP32-Spitze sind kein Kaputtheits-Signal, sondern ein gutes
SIMT-Ergebnis.** Genau dieser Wert ist der Hinweis: er sieht aus wie ein
FP32-Kernel, nicht wie ein Tensor-Core-Kernel. Wäre TF32 aktiv, läge die Spitze
bei 156 TFLOPS und der Wirkungsgrad bei 8 %.

Die 3060 liegt bei 6 %, weil sie 5,7-mal weniger Bandbreite hat und die Kette
aus vier materialisierten Aktivierungstensoren je Schicht bandbreitenlastig
ist. Beide Geräte liegen bei 2–6 FLOP je Byte Speicherverkehr — das ist
Bandbreiten-, nicht Rechenland.

## Was daraus folgt

**Nicht gebaut wird:** Kernel-Fusion (bereits aktiv), ein Framework-Wechsel
(dokumentierte Entscheidung D-010), mehr Schritte als Optimierung.

**Die einzige offene Frage mit Hebel:** greift der TF32-Tensor-Core-Pfad für
die Matrizen dieses Modells? Wenn nein, ist der Weg dahin eine erzwungene
Tile-Matmul-Auswahl oder BF16 mit fp32-Mastergewichten — beides ein eigenes
Arbeitspaket, keine Zeile.

**Der nächste billige Test:** eine Mikromessung der beiden Matrixformen
(`[8192,512]×[512,1280]` und `[120,1024,64]×[120,64,1024]`) über Burn auf
dieser Maschine. Kostet keine Miete und sagt, ob der Tensor-Core-Pfad
ausgewählt wird.

## Hinweis zum Arbeitsbaum

Der Messlauf lief auf einem Baum mit unversionierten Configs. Die
Messkonfigurationen liegen unter `out/bench-pb6/` und sind nicht versioniert;
die Messung ist über die Befehle oben reproduzierbar.

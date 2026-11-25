# Kaltstart: die dokumentierte Ursache ist falsch

Stand 25.11.2026, PB-6 Runde 2. Alle Zahlen sind auf dieser Maschine gemessen,
mit Befehl. Was nicht gemessen ist, steht als offen dabei.

## Die Behauptung, die geprüft wurde

`docs/bericht-infrastruktur.md` §4 sagt:

> **Die Modell-Initialisierung.** 509M Zufallszahlen auf der CPU dauern
> **90–140 s**, bevor die GPU überhaupt arbeitet. Bei jedem Kaltstart.

Darauf stand die Empfehlung, Gewichte direkt auf dem Gerät zu erzeugen. Wenn
die Zahl stimmt, ist das der billigste Hebel des Projekts. Wenn nicht, ist die
Empfehlung eine Arbeit ohne Wirkung.

## Was gemessen ist

### 1. Dieselbe Initialisierung, zwei Backends

`out/bench-pb6/init500.toml`: die 500M-Architektur (509 298 176 Parameter),
**ein** Schritt, `batch 1 × seq 64` — der Schritt selbst ist dabei fast nichts.

```powershell
shiro train --config out/bench-pb6/init500.toml --backend cpu
shiro train --config out/bench-pb6/init500.toml --backend cuda
```

| Backend | Wanduhr | Dauer laut Programm |
|---|---|---|
| CPU (Flex) | **14,4 s** | — |
| CUDA (RTX 3060) | **179,1 s** | 171,6 s |

Die Initialisierung ist in beiden Fällen dieselbe: derselbe Seed, derselbe
parallele SplitMix64 (`bb03f94`), dieselben 509M Werte. Auf der CPU kostet sie
14 s. **Die Zahl „90–140 s für 509M Zufallszahlen" ist damit widerlegt.**

### 2. Der Übertrag ist es auch nicht

`examples/h2d_bench.rs` legt die Werte auf dem Host an und misst nur den
Transport zum Gerät:

| Form | Aufrufe | Daten | Zeit |
|---|---|---|---|
| viele winzige (40 kB) | 290 | 11 MB | 0,3 s |
| **Modellform (7 MB je Tensor)** | **290** | **1 943 MB** | **0,4 s** |
| ein Tensor | 1 | 1 943 MB | 0,8 s |

1,94 GB in 290 einzelnen `Tensor::from_data`-Aufrufen kosten **0,4 s**. Die
290 Aufrufe sind also kein Problem — der Verdacht, ein Sync pro Parameter
koste die Zeit, ist damit erledigt, bevor eine Umbauarbeit daraus wurde.

### 3. Der Rest ist ein Einmaleffekt, dessen Quelle offen ist

Dieselbe Konfiguration mehrfach hintereinander:

| Lauf | Schritte | Wanduhr |
|---|---|---|
| 1 | 1 | 179,1 s |
| 2 | 2 | 158,0 s |
| 3 | 3 | **13,1 s** |
| 4 (Cache abgeschaltet) | 1 | 4,0 s |
| 5 (Cache an) | 1 | 2,9 s |

Nach zwei Läufen fällt die Zeit von 179 s auf 3 s. Der naheliegende Verdacht
war der Treiber-JIT-Cache (`%APPDATA%\NVIDIA\ComputeCache`, 303 MB). Der
Gegenversuch mit `CUDA_CACHE_DISABLE=1` widerlegt ihn: **4,0 s statt 179 s.**

Was den Einmaleffekt verursacht, ist damit **nicht** geklärt. Kandidaten, alle
ungeprüft: Kompilierung der CubeCL-Kernel in einen prozessexternen Cache,
Dateisystem-Cache der 107 MB grossen Binärdatei, oder der Virenscanner dieser
Maschine beim ersten Ausführen eines frisch gebauten Binaries.

**Was daraus folgt:** Auf einem Pod ist jeder Container frisch. Ob dort
dieselben 150 s anfallen und wodurch, lässt sich nur dort messen — nicht auf
diesem Windows-Rechner, dessen Einmaleffekt nach zwei Läufen verschwindet.

## Ein weggeworfenes Werkzeug, und warum

Ein Mikrobenchmark der Matrixformen (`examples/matmul_bench.rs`) sollte zeigen,
ob der f32-Pfad die Tensor Cores erreicht. Er ist wieder entfernt, weil er
**falsche Zahlen** lieferte: 744 TFLOPS auf einer Karte mit 12,7 TFLOPS
Spitzenleistung.

Der Grund ist Burns Ausführungsmodell: eine Schleife `out = a.matmul(b)` ohne
Abhängigkeit zwischen den Ergebnissen reiht nur ein; die Arbeit passiert erst
beim Lesen, und die verworfenen Zwischenergebnisse werden nie gerechnet. Auch
eine Kette aus Additionen half nicht — die Zahlen blieben physikalisch
unmöglich. Ein Werkzeug, das solche Werte ausgibt, gehört nicht ins
Repository, auch nicht als Beispiel.

**Die Lehre:** Bei Burn muss jede Messung erzwungen werden (ein Lesen pro
Ergebnis oder eine echte Abhängigkeitskette), und das Ergebnis muss gegen die
Spitzenleistung der Karte geprüft werden, bevor man es glaubt. 744 TFLOPS
waren der Hinweis, nicht das Ergebnis.

## Nachtrag: die Zeit sitzt im ersten Schritt, nicht im Modellbau

Der Logger schreibt seit `logging.rs` je Ereignis `t_ms` (Millisekunden seit dem
Anlegen des Loggers). Der Logger entsteht **vor** dem Modellbau, `run_start`
aber **danach** — damit trennt die Datei die drei Phasen selbst. Ausgewertet mit
`scripts/stepbench.py`:

| Phase | 500M, 1 Schritt | 24M, 25 Schritte |
|---|---|---|
| Daten laden + Modell bauen (`run_start.t_ms`) | **0,5 s** | 0,1 s |
| erster Schritt (`step 1 − run_start`) | **159,4 s** | 3,1 s |
| Median ab Schritt 2 | 1,6 s | 1,4 s |

**Der Modellbau ist es nicht.** 0,5 s für 509M Gewichte — die Zahl „90–140 s für
die Initialisierung" beschreibt einen Vorgang, der eine halbe Sekunde dauert.

Die 160 s liegen im **ersten Schritt**. Zwei Wiederholungen mit demselben
Binary: 159,4 s und 156,4 s. Es ist also kein Aufwärmeffekt, der von selbst
verschwindet, sondern eine feste, pro Prozess einmalige Arbeit im ersten
Schritt — mit hoher Wahrscheinlichkeit die Kompilierung der CubeCL-Kernel für
die vielen Matrixformen des Modells.

**Was das ehrlich heißt:** Für einen Lauf mit 5000 Schritten sind 160 s rund
zwei Prozent der Laufzeit. Der Kaltstart ist damit **kein** nennenswerter
Kostenfaktor — die frühere Empfehlung, dafür die Gewichte auf dem Gerät zu
erzeugen, hätte auf ein Problem von 0,5 s gezielt.

**Was es für die Bewertung bedeutet:** Der verbleibende Kostentreiber ist
unverändert die eingeschwungene Schrittzeit von 1,54 s. Sie ist in dieser Runde
nicht gesenkt worden.


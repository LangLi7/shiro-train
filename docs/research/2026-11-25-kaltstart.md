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

## Was das für den Auftrag bedeutet

Der Kaltstart ist **nicht** durch die Gewichtsinitialisierung erklärt, und die
Empfehlung „Gewichte auf dem Gerät erzeugen" würde die gemessenen 14 s
(bestenfalls) verkürzen, nicht 140 s.

Die offene Frage ist jetzt eine andere und kleinere: **Was kostet ein frischer
Container auf dem Pod bis zum ersten Schritt, und wovon hängt es ab?** Das ist
eine Messung auf dem Pod (zwei Starts, einmal kalt, einmal mit warmem Cache),
kostet wenige Minuten A100-Zeit und braucht eine Zustimmung.

Unberührt bleibt der eigentliche Kostentreiber: 1,54 s je Schritt bei 5000
Schritten sind 2,1 h und rund 4,6 $ je Versuch. Der Kaltstart ist dagegen
einmalig.

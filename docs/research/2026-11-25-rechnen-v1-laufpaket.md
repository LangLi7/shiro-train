# Laufpaket `rechnen-v1` — der Wiederholungstest

Stand 25.11.2026. Alles hier ist vor dem Lauf festgelegt, nicht danach. Der
Lauf selbst ist **nicht** gestartet (bezahlte GPU-Läufe nur mit ausdrücklichem
Ja).

## Die Hypothese (vor dem Lauf)

> Eine Rechenregel entsteht aus **Wiederholung**, nicht aus Vielfalt. Wenn das
> Modell dieselbe kleine Aufgabensippe oft genug sieht, bildet es die Operation
> und wendet sie auf ungesehene Zahlen an.

**Was sie widerlegt:** Bleibt die Antwort-EM auf ungesehenen Aufgaben bei 0 %,
obwohl jede Aufgabe zwölfmal gesehen wurde, dann ist Wiederholung als Erklärung
widerlegt — und damit die letzte offene Variable des bisherigen Aufbaus.

**Warum diese Hypothese:** Der Dosis-Test hat drei Stufen bei 0 % gemessen
(`gross1000`, `gross16k @12000`, `gross16k @16000`), während der Loss auf 0,085
fiel. 100 000 verschiedene Aufgaben sind fast keine Wiederholung. Das ist der
einzige Faktor, der noch nicht gedreht wurde.

## Der eine Faktor gegenüber `gross16k`

| | `gross16k` | `rechnen-v1` |
|---|---|---|
| Aufgaben | 100 000 verschiedene | **512** verschiedene |
| Wiederholungen je Aufgabe | ~1 | **~12** |
| Schritte | 16 000 | 1 000 |
| Schreibweisen | Prosa | 3 Formulierungen |

Gleich bleiben: Architektur (500M, d_model 1280, 32 Schichten, 20 Köpfe),
Byte-Eingabe, fp32, lr 3e-4 cosine, batch 3 × `grad_accum` 2.

## Was am Korpus geprüft ist (gemessen, nicht behauptet)

| Satz | verschiedene Aufgaben | Überlappung mit Training |
|---|---|---|
| `data/rechnen-v1/train` | **512** | — |
| `data/rechnen-v1/val` | 51 | **0** |
| `data/rechnen-v1/heldout` | 51 | **0** |

Val und Held-out überlappen ebenfalls zu 0. Vier Operatoren zu je 128 Aufgaben,
Zahlenraum 1–9999. Jeder Datensatz trägt Aufgabe, Lösungsweg und Antwort
(Beispiel: `Rechne: 2232 + 6240 = ?` → `2232 + 6240 = 8472` → `8472`).

## Die Konfiguration

`configs/train500-rechnen.toml` — **nicht** `configs/rechnen1k.toml`, wie in
`docs/status.md` steht. Der Name in der Doku ist falsch; die Datei hier ist die
gültige.

```
[run]    steps = 1000, seed = 1337, log_every = 50, checkpoint_every = 500
[data]   batch_size = 3, grad_accum = 2, seq_len = 1024, shuffle = true
[optim]  lr = 3e-4 cosine, warmup 50
```

1000 Schritte × 6 Beispiele = 6000 Beispiele = **11,7 Durchläufe** über die 512
Aufgaben.

## Die Baseline vor dem Lauf (gemessen am 25.11.2026)

Checkpoint `models/steps10500/steps10500-step10500.safetensors` (der 73-%-Stand),
Modus **m1**, 40 Antworten, lokal auf der RTX 3060.

| Satz | Antwort richtig | Weg byte-genau | Weg „inhaltlich" |
|---|---|---|---|
| `rechnen-v1/val` | **0 / 40 (0,0 %)** | 0 / 40 (0,0 %) | 8 / 40 (20,0 %) |
| `rechnen-v1/heldout` | **0 / 40 (0,0 %)** | 0 / 40 (0,0 %) | 10 / 40 (25,0 %) |
| `rechnen-v1-para/val` | **0 / 40 (0,0 %)** | 0 / 40 (0,0 %) | 9 / 40 (22,5 %) |
| `rechnen-v1-para/heldout` | **0 / 40 (0,0 %)** | 0 / 40 (0,0 %) | 10 / 40 (25,0 %) |

### Der Wortlaut-Held-out — und ein Befund über den Korpus

Beim Zählen der Formulierungen in den Shards kam heraus, dass **Train und Val
drei von vier Anfangsphrasen teilen**:

| Phrase | in `train` | in `val`/`heldout` |
|---|---|---|
| `Rechne: ` | 128 | 0 |
| `Welches Ergebnis hat ` | 128 | 12–14 |
| `Finde den Wert von ` | 128 | 12 |
| `Wie viel ist ` | 128 | 12 |
| `Berechne ` | **0** | 13–15 |

Die Regel „Paraphrase-Formulierungen nie im Training" war damit nur **schwach**
erfüllt: wer die Aufgabe in „Welches Ergebnis hat …" liest, liest eine
Formulierung, die auch im Training stand.

Deshalb gibt es seit dieser Runde einen zweiten Satz: `data/rechnen-v1-para/val`,
erzeugt aus `rechnen-v1/val` mit `ARITH_REGELN`. Er benutzt vier Formulierungen,
von denen **keine** im Training vorkommt (`Ermittle`, `Wie lautet das Ergebnis
von`, `Bestimme den Wert von`, `Was macht`). Trennprüfung gegen
`rechnen-v1/train` bestanden.

**Damit beantwortet ein Lauf zwei Fragen:**

1. **Bildet Wiederholung die Regel?** → `rechnen-v1/val` (bekannte Wörter,
   ungesehene Zahlen).
2. **Trägt sie über einen neuen Wortlaut?** → `rechnen-v1-para/val` (bekannte
   Zahlen, ungesehene Wörter).

Die Baselines für alle vier Sätze stehen bei 0. Jedes Ergebnis über 0 ist eine
Änderung.


Aufruf:

```powershell
shiro eval --config configs/eval-rechnen-v1-val.toml --answers 40 `
  --answers-mode m1 --backend cuda `
  --checkpoint models/steps10500/steps10500-step10500.safetensors
```

**Damit ist das Erfolgskriterium scharf:** Jede Antwort-EM über 0 % nach dem
Lauf ist ein Signal; 0 % ist ein Gleichstand mit dem Vorzustand, keine
Verbesserung.

**Eine Einschränkung, die dazugehört:** Die Spalte „inhaltlich" zählt, ob die
Referenzantwort als Zahlenfolge im erzeugten Pfad vorkommt. Sie war bis Runde 7
eine Teilstring-Suche über **alle verketteten Ziffern** des Pfades und damit zu
grosszügig: die Antwort `307` traf auch in `1307`, und `12` traf in der Kette
`10257` (aus `10 + 2 - 5 = 7`).

**Korrigiert (Runde 7):** Die Metrik vergleicht jetzt **ganze Zahlen** —
zusammenhängende Ziffernfolgen, die exakt der Antwort entsprechen
(`zahlen_runs` / `pfad_enthaelt_zahl` in `src/main.rs`, mit Grenzfall-Test).

| Satz | „inhaltlich" vor der Korrektur | nach der Korrektur |
|---|---|---|
| `rechnen-v1/heldout`, 40 Antworten | 10 (25,0 %) | **3 (7,5 %)** |

Die Antwort- und Weg-Spalten sind davon **nicht** betroffen — sie vergleichen
Bytes und haben diese Metrik nie benutzt. Für die Bewertung des Auftrags zählt
weiterhin nur **Weg byte-genau**, und der steht bei 0.

## Kosten und Abbruch

1000 Schritte × 1,54 s ≈ **26 min** auf einer A100 ≈ **0,55 $**.

- **Erfolg (Regel gebildet):** Antwort-EM > 0 % auf `rechnen-v1/val` **und**
  Weg-EM (m1, Weg frei) > 0 %. Ziel > 20 %.
- **Erfolg (Wortlaut transferiert):** Antwort-EM > 0 % auf
  `rechnen-v1-para/val`, dessen vier Formulierungen nie im Training standen.
- **Teilerfolg, ausdrücklich zulässig:** Regel auf bekannten Wörtern gebildet,
  aber 0 % auf dem neuen Wortlaut. Dann ist die Regel da und die
  Formulierungsbindung bleibt — das wäre ein neuer, klar benannter Befund und
  **kein** Grund, den Lauf zu wiederholen.
- **Widerlegung:** 0 % auf beiden Sätzen wie `gross16k`, oder die geschützte
  Fähigkeit fällt unter 70 % (alter Heldout).
- **Bei Erfolg:** derselbe Aufbau mit 5000 Schritten; erst dann ist über eine
  Übernahme zu entscheiden.

## Vorbedingungen auf dem Pod (aus der Runde vom 25.11.2026)

1. **Image:** `nvidia/cuda:12.9.1-devel-ubuntu24.04` — das im Projekt erprobte
   (`Dockerfile.runpod`). Ein selbstgewähltes `12.4.1-devel-ubuntu22.04` kam am
   25.11. nicht zum Laufen.
2. **`CUDA_VISIBLE_DEVICES` prüfen.** Auf dem Pod stand der Wert **leer** („[]").
   Für CUDA heißt leer *kein Gerät*, während `nvidia-smi` die Karte weiter
   zeigt. Seit dieser Runde nennt `src/backend.rs` den Wert in der Fehlermeldung.
3. **Binary einmal bauen, nicht je Pod.** Der Build im Pod kostete 16 Minuten;
   das Binary liegt danach unter `target/release/shiro` und gehört auf
   HuggingFace, nicht in den flüchtigen Container.

## Was nach dem Lauf gemessen wird

1. Antwort-EM und Weg-EM im Modus **m1** auf `rechnen-v1/val` und `heldout`.
2. Derselbe Lauf auf dem **Blindtest** als Schutz gegen Memorieren.
3. Der **alte Heldout** als Schutz der bestehenden Fähigkeit (Schwelle 70 %).
4. `scripts/stepbench.py` über die JSONL: Schrittzeit und Startphase, damit die
   Kosten der nächsten Runde belegt sind.

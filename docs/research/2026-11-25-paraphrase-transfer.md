# Paraphrase-Transfer: die Fähigkeit hängt an der Formulierung

Stand 25.11.2026. Der Auftrag verlangt vier Messungen; eine davon — der
Paraphrase-Transfer — war seit Runden **ungemessen**, weil es keine Daten gab.
Diese Runde erzeugt sie und misst.

## Der Aufbau

Derselbe Checkpoint (`models/steps10500/...`), derselbe Datensatz, **dieselben
60 Aufgaben**, Modus **m1** (Denkweg und Antwort frei erzeugt). Der einzige
Unterschied ist der Aufgabentext:

| Satz | Aufgabentext |
|---|---|
| Original | `Rechne: 341 + 512 = ?`, `Welches Ergebnis hat …`, `Finde den Wert von …` |
| Paraphrase | `Was ergibt sich aus …`, `Wie lautet das Ergebnis von …`, `Bestimme den Wert von …` |

Erzeugt mit `examples/paraphrase_gen.rs` aus `data/rechne-100k/val`
(2000 Datensätze, **2000 von 2000** umgeschrieben). Die Trennprüfung gegen
`data/rechne-100k/train` (100 000 Datensätze) bestand: **kein** umgeschriebener
Satz steht im Training.

Auswahl in beiden Läufen identisch: jeder 33. Datensatz des Shards, 60 Stück.

## Die Zahlen

| Satz | Antwort richtig | Weg byte-genau |
|---|---|---|
| Original-Formulierung | **40 / 60 = 66,7 %** | 40 / 60 = 66,7 % |
| Paraphrase | **12 / 60 = 20,0 %** | 10 / 60 = 16,7 % |

**Ein reiner Formulierungswechsel kostet 46,7 Prozentpunkte.** Bei 60 Antworten
liegt die Unsicherheit je Zahl bei rund ±10 Prozentpunkten; der Abstand ist
das Vierfache davon und damit nicht Rauschen.

Der Weg fällt mit der Antwort (66,7 → 16,7 %): Das Modell verliert nicht die
Antwort, es verliert den **Lösungsweg** — und ohne Weg keine Antwort.

## Was das bedeutet

1. **Die 66,7 % sind keine Rechenfähigkeit, sondern eine Formulierungserkennung
   mit angehängter Prozedur.** Wer die Aufgabe anders stellt, bekommt keine
   Rechnung mehr.
2. **Paraphrase ist damit kein Nebenaspekt, sondern ein eigener Hebel.** Die
   Regel des Auftrags („Paraphrase-Formulierungen nie im Training") schützt die
   Messung — sie repariert aber nicht die Fähigkeit. Wer Transfer will, muss
   Formulierungsvielfalt **ins Training** bringen und auf einem **anderen**
   Paraphrase-Satz messen.
3. **Für die Zielgröße 90 % heißt das:** Der Weg dorthin führt nicht über mehr
   Schritte auf derselben Formulierung. Er führt über Daten, in denen dieselbe
   Rechnung in vielen Worten vorkommt.

## Einschränkungen (ehrlich)

- **Ein Checkpoint, ein Seed.** Der Vergleich ist ein A/B auf demselben Modell,
  keine Wiederholung über Stichproben.
- **60 Antworten je Seite.** Die Richtung ist klar, der genaue Abstand nicht.
- **Nur Arithmetik.** Die Regeltabelle deckt die fünf Formulierungen des
  Arithmetik-Generators; andere Familien haben eigene Tabellen.
- **Die Umformulierung ist eine Ersetzung, keine Neudichtung.** Sie ändert den
  Satzbau nicht („Wie lautet das Ergebnis von 341 + 512?" gegen „Welches
  Ergebnis hat 341 + 512?"). Ein noch weiter entfernter Wortlaut würde
  vermutlich noch schlechter abschneiden — das ist eine Hypothese, nicht
  gemessen.

## Reproduktion

```powershell
cargo run --release --example paraphrase_gen -- `
  data/rechne-100k/val data/rechne-100k-para/val data/rechne-100k/train

shiro eval --config configs/eval-rechne-100k-val.toml  --answers 60 `
  --answers-mode m1 --backend cuda --checkpoint models/steps10500/steps10500-step10500.safetensors

shiro eval --config configs/eval-rechne-100k-para.toml --answers 60 `
  --answers-mode m1 --backend cuda --checkpoint models/steps10500/steps10500-step10500.safetensors
```

Rohausgaben: `out/eval-rechnen-v1/rechne100k-val.txt` und `…-para.txt`.

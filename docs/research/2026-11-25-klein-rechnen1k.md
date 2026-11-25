# Der Wiederholungstest in klein: 0 % → 10 %, auch über neuen Wortlaut

Stand 25.11.2026, Runde 12. **Vorprobe**, nicht der registrierte 500M-Lauf.

## Warum klein

Die registrierte Hypothese gilt dem 500M-Modell und kostet 0,55 $. Diese Runde
durfte kein Geld ausgeben, also lief derselbe Aufbau mit einem Viertel der
Parameter (25M) lokal. Das ist eine Vorprobe: sie kann die Hypothese stützen,
aber nicht über einen Checkpoint entscheiden.

## Der Aufbau

| | |
|---|---|
| Daten | `data/rechnen-v1/train` — 512 Aufgaben, vier Operatoren |
| Modell | 25M (`shiro-25m`: d_model 512, 8 Schichten, 8 Köpfe, d_ff 1280) |
| Schritte | 1000, batch 2 × 512, `pack`, `shuffle`, lr 3e-4 cosine, Seed 1337 |
| Dauer | **108 s** lokal auf der RTX 3060 |
| Loss | 5,53 → **0,054** |

Das Modell sieht den Korpus dabei etwa fünfzehnmal.

## Die Messung (40 Antworten je Satz, Modus m1)

| Satz | Antwort | Weg byte-genau | Baseline (500M, ungeübt) |
|---|---|---|---|
| `rechnen-v1/val` (bekannte Wörter, neue Zahlen) | **4 / 40 = 10,0 %** | 3 / 40 = 7,5 % | 0 / 40 |
| `rechnen-v1-para/val` (neue Zahlen **und** neue Wörter) | **5 / 40 = 12,5 %** | 4 / 40 = 10,0 % | 0 / 40 |

**Das ist die erste Zahl über null** in dieser Sitzung, und sie steht auf beiden
Sätzen. Die Aufgaben der Val-Mengen kommen im Training nachweislich nicht vor
(0 Überlappung, geprüft über die Shards). Was hier richtig beantwortet wird, ist
also **nicht** abgerufen, sondern übertragen.

## Was daran bemerkenswert ist

1. **Wiederholung wirkt.** 512 verschiedene Aufgaben, fünfzehnmal gesehen,
   erzeugen eine Fähigkeit, die auf ungesehene Zahlen trägt. Der Dosis-Test mit
   100 000 verschiedenen Aufgaben (dreimal bei 0 %) hatte das nicht gezeigt.
2. **Der Wortlaut ist nicht die Wand.** Auf nie gesehenen Formulierungen ist das
   Ergebnis nicht schlechter (12,5 gegen 10,0 % — der Unterschied ist bei 40
   Antworten Rauschen). Die Paraphrase-Messung am 500M-Modell hatte einen
   Einbruch um 47 Punkte gezeigt; hier bricht nichts ein.
3. **Der Weg kommt mit.** 10 % Weg-Treffer bei 12,5 % Antwort-Treffer heißt:
   die richtige Antwort entsteht meistens über eine richtige Herleitung, nicht
   durch Raten.

## Was es **nicht** heißt

- **10 % sind nicht 90 %.** Der Auftrag verlangt 90 % je Komponente; das ist
  eine Größenordnung entfernt.
- **Ein Checkpoint ist damit nicht entschieden.** Die Vorprobe sagt nichts über
  das 500M-Modell und nichts über die allgemeine Fähigkeit außerhalb dieser
  Aufgabenfamilie.
- **40 Antworten.** Die Unsicherheit je Zahl liegt bei rund ±8 Prozentpunkten.
  Dass beide über null liegen, ist der belastbare Teil.
- **Loss 0,054** ist sehr niedrig; ein Teil davon ist sicher Auswendiglernen der
  512 Trainingsaufgaben. Der übertragene Teil ist die 10-Prozent-Zahl, nicht der
  Loss.

## Was daraus für den nächsten Lauf folgt

Der registrierte 500M-Lauf bleibt sinnvoll, aber seine Erwartung ist jetzt
präziser: **> 0 % ist zu erwarten, nicht mehr.** Wenn 500M und 25M sich bei
dieser Datenmenge nicht unterscheiden, war die Skalierung nicht der Hebel —
dann ist die Datenmenge der nächste Faktor.

Reproduktion:

```powershell
shiro train --config out/klein-rechnen1k.toml --backend cuda
shiro eval --config configs/eval-klein-rechnen1k-val.toml --answers 40 `
  --answers-mode m1 --backend cuda `
  --checkpoint out/klein-rechnen1k/ckpt/klein-rechnen1k-step1000.safetensors
```

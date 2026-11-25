# Fortsetzen ist deterministisch — die Streuung kommt von paralleler Reduktion

Stand 25.11.2026, Runde 11. Alle Zahlen sind gemessen; was nicht gemessen ist,
steht als offen.

## Der Befund in einem Satz

Derselbe Trainingslauf liefert in einem eigenen Prozess **acht Nachkommastellen
gleich**; laufen mehrere Tests gleichzeitig im selben Prozess, weicht er um rund
10⁻⁵ ab. Das ist Gleitkomma-Reihenfolge, kein Fehler im Fortsetzen und keiner im
Optimierer.

## Die Messungen

| Lauf | Wiederholungen | Ergebnis |
|---|---|---|
| 1 Schritt (`out/micro-1step.toml`) | 4 | **identisch** — 5.7173 |
| 10 Schritte, `last_loss` aus der JSONL | 3 | **identisch** — 4.00656319 |
| Fortsetzen aus einem festen Stand, 5 Schritte | 3 | **identisch** — 3.71149373 |

Alle drei Pfade sind für sich deterministisch.

Der Test `real_run_resumes_to_the_same_result` läuft dagegen **im Testprozess**
(`trainer::run_real`, kein Unterprozess), während andere Tests parallel laufen.
Dort hängt die Reihenfolge, in der die Threads ihre Teilsummen abgeben, von der
Auslastung ab — und damit die letzten Bits.

## Mein eigener Fehler dabei

In den Runden 9 und 10 habe ich `RAYON_NUM_THREADS=1` für die **Unterprozess**-
Aufrufe gesetzt. Der Resume-Test geht gar nicht über einen Unterprozess; die
Vorgabe konnte dort nie wirken. Dass die Messung „keine Änderung" ergab, war
deshalb kein Beweis gegen die Threadzahl, sondern gegen meine Messanordnung.
Das steht hier, weil es der Grund war, warum zwei Runden in die falsche Richtung
gingen.

## Was gilt

1. **Das Training ist deterministisch**, solange die Reduktionsreihenfolge
   feststeht: eigener Prozess, gleiche Threadzahl, gleiche Last.
2. **Unter paralleler Last** weicht derselbe Lauf um rund 10⁻⁵ ab.
3. **D-023 muss präzisiert werden.** Bitgenau gilt *innerhalb eines Backends*
   **und** bei fester Reduktionsreihenfolge. Diese zweite Bedingung fehlte.

## Was das für den Auftrag bedeutet

- Die Streuung ist **kein Produktfehler**, den man reparieren müsste.
- Vergleiche zwischen Runden laufen in getrennten Prozessen und sind belastbar.
- Die Messkette braucht `--test-threads=1`, sonst prüft sie die Auslastung des
  Rechners statt den Code. Das ist eine Eigenschaft des Testaufrufs, keine
  Änderung am Produkt.
- Ein Loss-Unterschied unter 10⁻⁴ bleibt trotzdem kein Befund — die Schwelle
  gilt weiter, jetzt mit bekannter Ursache.

## Was geprüft und ausgeschlossen ist

- `grads_device` (`src/model/lm.rs`) läuft das Modell in **fester** Reihenfolge
  ab und holt je Parameter den Gradienten über `ParamId` — keine
  `HashMap`-Iteration im Rechenpfad.
- `uniform_vec` teilt die Gewichte deterministisch in Blöcke.
- GPU gegen CPU ändert nichts; Einzelschritt und Zehnerschritt sind je für sich
  reproduzierbar.

## Offen

Ob die Reduktionen selbst deterministisch gemacht werden können (feste
Baumordnung statt Werkdiebstahl) — das wäre eine Änderung an Burn/CubeCL, nicht
an Shiro, und ist für den Loop nicht nötig, solange Prozesse getrennt laufen.

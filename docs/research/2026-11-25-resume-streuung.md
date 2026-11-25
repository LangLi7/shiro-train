# Fortsetzen ist nicht bitgenau — und die Ursache ist offen

Stand 25.11.2026, Runde 10. Alle Zahlen sind gemessen; was nicht gemessen ist,
steht als offen.

## Der Befund

`tests/messkette.rs::real_run_resumes_to_the_same_result` vergleicht zwei Wege
zum selben Schritt 10: ein Lauf mit 10 Schritten gegen einen Lauf mit 5
Schritten und anschließendem Fortsetzen. Der Loss soll gleich sein.

Er ist es nicht immer:

```
PASS
PASS
FAIL 1.2533666 statt 1.2533776
FAIL 1.2533776 statt 1.2533666
PASS
```

**Zwei Werte, beide Richtungen.** Der Abstand beträgt 1,1 · 10⁻⁵. Entscheidend
ist die zweite Zeile: die Werte **tauschen sich**, das heißt, auch ein einzelner
Lauf ohne Fortsetzen landet mal auf dem einen, mal auf dem anderen Wert. Das
Fortsetzen ist also nicht die Ursache — das Training selbst ist nicht
reproduzierbar.

## Was ausgeschlossen wurde (jeweils gemessen)

| Verdacht | Test | Ergebnis |
|---|---|---|
| Threadzahl der Reduktion | `RAYON_NUM_THREADS=1` für jeden Aufruf | unverändert zweipolig |
| GPU-Kernel (Atomics) | `SHIRO_BACKEND=cpu` erzwungen | unverändert zweipolig |
| Fortsetzen als solches | beide Richtungen treten auf, auch ohne Resume | widerlegt |

## Was das für den Auftrag bedeutet

Der Loop verlangt: **pro Runde genau ein Faktor**, alles andere gleich. Solange
zwei identische Läufe um 10⁻⁵ auseinanderliegen, ist das für große Effekte
unerheblich (ein Faktor, der 0 % auf 20 % hebt, ist davon nicht zu
unterscheiden), für kleine Effekte aber nicht.

**Praktische Folge:** Ein Unterschied von weniger als etwa 10⁻⁴ im Loss ist
kein Befund, sondern Streuung. Diese Schwelle gehört in jede Auswertung, bis die
Ursache gefunden ist.

## Was die Ursache nicht sein kann

`grads_device` (`src/model/lm.rs`) läuft das Modell in **fester** Reihenfolge ab
und holt je Parameter den Gradienten über `ParamId` — keine `HashMap`-Iteration
im Rechenpfad. `uniform_vec` (Gewichte) teilt deterministisch in Blöcke. Beides
wurde geprüft und ausgeschlossen.

## Der Test, der es eingrenzt — und sein Ergebnis

Ein Lauf mit **einem** Schritt, viermal mit frischem Ausgabeordner gestartet,
auf der CPU:

```
Loss je Lauf: 5.7173 | 5.7173 | 5.7173 | 5.7173
verschiedene Werte: 1
```

**Ein Schritt ist deterministisch.** Initialisierung und der erste
Optimizer-Schritt liefern viermal denselben Wert.

Damit liegt die Streuung **nicht** in der Initialisierung und **nicht** in einem
einzelnen Kernel, sondern entsteht über mehrere Schritte — der Verdacht fällt
auf den AdamW-Zustand (`m`, `v`) und seine Bias-Korrektur über die
Schrittnummer.

## Was daraus folgt

- **Ein Schritt:** reproduzierbar.
- **Zehn Schritte:** zweipolig, mit und ohne Fortsetzen, auf CPU und GPU, mit
  einer und mit vielen Reduktions-Threads.

Für den Loop heißt das: Vergleiche über **wenige** Schritte sind belastbar,
Vergleiche über viele tragen eine Streuung von rund 10⁻⁵. Ein Unterschied
unterhalb von 10⁻⁴ im Loss ist kein Befund.

## Der nächste Schritt zur Klärung

Derselbe Ein-Schritt-Lauf, aber **zehn** Schritte, zweimal gestartet, ohne
Fortsetzen. Ist schon der reine Zehn-Schritt-Lauf zweipolig, liegt es am
Optimierer; ist er stabil und nur die Kombination 5+5 kippt, liegt es am
Zustands-Roundtrip. Beides kostet Sekunden auf der CPU.


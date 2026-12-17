# 10 — Edit-Kopf und Training: was das neue Paper trägt und was nicht

**Status:** Notiz vom 21.11.2026. Anlass: Nutzervorschlag „ein weiterer Layer nur für
Weight-Edit" plus die Frage, ob man das trainieren kann.
**Verhältnis zu `08`/`09`:** Ergänzung und an einer Stelle Korrektur. `08` fragt, *ob*
ein trainierter Editor sinnvoll ist; `09` hält fest, *wie* er aussähe. Diese Notiz
bringt ein fünf Tage neueres Paper ein, prüft seine Bauform gegen den Code und
begründet eine Reihenfolge, die mit einer Messung beginnt statt mit einem Layer.

---

## 1. Der Vorschlag, präzisiert

Wörtlich: *„ein weitere layer nutzt nur für das hier: was wäre wenn man das model
erlaubt als daten sich selbst zu weight editen also optimieren? also ein kopie von
seinem eigenen models weigh edit self und die passende tools mitgeben könnte? als
nächstes training weight edit? also das es lernt sich selbst zu optimieren zu
können."*

Drei Behauptungen stecken darin, und sie sind **nicht** gleich gut belegt:

| # | Behauptung | Trägt sie? |
|---|---|---|
| 1 | Ein Modell kann seine eigenen Gewichte gezielt editieren | **ja**, für 27B belegt (§ 2) |
| 2 | Dafür braucht es einen eigenen Layer | **nein** — das Paper benutzt keinen (§ 3) |
| 3 | Man kann das trainieren, auch klein | **offen** — und die Vorbedingung fehlt (§ 5) |

Der Vorschlag ist damit richtig gedacht und an einer Stelle falsch gebaut: nicht der
Layer ist das Neue am Paper, sondern die **Werkzeugschleife**.

---

## 2. Was das Paper zeigt

Fan et al. (2026), *Language Models Can Rewrite Their Own Weights*, arXiv:2611.21885v2,
16./18.11.2026 — also **fünf Tage nach** `08`/`09`. Elf Autoren, UIUC/CMU/Rutgers/
Princeton/Stanford/Yale.

Ein 27B-Modell bekommt seine eigenen Gewichte, seine benoteten Antworten und die
Möglichkeit, sich selbst laufen zu lassen. Es diagnostiziert seinen Fehler und
schreibt die Gewichte um — **ohne Gradienten und ohne Training**.

| Befund | Zahl |
|---|---|
| Eigener Edit, Probleme nie gesehen | **+6,6 Punkte** (490 Probleme × 8 Antworten, paariger Test vorab festgelegt) |
| Acht aufeinanderfolgende Sessions | Genauigkeit **steigt nur**; fünf von acht ziehen ihren Edit zurück |
| Reparatur einer beschädigten Kopie | > 80 % der Originalgenauigkeit, ohne die Originalgewichte zu lesen |
| Übertragung auf Bildaufgaben | 83 % der Basisgenauigkeit; ScreenSpot-v2 von 0 % auf 89 % |
| **Skala** | 2B macht **keinen** Edit; 4B und 9B **brechen sich selbst**; nur **27B** verbessert und repariert sich |

Der letzte Punkt ist der wichtigste und der, den die Diskussion bisher auslässt: Das
Paper ist **kein** Beleg dafür, dass ein kleines Modell das kann. Es ist der Beleg
dafür, dass die Fähigkeit **mit der Größe entsteht**. Shiro micro hat 4.656.640
Parameter — Faktor **rund 5 800** unter 27B, und unter dem 2B-Modell, das laut Paper
nicht einmal seine Gewichte als veränderbar behandelt.

---

## 3. Was das Paper **nicht** tut: es benutzt keinen Layer

Das ist der Punkt, an dem der Vorschlag und das Paper auseinandergehen. Die
„Editiersprache" ist **Python-Code in einer Session**, nicht ein Tensor-Ausgang:

| Baustein | Wie es im Paper aussieht |
|---|---|
| Werkzeug | Python-Session, die die Tensoren der Gewichte lesen und ersetzen kann |
| Aktion je Turn | ein kurzes Rationale plus **eine** Aktion: Code, `generate` (paired test), `read` (Hidden States) |
| Budget | **20** Forward-Passes, **200** Code-Läufe je Session |
| Der eigentliche Edit | Helper `W − α · u uᵀ W` — schwächt, was `W` entlang einer Einheitsrichtung `u` schreibt |
| `u` kommt aus | **gemessenen Hidden-State-Differenzen** zwischen richtig und falsch |
| Verboten | Gradienten, Optimizer, Laden eines Modells, Netzwerk, Prozessstart; Edits an Embedding, letzter Norm und Ausgabe-Layer; reine Tensor-Reskalierung |

Das Modell **versteht** also, was ein Hidden State ist, **schreibt** Python und
**begründet** seine Diagnose in Worten. Genau das kann ein 4,66-Millionen-Parameter-
Byte-Modell mit 512 B Kontext nicht: Es hat keine Sprachfähigkeit, in der eine solche
Diagnose formulierbar wäre.

**Daraus folgt die einzige ehrliche Fassung des Vorschlags:** Für Shiro ist ein
**Tensor-Kopf** nicht die Nachbildung des Papers, sondern eine **andere Erfindung** —
die einzige Bauform, die ohne Sprachfähigkeit überhaupt einen Edit ausdrücken kann
(`08` § 4 b/c, `09` § 4). Das ist legitim, aber es ist nicht „das Paper auf Shiro
übertragen", und es erbt keine seiner Belege.

---

## 4. Was von der Bauform im Projekt schon steht

| Baustein | Stand | Beleg |
|---|---|---|
| Gewichte lesen/schreiben | **vorhanden** | `safetensors::read_f32` (`src/model/safetensors.rs:169`), `write_f32` (`:123`) |
| Messung auf festem Satz | **vorhanden** | `measure_answers` (`src/agent.rs:1561`), `reference_set` (`:1483`) |
| Fehler klassifizieren | **vorhanden** | `classify` (`src/agent.rs:647`), 12 Klassen |
| Annahme/Veto | **vorhanden** | `passes` (`:242`), Typeneinbruch-Veto (`:5682`) |
| **Edit anwenden** | **fehlt** | kein `weights edit` im CLI |
| **Rauschkurve als Befehl** | **fehlt** | `weights perturb`/`blend` aus `08` § 6 sind nicht gebaut |
| **Hidden States** | **fehlen** | `forward` gibt nur Logits zurück (`src/model/lm.rs:254`) |

Die letzte Zeile ist der eigentliche Engpass: Ohne Hidden States gibt es keine
Richtung `u`, und ohne `u` ist jeder Edit Rauschen — also genau die Messung, die `08`
§ 3 schon gemacht hat und die **nichts** über gerichtete Edits sagt (`09` § 3).

---

## 5. Der Gegenstand fehlt — und das ist der harte Befund

Ein Edit entfernt laut Paper „ein Hindernis, das eine Fähigkeit verdeckt — er fügt
keine Fähigkeit hinzu, die das Modell nicht hat". Ein Reparatur-Edit braucht also
einen **Defekt**, der etwas blockiert.

`08` § 5 hat diesen Kandidaten benannt (Repetitionskollaps) und seine Schwäche gleich
mitgeliefert: Er tritt **off-distribution** auf. Die aktuelle Fehlerverteilung aus
`registry/experiments.jsonl` (Zeile mit `exact_match` 0,910) bestätigt das:

| Klasse | Anzahl |
|---|---|
| `wrong_parameter` | **52** |
| `wrong_question_type` | 18 |
| `place_value_error` | 9 |
| `arithmetic_error` | 8 |
| `missing_stop` | 7 |
| `premature_stop` | 3 |

Der dominante Fehler ist **`wrong_parameter`** — das Modell gibt ein Nachbarglied der
Folge aus. Das ist ein **Inhaltsfehler**, kein blockierter Kanal: Es fehlt die
Regel, es ist nicht verdeckt. `missing_stop`, der Kandidat aus `08` § 5, liegt bei 7.

**Damit hat ein Reparatur-Edit bei Shiro heute keinen Gegenstand.** Wer trotzdem
editiert, editiert entweder Rauschen oder eine Fehlerklasse, für die das Verfahren
nicht gedacht ist.

---

## 6. Die Gabelung, die der Vorschlag übersieht

Die Claude-Antwort schlägt als Spielzeug-Experiment vor: „aus 4 Beispielen einer neuen
Regel ein Low-Rank-Delta erzeugen, Genauigkeit auf unbekannten Instanzen derselben
Regel verbessern". Das ist **nicht** das Paper. Es sind zwei verschiedene Ziele:

| | **Reparatur** (Paper) | **Anpassung** (Claude-Vorschlag) |
|---|---|---|
| Ausgangslage | Fähigkeit ist da, aber blockiert | Fähigkeit fehlt, Regel ist neu |
| Beispiel | beschädigter Gewichtsblock, Repetitionskollaps | neue Folge-Regel aus 4 Beispielen |
| Signal | Modell **kann** es vorher, nachher wieder | Modell kann es vorher **nicht** |
| Literatur | Fan et al. 2026 | MAML, SEAL, gelernte Optimierer |
| Beleg bei klein | **nein** (2B/4B/9B scheitern) | **offen** — nicht widerlegt, aber nicht gezeigt |

Die beiden brauchen verschiedene Trainingssignale und verschiedene Prüfer. Wer sie
vermischt, baut ein Experiment, das keins von beiden beantwortet. **Das ist die eine
Entscheidung, die vor dem Plan fallen muss.**

---

## 7. Der Plan im Loop-Format

### 7.1 Hypothese

> **H1:** Ein gerichteter Rang-1-Edit (`W ← W − α · u uᵀ W`, `u` aus der
> Hidden-State-Differenz „falsch minus richtig") verändert die Trefferquote auf einem
> **disjunkten** Panel um mehr als die doppelte Streuung des Panels.

H1 ist die Vorbedingung von allem anderen. Ist H1 falsch, gibt es kein Signal, und
jeder trainierte Kopf würde dieselbe Null suchen — nur teurer (`09` § 6).

**Was H1 ausdrücklich nicht behauptet:** dass der Edit *hilft*. H1 behauptet nur, dass
er **sichtbar** ist. Ein sichtbarer Edit, der schadet, ist ein genauso gutes Ergebnis
wie einer, der hilft — beides beweist, dass die Richtung trägt.

### 7.2 Aufbau (E1, kein Training)

1. **Zustand wählen:** ein eingefrorener Checkpoint, dessen Fehlerverteilung bekannt
   ist. Vorschlag: `seq-step000400` (die Zahl aus `agentic-loop.md` § 1), nicht der
   25M-Stand aus `08` § 3 — der lag nur in einer Arbeitskopie (`09` § 3).
2. **Panel teilen, dreifach:** Trainings-Panel (für `u`), Annahme-Panel A, Kontroll-
   Panel B. Disjunkt, je 480 Datensätze, Versatz wie R2 in
   [`../autonomer-loop-plan.md`](../autonomer-loop-plan.md) § 1.
3. **Hidden States erheben:** für jedes Panel-Element den Zustand am Ausgang jeder
   MLP- (`w_down`) und Attention-Matrix (`wo`) mitschreiben. Dafür muss `forward`
   einen zweiten Rückgabewert bekommen oder ein `forward_states` daneben treten — der
   einzige echte Code-Eingriff dieser Stufe.
4. **Richtung bauen:** `u_s` = normierte Differenz der Mittelwerte (falsch − richtig)
   je Schicht `s`. Keine Gradienten, keine Optimierung — nur Mittelwerte.
5. **Edit anwenden und messen:** Gitter über Schicht `s` (6 bei micro, 12 bei S) ×
   `α` (log, z. B. 1e-3 … 1). Je Zelle ein Edit, ein `measure_answers` auf Panel A
   **und** B. Zusätzlich die Kontrolle: dieselbe Norm, **zufällige** Richtung.

### 7.3 Messbatterie

| Größe | Werkzeug | Was sie entscheidet |
|---|---|---|
| Trefferquote byte-genau | `measure_answers` | trägt der Edit? |
| Verlust teacher-forced | `measure_loss` | bewegt er die Verteilung? |
| Antwortform (`form_kaputt`) | `summarize` | zerbricht die Form? (R5) |
| Fehlerverteilung vor/nach | `classify` | verschiebt er die Klassen oder nur die Quote? |
| Streuung des Panels | Panel A zweimal | der Boden, gegen den gemessen wird (R3) |

Die letzte Zeile ist Pflicht und nicht optional: Ohne sie ist ein Unterschied von
zwei Punkten nicht von Panel-Rauschen zu trennen (exp-014, `09` § 5 Punkt 4).

### 7.4 Abbruchkriterium

**STOP nach E1, wenn** auf **beiden** Panels kein `(s, α)` die Trefferquote um mehr als
**2 · SE** gegenüber dem unveränderten Stand bewegt **und** die Zufallsrichtung
dieselbe Wirkung hat. Dann ist die Richtung wirkungslos, die Idee ist bei 4,66 M
erledigt, und die Kosten waren Tage statt Wochen.

**WEITER nach E2, wenn** E1 ein Fenster zeigt: mindestens eine Zelle mit Wirkung
> 2 · SE auf beiden Panels und Zufallsrichtung klar darunter.

**E2 (kein Training):** Suche über `u`-Varianten (pro Klasse statt global, mehrere
Schichten kombiniert) mit festem Budget. Abbruch, wenn die Suche in 200 gemessenen
Edits nichts findet, was E1 übertrifft — dann hat ein trainierter Kopf nichts zu
lernen (`09` § 6).

**E3 (Training, der Layer):** erst wenn E1 **und** E2 positiv sind. Dann, und nur
dann, ist die Frage „Kopf trainieren" überhaupt sinnvoll gestellt.

### 7.5 Regeln, die gelten

Aus [`../autonomer-loop-plan.md`](../autonomer-loop-plan.md) § 1 unverändert:
**R1** eine geänderte Größe je Runde; **R2** beide Panels, Annahme nur bei
Einstimmigkeit; **R3** Determinismus-Probe; **R6** keine Kriterienverschiebung;
**R8** ein Hebel, der nichts ändert, wird gelöscht.

Zusätzlich, weil es ein neues Werkzeug ist:

- **R13 (neu):** Jede Edit-Messung nennt die **Norm** des Edits (`‖ΔW‖/‖W‖`), sonst ist
  sie nicht mit der Rauschkurve aus `08` § 3 vergleichbar.
- **R14 (neu):** Jede Edit-Messung läuft gegen eine **Zufallsrichtung gleicher Norm**.
  Ohne diese Kontrolle ist „der Edit wirkt" nicht von „jede Störung dieser Größe wirkt"
  zu trennen.

### 7.6 Was in Rust gebaut würde

| Befehl | Zweck | Aufwand |
|---|---|---|
| `shiro weights edit --spec <json> --out <ckpt>` | Liste `(Tensor, Index, Delta)` oder `(Tensor, u, α)` anwenden — macht den Editor austauschbar und den Prüfer ohne Training testbar | **klein**: `safetensors` lesen/schreiben existiert, keine neue Abhängigkeit |
| `shiro weights perturb --eps <f> --seed <n>` | die Kurve aus `08` § 3 als Befehl, damit sie reproduzierbar wird | klein |
| `shiro states --checkpoint <pfad> --split <dir> --out <pfad>` | Hidden States je Schicht schreiben; Voraussetzung für `u` | **mittel** — `forward` muss sie liefern |
| `shiro weights sweep --spec <json> --panels a,b` | das Gitter aus § 7.2, ein Prozess, eine Tabelle | mittel |

`weights edit` zuerst: Es ist die Schnittstelle, an der später der Kopf hängt — und
es macht E1 ohne jedes Modelltraining möglich.

---

## 8. Was ich als Entscheidung festhalten würde

Die Kennungen sind **Vorschläge**, keine vergebenen Nummern: Register bei **D-075**,
`D-076` ist in `09` § 8 bereits vorgeschlagen; im RSI-Strang sind `O-R1`…`O-R10`
belegt, `O-R11`… frei. Nächste Experimentnummer: **exp-027**.

| Kennung (vorgeschlagen) | Aussage |
|---|---|
| **O-R11** | Das Paper 2611.21885 benutzt **keinen** Edit-Layer, sondern eine Python-Session mit Rang-1-Helper. Ein Tensor-Kopf ist eine andere Erfindung und erbt keine Belege. |
| **O-R12** | Die Fähigkeit entsteht laut Paper **mit der Größe** (2B kein Edit, 4B/9B brechen sich, 27B geht). Bei 4,66 M ist sie nicht zu unterstellen. |
| **O-R13** | Es gibt **keinen Reparatur-Gegenstand**: dominant ist `wrong_parameter` (52), nicht eine Blockade. `missing_stop` liegt bei 7 und tritt off-distribution auf. |
| **O-R14** | Reparatur und Few-Shot-Anpassung sind zwei Experimente mit zwei Prüfern; sie dürfen nicht vermischt werden. |
| **O-R15** | Hidden States sind nicht exponiert (`forward` gibt nur Logits); ohne sie gibt es keine gerichtete Richtung `u`. |

Die ehrliche Kurzfassung für die Projektakte: **Der Vorschlag trifft die richtige
Stelle, aber er will mit dem teuersten Werkzeug auf ein Ziel schießen, dessen
Vorbedingung niemand gemessen hat.** E1 kostet Tage und entscheidet dasselbe wie ein
Trainingslauf — und es entscheidet es **gegen** die Idee, wenn die Idee nicht trägt.

---

## 9. Die eine Frage

Vor dem Plan steht eine Entscheidung, die ihn verändert:

> **Soll der Edit reparieren (Paper) oder anpassen (Claude-Vorschlag)?**

- **Reparatur** heißt: erst einen Defekt finden, der etwas blockiert. Heute gibt es
  keinen (O-R13) — der Weg führt über `missing_stop` off-distribution, also über einen
  neuen Eingabepfad, nicht über Gewichte.
- **Anpassung** heißt: eine neue Regel aus wenigen Beispielen. Das ist die
  Few-Shot-Achse, hat mit dem Paper nur den Namen gemeinsam und braucht einen
  anderen Prüfer (Generalisierung auf neue Instanzen derselben Regel).

Beides ist baubar. Aber nur eines davon ist der nächste Schritt, und die Wahl
entscheidet, ob E1 auf `u` aus Fehlern oder auf `u` aus Regelbeispielen zielt.

---

## 10. Quellen

- Fan, J., He, N., Yang, C., Mao, A., Zhu, X., Cheng, C., Liang, K., Shen, S., Li, Z.,
  Guo, R., & Liu, G. (2026). *Language Models Can Rewrite Their Own Weights.*
  arXiv:2611.21885v2, 18.11.2026 — https://arxiv.org/abs/2611.21885
  (HTML: https://arxiv.org/html/2611.21885v2)
- Takehi, R., Teoh, J., Zhang, A., & Khattab, O. (2026). *Sparks of Weight-Space
  Programming.* MIT CSAIL, 02.11.2026 — Blog, nicht peer-reviewed
  (Rezeption und Kritik in `08` § 2).
- Andrychowicz, M. et al. (2016). *Learning to learn by gradient descent by gradient
  descent.* arXiv:1606.04474.
- Projektintern: `08` § 3 (Rauschkurve), § 4 (Bauformen), § 6 (Rust-Plan);
  `09` § 3 (Rauschen ≠ Edit), § 5 (Prüfer), § 6 (Reihenfolge E1/E2/E3), § 8
  (D-076-Vorschlag); `06` (Self-Optimizer); exp-014 (Panel-Reproduzierbarkeit);
  `registry/experiments.jsonl` (Fehlerverteilung);
  `src/agent.rs:647` (classify), `:1561` (measure_answers), `:1483` (reference_set),
  `:5682` (Veto); `src/model/safetensors.rs:123`, `:169`;
  `src/model/lm.rs:254` (forward, nur Logits).

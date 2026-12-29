# Referenzmessung

Wie die App misst, ob ihr Verfahren **belastbar** ist. Seit 0.12 heißt belastbar: Trefferquote
ab 80 %, untere Grenze des 95-%-Intervalls ab 75 % und Abdeckung ab 70 % an der Hauptmessung;
ab 75 % Trefferquote gilt ein Verfahren als **vorläufig**, darunter als **Vorschau** (bis 0.11:
Makro-F1 mit unterer Grenze ab 0,50). Die Regeln gelten für jede Messung. Jeder Messplan ist vor der Messung
festgelegt und committet worden, damit nichts nachträglich passend gemacht wird. Alle Ergebnisse
bleiben stehen, auch die schlechten.

**Was sich hier nicht nachprüfen lässt:** Der Quelltext ist seit Fassung 0.14.1 öffentlich, ohne die
Entwicklungsgeschichte davor. Die Commits, die zeigen, dass die Messpläne bis dahin vor den Messungen
feststanden, sind deshalb hier nicht zu sehen. Wiederholen lassen sich die Messungen: Datensätze,
Prüfsummen, Startwerte und Werkzeuge stehen unten und in [ENTWICKELN.md](ENTWICKELN.md).

**Kurz:** Anlauf 1 (GermEval 2017) und Anlauf 2 (PotTS, Bewertung der Fassung) haben die Schwelle
verfehlt. Beide Datensätze zählen Dinge als Wertung, die die App bewusst nicht zählt. Anlauf 3
misst deshalb an PotTS so, wie die Fachleute Meinungen markiert haben, und mit einer Anleitung,
die nur an Lerndaten verbessert wurde. Er erreicht die damalige Schwelle: Makro-F1 0,61 (95 %:
0,55–0,66), bei einer Trefferquote von nur 58 %. Daraufhin hat die App einen strengeren Standard
bekommen und ein Sorgfaltsverfahren mit zwei starken Modellen gemessen (ganz unten): 79 %
(95 %: 72,9–84,0 %) bei 89 % Abdeckung, knapp unter dem Standard. Seit 0.12 nutzt die App dieses
Verfahren und kennzeichnet seine Analysen als „vorläufig“; Qwen3 4B und die übrigen früheren
Modelle gelten als Vorschau.

## Regeln für jede Messung

- Bewertet wird wie in der App: dieselbe Anleitung, dieselbe Grammatik, dieselbe Auswertung mit
  Belegprüfung, bis zu 256 Abschnitte je Anfrage. Fehler zählen als „nicht beurteilbar“.
- Verwendet werden nur Texte, die die App als genau einen Abschnitt liest und die das Modell
  bekommt. Doppelte Texte zählen einmal, widersprüchlich bewertete fallen weg.
- Je Klasse (positiv, neutral, negativ) werden 100 Texte zufällig mit dem festen Startwert 2017
  gezogen.
- Gütemaß: Makro-F1 über die drei Klassen des Datensatzes mit 95-%-Intervall aus 2000
  Bootstrap-Stichproben. Sagt das Modell „gemischt“ oder „nicht beurteilbar“, ist das ein Fehler
  bei der richtigen Klasse.
- **Belastbar** ist das Modell, wenn die Hauptmessung mindestens 30 Texte umfasst und die untere
  Grenze des Makro-F1 mindestens **0,50** beträgt. Die Schwelle wird nicht gesenkt, eine
  Stichprobe nicht nachträglich verändert.
- Jede Messung steht mit Datensatz, Urhebern, Lizenz und Ergebnis in der App und in jedem
  Bericht, auch die, die nicht entscheidet.
- Ändern sich Modell, Anleitung oder Grammatik, werden alle Messungen an denselben Stichproben
  wiederholt.
- Ins Repository kommen keine Texte der Datensätze, nur die Ergebnisse in `kern/daten/referenz/`
  mit den Prüfsummen der verwendeten Dateien. Werkzeug: `kern/examples/referenz_messen.rs`.

## GermEval 2017 (seit 0.7)

Tweets und Beiträge über die Deutsche Bahn (Wojatzki u. a. 2017, CC BY 4.0). Ergebnis mit
Qwen3 4B: Makro-F1 0,55 (95 %: 0,49–0,60), knapp unter der Schwelle.

**Warum diese Messung nicht mehr entscheidet.** Der Datensatz fragt, wie ein Text zur Deutschen
Bahn steht. In der Praxis zählen dabei auch sachliche Meldungen als positiv, etwa eine über einen
WLAN-Test in der S-Bahn. Die App zählt nur ausdrückliche Wertungen mit Gegenstand und
wörtlichem Beleg. Von den 100 positiven Texten hat das Modell 51 neutral genannt. Die Messung
prüft also zum großen Teil etwas anderes als die App.

**Offen gesagt:** Diese Abweichung ist erst bei der Fehlersuche nach dem Ergebnis aufgefallen.
Deshalb ist der Plan für PotTS unten vor der Messung festgelegt, und GermEval bleibt als zweite
Messung in App und Bericht sichtbar.

## PotTS (Messplan, festgelegt am 20.12.2026 vor der Messung)

**Warum PotTS.** Im Potsdam Twitter Sentiment Corpus (Sidarenka 2016) haben zwei geschulte
Fachleute Meinungen markiert. Eine Meinung ist dort „die kleinste Einheit, in der Gegenstand und
wertender Ausdruck zusammen vorkommen“. Das entspricht dem, was die App bewertet: Gegenstand plus
wörtlicher Beleg. Übereinstimmung der Fachleute nach Abstimmung: κ 0,65 für Meinungen, 0,59 für
ihre Richtung.

- **Daten:** die Fassung auf Hugging Face, `Alienmaster/PotTS`, Stand
  `3ca0b711a41a7b0ab0ea895a81f2442119845913`, Lizenz MIT. Verwendet werden die Entwicklungs- und
  Testdaten (`dev/7.*`, `test/8.*`, `test/9.*`, zusammen 2289 Tweets). Die Lerndaten (`train/`)
  bleiben für eine spätere Arbeit an der Anleitung.
- **Bewertung:** so, wie der Datensatz sie angibt (positiv, neutral, negativ). Tweets mit beiden
  Richtungen hat die Fassung bereits entfernt. Positiv oder negativ ist ein Tweet dort auch, wenn
  nur wertende Wörter oder Emoticons markiert sind, ohne Gegenstand (513 positive und 146 negative
  der 2289). Es wird nichts neu bewertet und nichts ausgesondert.
- **Auswahl:** nach den Regeln oben. Verfügbar sind 425 positive, 317 neutrale und 186 negative
  Tweets; gezogen werden je 100.
- **Entscheidung:** PotTS wird die **Hauptmessung**. Liegt die untere Grenze des Makro-F1 bei
  mindestens 0,50, ist das Modell belastbar; sonst bleibt jede Analyse eine Vorschau. GermEval
  bleibt als zweite Messung sichtbar.
- **Wenn die Schwelle verfehlt wird:** Erlaubt sind nur eine verbesserte Anleitung, erarbeitet
  allein an den Lerndaten von PotTS und GermEval und danach an beiden festen Stichproben neu
  gemessen, oder ein größeres Modell mit demselben Ablauf.

### Ergebnis (20.12.2026)

Gemessen mit Qwen3 4B, Anleitung in Fassung 2, beide an je 300 Texten:

| Messung | Makro-F1 (95 %) | Übereinstimmung (95 %) | F1 positiv / neutral / negativ | positive erkannt |
|---|---|---|---|---|
| PotTS (Hauptmessung) | **0,48 (0,42–0,54)** | 48 % (42–54 %) | 0,34 / 0,46 / 0,64 | 24 von 100 |
| GermEval 2017 (Vergleich) | 0,55 (0,49–0,60) | 54 % (49–60 %) | 0,47 / 0,53 / 0,65 | 36 von 100 |

Die untere Grenze an PotTS liegt bei 0,42, die Schwelle 0,50 ist klar verfehlt. Das Modell ist
damit **nicht belastbar**; jede Analyse bleibt eine Vorschau. Der bessere Datensatz hat die Güte
also nicht „gerettet“, sondern bestätigt, dass das Modell selbst zu schwach ist. Die beiden
Ergebnisse unterscheiden sich nicht sicher, ihre Intervalle überschneiden sich weit.

**Beobachtung, die der Plan nicht vorhergesagt hat:** An beiden Datensätzen übersieht das Modell
vor allem Lob. Von 100 positiven Tweets nannte es 54 neutral; von 100 neutralen nannte es 27
negativ. Das ist der Ansatzpunkt für den nächsten Schritt nach Plan: eine Anleitung, die an den
Lerndaten erarbeitet und dann an beiden festen Stichproben neu gemessen wird.

### Fehlersuche an den Lerndaten (20.12.2026, nicht an den festen Stichproben)

Gemessen an je 50 Tweets je Klasse aus `train/`, mit derselben Anleitung. Die Fassung von PotTS
leitet die Bewertung eines Tweets aus **jeder** Markierung ab, auch aus einem einzelnen wertenden
Wort oder Emoticon ohne Gegenstand, und aus „subjektiven Tatsachen“. So gelten eine Bemerkung über
ein gelesenes Buch mit Smiley und eine Meldung über die Papstwahl als positiv. Aufgeteilt nach dem, was die Fachleute markiert haben:

| Bewertung im Datensatz | markiert ist | vom Modell richtig |
|---|---|---|
| positiv | eine Meinung mit Gegenstand | 11 von 21 |
| positiv | nur ein wertendes Wort oder Emoticon | 4 von 29 |
| negativ | eine Meinung mit Gegenstand | 25 von 31 |
| negativ | nur ein wertendes Wort oder Emoticon | 12 von 19 |
| neutral | nichts | 30 von 50 |

Der größte Teil der übersehenen positiven Tweets hat also gar keine Wertung im Sinn der App. Das
Modell ist trotzdem nicht stark: Auch Lob mit Gegenstand erkennt es nur etwa zur Hälfte, und in
gut jedem dritten Tweet ohne Markierung findet es eine Wertung. Diese Zahlen stammen aus einer
kleinen Stichprobe der Lerndaten und dienen nur der Fehlersuche.

## Anlauf 3: PotTS (Meinungen), Messplan festgelegt am 20.12.2026 vor der Messung

**Warum.** Die Fehlersuche oben zeigt, dass die Bewertung der PotTS-Fassung zum großen Teil aus
einzelnen wertenden Wörtern und Emoticons stammt. Die Fachleute haben aber auch markiert, wo eine
Meinung mit Gegenstand steht. Genau das bewertet die App. Diese Markierungen sind von Anfang an
im Datensatz; neu ist nur, dass die Messung sie verwendet.

- **Bewertung aus den Markierungen** (`meinung` in `kern/examples/referenz_messen.rs`):
  - positiv: mindestens eine Meinung markiert, alle positiv;
  - negativ: mindestens eine Meinung markiert, alle negativ;
  - neutral: gar nichts markiert, weder Meinung noch wertendes Wort;
  - weg fallen Tweets mit nur wertenden Wörtern oder Emoticons, mit Vergleichen oder mit beiden
    Richtungen.
- **Daten:** dieselben Entwicklungs- und Testdateien wie in Anlauf 2. Verfügbar sind nach den
  Regeln oben 197 positive, 317 neutrale und 121 negative Tweets; gezogen werden je 100 mit
  Startwert 2017.
- **Anleitung:** Sie wird nur an den Lerndaten verbessert (`train/` von PotTS mit derselben
  Ableitung, je 50 je Klasse; GermEval-Lerndaten zur Kontrolle). Ob eine neue Fassung die alte
  ersetzt, entscheidet allein das Ergebnis an den Lerndaten. Erst danach wird einmal an den festen
  Stichproben gemessen, an allen dreien.
- **Entscheidung:** PotTS (Meinungen) wird die Hauptmessung. Belastbar ist das Modell, wenn dort
  die untere Grenze des Makro-F1 mindestens 0,50 beträgt. PotTS mit der Bewertung der Fassung und
  GermEval 2017 bleiben zum Vergleich in App und Bericht.
- **Offen gesagt:** Das ist der dritte Anlauf, und der Maßstab wurde nach zwei verfehlten
  Ergebnissen geändert. Der Grund steht oben und stammt aus den Lerndaten, nicht aus den festen
  Stichproben. Wird die Schwelle wieder verfehlt, wird der Maßstab nicht noch einmal geändert.
  Dann bleiben nur ein größeres Modell oder ein eigener, von Menschen bewerteter Prüfsatz; das
  entscheidet der Rechteinhaber.

### Anleitung an den Lerndaten (20.12.2026, vor der Messung an den festen Stichproben)

Alle Läufe an denselben 150 Tweets aus `train/` (je 50 je Klasse, Startwert 2017, Ableitung wie
oben); zur Kontrolle an 150 Texten aus den GermEval-Lerndaten. Makro-F1 mit 95-%-Intervall:

| Fassung | Änderung gegenüber der vorigen | PotTS (Meinungen), Lerndaten | GermEval, Lerndaten |
|---|---|---|---|
| 2 (bisher) | – | 0,57 (0,49–0,65) | 0,55 (0,47–0,62) |
| Entwurf A | Dank, Lob und Ablehnung auch umgangssprachlich und mit Emoticons; Meldungen über Forderungen und Pläne sind keine Wertung; ein Name ist kein Beleg; zwei neue Beispiele | 0,58 (0,50–0,66) | nicht gemessen |
| Entwurf B | wie A, dazu Emoticons allein als Beleg, wiedergegebene Kritik ausdrücklich als Wertung, „nicht beurteilbar“ enger | 0,55 (0,46–0,63) | abgebrochen |
| **Entwurf C** | wie A, dazu Beleg „Zeichen für Zeichen“ kopieren, Gegenstand „so, wie er im Abschnitt steht“, nichts aus den Beispielen übernehmen | **0,61 (0,53–0,68)** | **0,58 (0,50–0,65)** |

- Entwurf B nannte 18 von 50 neutralen Tweets negativ und war damit schlechter; sein
  Kontrolllauf wurde abgebrochen.
- Entwurf C ist an beiden Lerndaten der beste und wird **Fassung 3** (`ANLEITUNG` in
  `kern/src/sprachmodell.rs`). Die Unterschiede liegen innerhalb der Intervalle; sie sind ein
  Hinweis, kein Beweis.
- Diese Wahl ist mit diesem Abschnitt committet, bevor an den festen Stichproben gemessen wird.

### Ergebnis von Anlauf 3 (20.12.2026)

Gemessen mit Qwen3 4B und Anleitung in Fassung 3, an je 300 Texten. Die Stichproben von PotTS und
GermEval sind dieselben wie in den Anläufen 1 und 2:

| Messung | Makro-F1 (95 %) | Übereinstimmung (95 %) | F1 positiv / neutral / negativ | mit Fassung 2 |
|---|---|---|---|---|
| PotTS (Meinungen), Hauptmessung | **0,61 (0,55–0,66)** | 58 % (53–64 %) | 0,62 / 0,60 / 0,60 | nicht gemessen |
| PotTS, Bewertung der Fassung | 0,57 (0,51–0,62) | 54 % (48–59 %) | 0,54 / 0,56 / 0,60 | 0,48 (0,42–0,54) |
| GermEval 2017 | 0,54 (0,48–0,59) | 53 % (48–59 %) | 0,46 / 0,52 / 0,65 | 0,55 (0,49–0,60) |

- **Belastbar nach der Regel:** Die untere Grenze der Hauptmessung liegt bei 0,55, über der
  Schwelle 0,50. Analysen tragen seitdem keinen Vermerk „Vorschau“ mehr.
- **Was das heißt:** Bei Texten mit Meinungen trifft das Modell die Richtung deutlich besser als
  Raten (etwa 0,33), mit gemessener Unsicherheit. Es heißt nicht, dass jede einzelne Bewertung
  stimmt: Gut vier von zehn Tweets bewertet es anders als die Fachleute. Am häufigsten nennt es
  neutrale Tweets negativ (25 von 100) und positive neutral (20 von 100).
- **Grenzen:**
  - Die Hauptmessung enthält nur eindeutige Fälle. Tweets mit nur wertenden Wörtern, mit
    Vergleichen oder mit Meinungen in beide Richtungen fallen weg; bei gemischten Alltagstexten
    kann die Güte niedriger liegen.
  - Die Anleitung wurde an Lerndaten von PotTS abgestimmt. Das kann die Messungen an PotTS etwas
    begünstigen; GermEval und die eigene Prüfung unter „Prüfen“ zeigen, wie es bei anderen Texten
    aussieht.
  - Es ist der dritte Anlauf. Maßstab und Anleitung wurden nach zwei verfehlten Ergebnissen
    geändert, beide Male nach einem vorher committeten Plan; alle früheren Ergebnisse stehen oben.
- **Vergleichsmessungen:** An derselben PotTS-Stichprobe wie in Anlauf 2 steigt das Makro-F1 von
  0,48 auf 0,57; die Intervalle überschneiden sich kaum. An GermEval 2017 bleibt es praktisch
  gleich (0,54 statt 0,55), obwohl die neue Anleitung an den GermEval-Lerndaten besser war. Der
  Gewinn gilt also vor allem für Texte wie die in PotTS; bei Beiträgen über einen Dienst wie die
  Bahn übersieht das Modell weiter gut die Hälfte des Lobs (51 von 100 positiven Texten nennt es
  neutral).

## Weitere Modelle des Katalogs (seit 23.12.2026)

Seit Fassung 0.11 stehen sechs Modelle zur Wahl: Qwen3 4B und 8B (Alibaba), Gemma 4 E4B und 12B
(Google DeepMind) und Ministral 3 3B und 8B (Mistral AI, Frankreich), alle unter Apache-2.0, aus
dem offiziellen Repository des Herstellers bei Hugging Face, in fester Fassung mit SHA-256.
Jedes wird **genau wie Qwen3 4B in Anlauf 3** gemessen: dieselbe feste Stichprobe aus PotTS
(Meinungen) mit 300 Texten, dieselbe Anleitung (Fassung 3) und Grammatik, dieselbe Schwelle. Es
wird nichts je Modell angepasst; die Anleitung bleibt die, die an Lerndaten mit Qwen3 4B
entstanden ist. Das kann andere Modelle benachteiligen und ist so gewollt: Gemessen wird, was
die App mit diesem Modell tatsächlich liefert.

| Modell | Makro-F1 (95 %) | F1 positiv · neutral · negativ | Urteil | Tempo je Abschnitt¹ |
|---|---|---|---|---|
| Qwen3 4B (empfohlen) | 0,61 (0,55–0,66) | siehe Anlauf 3 | belastbar | etwa 4,2 s |
| Gemma 4 E4B | 0,48 (0,41–0,54) | 0,35 · 0,58 · 0,51 | nicht belastbar | etwa 3,6 s |
| Ministral 3 3B | 0,17 (0,14–0,19) | 0,00 · 0,50 · 0,00 | nicht belastbar | etwa 2,5 s |
| Qwen3 8B | 0,60 (0,54–0,66) | 0,62 · 0,52 · 0,66 | belastbar | etwa 10,4 s |
| Ministral 3 8B | 0,43 (0,38–0,48) | 0,61 · 0,04 · 0,65 | nicht belastbar | etwa 7,7 s |
| Gemma 4 12B | 0,63 (0,57–0,69) | 0,59 · 0,60 · 0,70 | belastbar | etwa 9,5 s² |

¹ Gemessen auf 4 Prozessorkernen ohne Grafikkarte, Mittel über die 300 Texte.
² Mittel über die Texte 26 bis 300; die ersten 25 liefen neben einem Bau der App und dauerten
  deshalb länger (alle 300 zusammen: 12,1 s je Text). Die Güte betrifft das nicht.

- **Ministral 3 3B** sagt fast immer „neutral“ (Übereinstimmung 33 %, so viel wie Raten). Mit
  dieser Anleitung taugt es nicht für Analysen; Wortwolke und Bericht zeigen damit kaum wertende
  Wörter. Die App sagt das in der Modellwahl.
- **Ministral 3 8B** erkennt Lob und Kritik ähnlich gut wie Qwen3 4B, sagt aber fast nie
  „neutral“: Zwei Drittel der sachlichen Tweets nennt es „nicht beurteilbar“, ein Viertel Kritik,
  und auch je gut ein Fünftel der wertenden Tweets nennt es „nicht beurteilbar“. Berichte damit
  zählen weniger Textstellen und zu wenig Neutrales; die App sagt das in der Modellwahl.
- **Gemma 4 E4B** erkennt Kritik ähnlich gut wie Qwen3 4B, Lob aber deutlich seltener.
- **Qwen3 8B** ist belastbar, aber nicht genauer als Qwen3 4B (die Intervalle überlappen fast
  ganz) und braucht je Abschnitt etwa 2,5-mal so lange. Es neigt zu „negativ“: Ein Drittel der
  lobenden und gut ein Drittel der neutralen Tweets stuft es als Kritik ein (Qwen3 4B: 17 und 25
  von 100).
- **Gemma 4 12B** hat den höchsten Wert der sechs, aber nicht deutlich: Sein Intervall überlappt
  fast ganz mit dem von Qwen3 4B. Es braucht 7 GB Download, ab 16 GB Arbeitsspeicher und gut
  doppelt so lange je Abschnitt. Auch es stuft ein Viertel der lobenden und der neutralen Tweets
  als Kritik ein.
- Deshalb bleibt **Qwen3 4B** die Empfehlung: genauso belastbar, auf den meisten Rechnern
  lauffähig und am schnellsten unter den belastbaren Modellen. Wer viel Arbeitsspeicher hat und
  Zeit mitbringt, kann Gemma 4 12B wählen.
- Noch nicht gemessene Modelle zeigt die App als „Nicht gemessen“; Analysen damit gelten als
  Vorschau, bis ihre Messung hier steht.

## Sorgfaltsverfahren mit starken Modellen (Messplan festgelegt am 23.12.2026)

Plan, Referenz, Kandidaten und Verfahren V1 bis V5 stehen in
[MESSPLAN-SORGFALT.md](MESSPLAN-SORGFALT.md), committet vor der ersten Messung. Gefragt ist, ob
ein Verfahren bei Tweets, über die sich die Fachleute von PotTS einig sind, mindestens 80 %
trifft (untere Grenze des 95-%-Intervalls mindestens 75 %) und sich dabei bei mindestens 70 %
festlegt.

### Vorprüfung (24.12.2026, 60 Tweets, wählt nur aus)

Je Klasse 20 Tweets. Die Zahlen sind kein Beleg: Bei 60 Tweets sind die Intervalle breit, und
die beste von 36 Möglichkeiten zu nehmen, schönt das Ergebnis. Deshalb entscheidet allein die
Hauptmessung an 231 anderen Tweets.

| Verfahren | Abdeckung | Trefferquote (95 %) |
|---|---|---|
| **V4 Gemma 4 + Qwen3.6 (ausgewählt)** | **80,0 %** | **81,2 % (68,1–89,8)** |
| V4 Qwen3.6 + Gemma 4 | 78,3 % | 80,9 % (67,5–89,6) |
| V4 Qwen3.6 + gpt-oss | 80,0 % | 77,1 % (63,5–86,7) |
| V4 Gemma 4 + gpt-oss | 78,3 % | 76,6 % (62,8–86,4) |
| V5 Qwen3.6 (ein Durchgang mit Nachdenken) | 96,7 % | 74,1 % (61,6–83,7) |
| V2 Gemma 4 (Reihenfolge gegengeprüft) | 88,3 % | 69,8 % (56,5–80,5) |
| V1 Qwen3.6 (ein Durchgang) | 100 % | 65,0 % (52,4–75,8) |
| V1 Gemma 4 | 98,3 % | 64,4 % (51,7–75,4) |
| V5 gpt-oss-20b | 98,3 % | 67,8 % (55,1–78,3) |
| V2 Ministral 3 14B | 78,3 % | 66,0 % (51,7–77,8) |

Alle 36 Verfahren stehen in [`kern/daten/sorgfalt/vorpruefung.txt`](../kern/daten/sorgfalt/vorpruefung.txt),
das Urteil je Tweet (laufende Nummer, Klasse der Fachleute, Urteile) in
[`vorpruefung.tsv`](../kern/daten/sorgfalt/vorpruefung.tsv).

**Auswahl nach der Regel des Plans:** höchste Trefferquote unter den Verfahren mit mindestens
70 % Abdeckung. Das ist **V4 mit Gemma 4 26B-A4B als erstem und Qwen3.6 35B-A3B als zweitem
Modell**: Gemma bewertet jeden Tweet zweimal, einmal mit der Anleitung der App und einmal mit derselben
Anleitung in umgekehrter Reihenfolge; Qwen bewertet ihn einmal.
Sind sich alle drei einig, gilt das Urteil. Sonst denken beide Modelle nach; stimmen sie dann
überein, gilt ihr Urteil, sonst bleibt der Tweet strittig.

Was die Vorprüfung sonst zeigt:

- **Ein Modell allein reicht nicht.** Kein Verfahren mit nur einem Modell erreicht 75 %. Gemma liest in
  sachliche Tweets oft eine Wertung (neutral nur 6 von 20 richtig), gpt-oss ohne Nachdenken sagt
  fast immer „neutral“. Qwen3.6 ist am ausgewogensten.
- **Die Gegenprüfung durch einen zweiten Hersteller hilft am meisten.** Gemma und Qwen irren
  sich oft an verschiedenen Stellen; wo sie übereinstimmen, stimmt das Urteil meist.
- **Das Denkbudget ist oft zu knapp.** Bei 1024 Token brach das Nachdenken ab: gpt-oss bei 25,
  Ministral bei 36, Gemma bei 49 und Qwen3.6 bei 57 von 60 Tweets. Das Urteil fällt dann ohne
  fertigen Gedanken. Ein größeres Budget wäre vielleicht genauer, kostet aber ein Vielfaches an
  Zeit; geändert wird es für diese Messung nicht.
- **Rechenzeit** für 60 Tweets auf 4 Prozessorkernen ohne Grafikkarte, 8 Tweets gleichzeitig:

  | Modell | ohne Nachdenken (je Durchgang) | mit Nachdenken |
  |---|---|---|
  | gpt-oss-20b | 5 min | 78 min |
  | Gemma 4 26B-A4B | 7–8 min | 144 min |
  | Ministral 3 14B Reasoning | 14 min | 263 min |
  | Qwen3.6 35B-A3B | 7–8 min | 128 min |

  Qwen3.6 ist größer als der Arbeitsspeicher (20,5 GB bei 15 GB) und läuft trotzdem gut, weil je
  Wort nur 3 Milliarden seiner Gewichte rechnen und das System sie bei Bedarf von der Platte liest.

### Hauptmessung (24.12.2026, 231 Tweets): Ziel knapp verfehlt

Je Klasse 77 Tweets, keiner davon aus der Vorprüfung oder den Lerndaten. Gemessen wurde genau das
ausgewählte Verfahren, einmal, ohne Änderung.

| | Ergebnis | Ziel | erreicht |
|---|---|---|---|
| Trefferquote | **79,0 %** (162 von 205 Urteilen) | mindestens 80 % | nein |
| untere Grenze des 95-%-Intervalls | **72,9 %** (Intervall 72,9–84,0 %) | mindestens 75 % | nein |
| Abdeckung | **88,7 %** (205 von 231 Tweets) | mindestens 70 % | ja |

**Antwort auf die Frage des Plans: nein.** Das Verfahren trifft bei Tweets mit klarem Urteil der
Fachleute knapp vier von fünf, aber die geforderte Sicherheit (untere Grenze 75 %) ist nicht
belegt. Nach dem Plan gilt das Ergebnis so, wie es ist.

Je Klasse (Urteile der Fachleute in den Zeilen):

| Fachleute | als positiv | als neutral | als negativ | gemischt | strittig |
|---|---|---|---|---|---|
| positiv (77) | **57** | 1 | 9 | 3 | 7 |
| neutral (77) | 10 | **39** | 13 | – | 15 |
| negativ (77) | – | 6 | **66** | 1 | 4 |

Was das Ergebnis zeigt:

- **Kritik erkennt das Verfahren gut** (66 von 73 Urteilen richtig), Lob ordentlich (57 von 70).
  **Die Schwachstelle sind sachliche Tweets:** Von 62 Urteilen über neutrale Tweets sind nur 39
  richtig; 23 bekommen eine Wertung, oft bei Ironie, Seitenhieben oder Smileys, die die Fachleute
  nicht als Meinung markiert haben.
- **Die erste Stufe ist stark, die zweite schwach.** Wo alle drei schnellen Durchgänge
  übereinstimmen (142 Tweets), stimmen 118 Urteile (83,1 %). Bei den 89 strittigen Tweets einigen
  sich die beiden Modelle mit Nachdenken bei 63, davon sind nur 44 richtig (70 %); 26 bleiben
  strittig. Das Nachdenken brach fast immer an der Grenze von 1.024 Token ab (Gemma bei 80, Qwen3.6
  bei 85 von 89 Tweets).
- **Ein Teil der Abweichungen ist auch für Menschen strittig.** PotTS markiert Meinungen über einen
  Gegenstand, nicht den Ton des ganzen Tweets. So gilt etwa Abschiedsschmerz mit traurigem Smiley
  als positiv, weil er Zuneigung zu einer Person ausdrückt, und ein ironischer Seitenhieb ohne
  markierte Meinung als neutral. Am Ergebnis ändert das nichts; es zeigt aber, wo die Referenz und
  die Frage der App auseinandergehen.

Zur Einordnung, **nicht vorab ausgewählt** und deshalb kein Beleg, an denselben 231 Tweets
([`hauptmessung-einordnung.txt`](../kern/daten/sorgfalt/hauptmessung-einordnung.txt)):

| Verfahren | Abdeckung | Trefferquote (95 %) |
|---|---|---|
| Gemma 4, ein Durchgang | 98,7 % | 67,5 % (61,2–73,3) |
| Qwen3.6, ein Durchgang | 98,3 % | 71,8 % (65,6–77,3) |
| Gemma 4 zweimal (Reihenfolge gegengeprüft) | 89,6 % | 70,5 % (64,0–76,3) |
| nur die erste Stufe (alle drei gleich, sonst strittig) | 61,5 % | 83,1 % (76,1–88,4) |
| **gewähltes Stufenverfahren** | **88,7 %** | **79,0 % (72,9–84,0)** |

Das Stufenverfahren trifft gut sieben Prozentpunkte öfter als das beste Modell allein. Wer nur
die Fälle zählt, in denen sich alle drei schnellen Durchgänge einig sind, käme über die
Schwellen für die Trefferquote, aber nur bei sechs von zehn Tweets; die Vorprüfung hatte genau
dieses Verfahren wegen zu geringer Abdeckung ausgeschlossen.

**Rechenzeit** auf 4 Prozessorkernen ohne Grafikkarte, 15 GB Arbeitsspeicher, 8 Tweets
gleichzeitig: erste Stufe 71 Minuten für alle 231 Tweets (etwa 18 Sekunden je Tweet), zweite
Stufe 7 Stunden für die 89 strittigen (knapp 5 Minuten je Tweet). Zusammen 8¼ Stunden, im Mittel
gut 2 Minuten je Tweet.

**Grenzen:** Es sind Tweets von 2013, und nur solche, über die sich die Fachleute einig waren;
bei Alltagstexten mit gemischten oder unklaren Wertungen liegt die Trefferquote vermutlich
niedriger. Alle 97 negativen Konsens-Tweets aus PotTS sind mit dieser Messung verbraucht: Ein
neuer Anlauf, etwa mit längerem Nachdenken, braucht eine neue, unabhängige Referenz.

Urteile je Tweet (laufende Nummer, Klasse der Fachleute, Urteil; ohne Text und ohne Kennung, damit die
Tabelle nicht auf einzelne Personen verweist):
[`kern/daten/sorgfalt/hauptmessung.tsv`](../kern/daten/sorgfalt/hauptmessung.tsv).

### In der App (seit 0.12)

Die App nutzt genau dieses Verfahren als „Sorgfaltsmodus“ (`kern::sorgfalt`, Fassung 1) und
zeigt die Messung aus
[`kern/daten/referenz/sorgfalt/potts-konsens.json`](../kern/daten/referenz/sorgfalt/potts-konsens.json):
Trefferquote an den 205 entschiedenen Tweets, Abdeckung an allen 231, strittige als „nicht
beurteilbar“ in der Verwechslung. Weil 79 % unter 80 % liegen, gilt jede Analyse damit als
vorläufig. Wird eine der beiden Modelldateien aktualisiert oder ändert sich Anleitung oder
Verfahren, gilt die Messung nicht mehr; bis zu einer neuen Messung sind die Analysen Vorschau.

## Geprüft und verworfen

| Datensatz | Warum nicht |
|---|---|
| Android-Hilfe.de-Forum (Obaidi u. a. 2025, CC BY 4.0) | Richtung aus erkannten Gefühlen abgeleitet („Danke!“ als Liebe, also positiv). Gefühlserkennung schließt die App aus. |
| One Million Posts (CC BY-NC-SA) | nur nichtkommerziell, nur 43 positive Beiträge |
| GERestaurant | keine Lizenz angegeben |
| MARC (Amazon-Rezensionen) | Lizenz schränkt die Nutzung ein |
| WebSentiment ML-7 | Bewertungen von einem Sprachmodell, nicht von Menschen |
| MobASA (CC BY 4.0) | Tweets über Barrierefreiheit im Verkehr; enger als PotTS |
| Rauh 2018 (CC0) | Sätze aus Bundestagsreden, weit weg von den Texten der Nutzer |
| MLSA | 270 Sätze, zu wenige für je 100 je Klasse |

Ein frei lizenzierter deutscher Datensatz mit Rezensionen oder Kommentaren, die Menschen
ausdrücklich nach Wertungen bewertet haben, hat sich nicht gefunden. Auch PotTS besteht aus Tweets
von 2013. Deshalb sagt jeder Bericht weiterhin, dass die Güte bei anderen Textsorten abweichen
kann.

## Quellen

- Sidarenka, U. (2016): PotTS: The Potsdam Twitter Sentiment Corpus. LREC 2016, S. 1133–1141.
  <https://aclanthology.org/L16-1181>
- Wojatzki, M., Ruppert, E., Holschneider, S., Zesch, T., Biemann, C. (2017): GermEval 2017:
  Shared Task on Aspect-based Sentiment in Social Media Customer Feedback.
  <https://ltdata1.informatik.uni-hamburg.de/germeval2017/>

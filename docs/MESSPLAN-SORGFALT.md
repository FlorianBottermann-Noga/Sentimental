# Messplan: Sorgfaltsverfahren mit starken Modellen

Festgelegt am 23.12.2026, bevor an den Stichproben dieses Plans gemessen wurde. Der Commit mit dieser
Datei liegt in der Entwicklungsgeschichte vor der Veröffentlichung des Quelltexts und ist hier nicht
einsehbar (siehe [REFERENZMESSUNG.md](REFERENZMESSUNG.md)). Ausprobiert wurden Werkzeug und Modelle vorher nur an den
Lerndaten (Stapel 1–6 und 10 von PotTS). Ergebnisse kommen später nach
[REFERENZMESSUNG.md](REFERENZMESSUNG.md); dieser Plan wird danach nicht mehr geändert.

## Frage

Erreicht ein Verfahren mit starken lokalen Modellen, Nachdenken und Gegenprüfung bei Texten, über
die sich Fachleute einig sind, eine **Trefferquote von mindestens 80 %**, mit einer unteren Grenze
des 95-%-Intervalls von mindestens 75 %, und legt es sich dabei bei **mindestens 70 %** der Texte
fest?

Die Schwellen folgen der Regel der Inhaltsanalyse nach Krippendorff: Übereinstimmung ab 0,80 gilt
als belastbar, darunter nur für vorläufige Schlüsse.

## Referenz: PotTS (Konsens)

Die früheren Messungen nutzten eine Fassung von PotTS mit nur einer Bewertung je Tweet. Die
Fachleute selbst sind sich aber nur mäßig einig (Krippendorffs α etwa 0,66); gegen einen
solchen Maßstab lässt sich keine Trefferquote von 80 % zeigen. Deshalb zählt jetzt nur, worüber
sich beide Fachleute unabhängig einig sind.

- **Quelle:** Potsdam Twitter Sentiment Corpus im Original, Uladzimir Sidarenka, MIT,
  <https://github.com/WladimirSidorenko/PotTS>, Fassung `b34e1d5238269cb25384687e038ab2aeffd190b2`.
  Es enthält die Markierungen beider Fachleute getrennt (`annotator-1`, `annotator-2`).
- **Stapel 7, 8 und 9** (Entwicklungs- und Testdaten wie bisher). An Stapel 1–6 und 10 wurde die
  Anleitung verbessert; sie bleiben draußen. Nur Dateien, die beide bearbeitet haben (18 von 24).
- **Klasse je Fachperson:** keine Meinung markiert: neutral; nur positive Meinungen: positiv; nur
  negative: negativ; beides: gemischt. Tweets mit einer als ironisch markierten Meinung oder einem
  Vergleich fallen weg.
- **Konsens:** Beide kommen zur selben Klasse positiv, neutral oder negativ. Das ergibt 158 positive,
  97 negative und 1.085 neutrale Tweets; bei 399 Tweets (22 %) sind sich die Fachleute uneinig,
  3 sind gemischt, 40 fallen weg.
- **Werkzeug:** `werkzeuge/potts_konsens.py`; die Ausgabe hat die Prüfsumme
  `e586816db7d65179b9574713f3d61570911c726eb8bacc271ee211f2a3ae3e63`. Ins Repository kommen keine
  Texte.
- **Ganze Tweets:** Anders als früher bewertet das Modell den ganzen Tweet, auch wenn die App ihn
  in mehrere Sätze zerlegen würde. Die Fachleute haben ganze Tweets bewertet, und nur so gibt es
  genug Tweets je Klasse. Die Messung prüft also das Urteil über kurze Texte aus ein bis drei Sätzen;
  die Zerlegung der App gehört nicht dazu. Die Zahl der Sätze steht je Tweet in der Tabelle.
- **Passend** sind Tweets, die das Modell bekommt (wie in der App), gleiche Texte einmal: 156
  positive, 1.082 neutrale, 97 negative.
- **Ziehung:** je Klasse nach Kennung sortiert und mit dem Startwert 20261223 gemischt
  (`kern::guete::Zufall`). Die ersten 20 je Klasse bilden die **Vorprüfung** (60 Tweets), die
  nächsten 77 je Klasse die **Hauptmessung** (231 Tweets). Beide Stichproben überschneiden sich
  nicht. Werkzeug: `kern/examples/sorgfalt_messen.rs`.

## Kandidaten

Ausgewählt nach Lizenz (Apache 2.0), offizieller Quelle mit Prüfsumme und danach, ob sie auf einem
Rechner mit 16 GB Arbeitsspeicher laufen.

| Modell | Hersteller | Art | Datei und Quelle | Größe |
|---|---|---|---|---|
| Qwen3.6 35B-A3B | Alibaba (Qwen) | MoE, 3 Mrd. aktiv | `Qwen3.6-35B-A3B-Q4_K_M.gguf`, ggml-org/Qwen3.6-35B-A3B-GGUF @ `52f9f9b` | 20,5 GB |
| Gemma 4 26B-A4B | Google | MoE, 4 Mrd. aktiv | `gemma-4-26B_q4_0-it.gguf`, google/gemma-4-26B-A4B-it-qat-q4_0-gguf @ `d1c082b` | 14,4 GB |
| gpt-oss-20b | OpenAI | MoE, 3,6 Mrd. aktiv | `gpt-oss-20b-MXFP4.gguf`, ggml-org/gpt-oss-20b-GGUF @ `41e8a94` | 12,1 GB |
| Ministral 3 14B Reasoning | Mistral AI (Frankreich) | dicht, 14 Mrd. | `Ministral-3-14B-Reasoning-2512-Q4_K_M.gguf`, mistralai/Ministral-3-14B-Reasoning-2512-GGUF @ `fe3b038` | 8,2 GB |

Nicht dabei: Mistral Small 4 (119 Mrd., etwa 70 GB, zu groß für den Messrechner), Qwen4 35B-A3B
(erst am 3.12.2026 erschienen, als Q4 etwa 33 GB) und Magistral Small (dicht, 24 Mrd., auf
Prozessoren sehr langsam).

## Verfahren

Gleich bleibt: die Anleitung der App (Fassung 3), die Grammatik der Antwort und die Auswertung mit
Belegprüfung. Neu:

- **Nachdenken:** Das Modell denkt vor der Antwort höchstens 1.024 Token nach (Temperatur 0,6,
  top-p 0,95, top-k 20, fester Startwert je Anleitung und Tweet), dann
  antwortet es nach der Grammatik. Erreicht es die Grenze, wird das Nachdenken beendet und das
  Modell muss antworten; das wird gezählt. Die Form folgt der Chatvorlage der Modelldatei (Qwen
  `<think>`, Gemma 4 `<|think|>`, gpt-oss mit mittlerem Denkaufwand, Mistral `[THINK]`).
- **Zwei Durchgänge:** Durchgang 1 mit der Anleitung der App, Durchgang 2 mit derselben Anleitung
  in vertauschter Reihenfolge (Beispiele rückwärts, Klassen und Richtungen umgekehrt aufgezählt).
  Ein Urteil, das von der Reihenfolge abhängt, ist nicht belastbar.
- **Urteil:** Nur wenn alle beteiligten Durchgänge dieselbe Klasse sagen; sonst „strittig“. Keine
  Mehrheit. „nicht beurteilbar“ zählt als strittig, „gemischt“ als Urteil (bei Konsens-Tweets immer
  falsch).

Verglichen werden diese Verfahren (A und B sind Modelle verschiedener Hersteller):

| Name | Durchgänge | Urteil |
|---|---|---|
| V1(A) | A, D1, ohne Nachdenken | jede Klasse außer „nicht beurteilbar“ |
| V2(A) | A, D1 und D2, ohne Nachdenken | beide gleich |
| V3(A,B) | A D1 und D2, B D1, ohne Nachdenken | alle drei gleich |
| V4(A,B) | wie V3; wo strittig: A und B je D1 mit Nachdenken | V3, sonst beide mit Nachdenken gleich |
| V5(A) | A, D1, mit Nachdenken | jede Klasse außer „nicht beurteilbar“ |

V4 ist das Stufenverfahren: Zeit zum Nachdenken nur, wo die schnellen Durchgänge uneinig sind.

## Kennzahlen

- **Abdeckung:** Tweets mit Urteil durch alle Tweets der Stichprobe.
- **Trefferquote:** Urteile gleich dem Konsens durch Tweets mit Urteil, mit 95-%-Wilson-Intervall.
- Dazu je Klasse, Zeit je Tweet und Durchgang, Anteil des abgebrochenen Nachdenkens.
- **Belastbar im neuen Sinn:** Trefferquote mindestens 80 %, untere Grenze mindestens 75 %,
  Abdeckung mindestens 70 %. Bei 231 Tweets und 70 % Abdeckung (162 Urteile) braucht die untere
  Grenze von 75 % eine Trefferquote von etwa 82 %, bei voller Abdeckung etwa 81 %.

## Ablauf

1. **Vorprüfung** (60 Tweets): jedes Modell D1 und D2 ohne Nachdenken und D1 mit Nachdenken. Daraus
   lassen sich V1 bis V5 für alle Modelle und Paare berechnen.
2. **Auswahl:** das Verfahren mit der höchsten Trefferquote unter denen mit mindestens 70 %
   Abdeckung in der Vorprüfung; bei Gleichstand das mit höherer Abdeckung, dann das mit weniger
   Rechenzeit. Die Vorprüfung ist kein Beleg, sie wählt nur aus.
3. **Hauptmessung** (231 Tweets): genau dieses Verfahren, einmal. Bei V4 bekommen nur die nach der
   ersten Stufe strittigen Tweets die Durchgänge mit Nachdenken. Das Ergebnis gilt, wie es ist:
   kein Wiederholen, keine Änderung an Anleitung oder Verfahren nach dem Blick auf diese Tweets.
4. **Bericht:** Ergebnis, Zeiten und Grenzen in `docs/REFERENZMESSUNG.md`; je Tweet Kennung,
   Klasse der Fachleute und Urteile (ohne Text) als Tabelle im Repository. (Nachtrag vom 29.12.2026:
   Mit der Veröffentlichung des Quelltexts ersetzen laufende Nummern die Kennungen, damit die Tabelle
   nicht auf einzelne Personen verweist. An den Urteilen ändert sich nichts.)

## Grenzen, vorab benannt

- Konsens-Tweets sind die klaren Fälle. Die Zahl gilt für Texte, bei denen sich Menschen einig sind;
  bei strittigen Texten soll die App „strittig“ sagen, und wie oft sie das tut, zeigt die Abdeckung.
- Tweets aus Alltag und Politik von 2013; andere Textsorten können anders ausfallen.
- 60 Tweets in der Vorprüfung sind wenige; die Auswahl kann danebenliegen. Gilt das gewählte
  Verfahren in der Hauptmessung nicht, ist das das Ergebnis.
- Gemessen auf einem Rechner mit 4 Kernen und 15 GB Arbeitsspeicher, für alle Modelle mit llama.cpp
  ohne Umpacken der Gewichte (`GGML_CPU_REPACK=OFF`). Mit Umpacken kopiert llama.cpp die Gewichte
  mancher Formate in den Arbeitsspeicher, und Modelle nahe an seiner Größe passen nicht mehr. Das
  ändert vor allem die Rechenzeit; durch andere Rundung können einzelne Urteile abweichen.

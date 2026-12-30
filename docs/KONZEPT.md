# Konzept Sentimental

Stand: 30.12.2026, Fassung 0.15.0

## 1. Vision

Eine Desktop-App für Windows und Linux, die Stimmungen in Texten sichtbar macht. Wer einen
Blogbeitrag, eine Auswertung von Umfrageantworten oder eine Recherche vorbereitet, sammelt seine
Quellen in einem Projekt, lässt sie analysieren und bekommt einen Bericht, den er direkt
veröffentlichen kann. Alles läuft lokal; kein Text verlässt den Rechner, außer der Nutzer holt
selbst etwas aus dem Netz.

## 2. Die goldene Regel

> Keep it simple and stupid, minimalistisch, leicht verständlich, unterhaltsam und trotzdem
> wissenschaftlich absolut korrekt.

Das gilt für die Oberfläche und für jeden Bericht. Daraus folgen feste Regeln:

| Regel | Umsetzung |
|---|---|
| Eine Aussage zuerst | Jede Analyse beginnt mit einer Schlagzeile und einem Satz in Alltagssprache. |
| Vorsichtige Schlagzeile | „Mehr Lob als Kritik“ oder umgekehrt nur, wenn das 95-%-Intervall des Saldos (Anteil Lob minus Anteil Kritik) ganz auf einer Seite der Null liegt und mindestens 10 Textstellen loben oder kritisieren. Sonst: „kein deutlicher Unterschied“. Teile (Quellen, Gruppen, Zeiten) unterscheiden sich nur dann deutlich, wenn sich die Intervalle ihrer Salden nicht überschneiden. |
| Lesart, kein Beweis | Jeder Bericht beginnt und endet mit Vorbehalt („Auf Grundlage der … Quellen scheint es so zu sein“) und sagt, dass er keine absolute Richtigkeit beansprucht. |
| Keine Zahl ohne Unsicherheit | Anteile immer mit Anzahl und 95-%-Intervall (Wilson). Unter 30 eingeordneten Textstellen ein Hinweis auf die kleine Stichprobe. |
| Belege statt Behauptungen | Jede Bewertung zeigt die Wörter, auf denen sie beruht; ein Klick auf eine Textstelle erklärt sie. |
| Ehrliche Grenzen | „Nicht einordenbar“ ist eine eigene Klasse. Ein Verfahren, das nicht belastbar ist, wird in App und Bericht als Vorschau gekennzeichnet. |
| Wiederholbar | Jeder Bericht nennt Verfahren, Fassung, Datum und die Prüfsumme (SHA-256) jeder Quelle. Ändert sich eine Quelle, meldet die App, dass die Analyse veraltet ist. |
| Lesbar für alle | Farbe nie allein: Legende, Beschriftung, Hinweis beim Darüberfahren und jede Grafik auch als Tabelle. Farben sind auf Farbsehschwächen geprüft, hell und dunkel. |
| Ruhige Gestaltung | Wenige Töne, viel Luft, laut sind nur die Daten. Kleine Bewegungen machen es lebendig, ohne abzulenken (und entfallen bei „weniger Bewegung“). |

Feste Farben je Bewertung: Lob Grün, Kritik Orangerot, gemischt Violett, neutral Grau als
Mitte, nicht einordenbar helles Grau.

Wörter: In App und Bericht heißt es überall **Textstelle**, **Lob**, **Kritik**, **neutral**,
**gemischt**, **nicht einordenbar** und **Thema** (`Klasse::anzeige`). Im Code, in der Anleitung an
die Modelle und in diesem Konzept stehen dafür auch Abschnitt, positiv, negativ, nicht beurteilbar
und Gegenstand. Die Anleitung bleibt wörtlich, wie sie gemessen wurde.

## 3. Ablauf für den Nutzer

1. **Analyse anlegen**, zum Beispiel „Neue Stadtbibliothek“, mit einer Frage wie „Wie kommt die
   neue Stadtbibliothek an?“; Analysen lassen sich in Projekte der Seitenleiste ziehen.
2. **Quellen hinzufügen**: einfügen, Dateien wählen oder hineinziehen, Adresse angeben.
3. **Analysieren**: Die App zerlegt jede Quelle in Abschnitte (Sätze oder Zeilen) und bewertet
   jeden Abschnitt mit Belegen.
4. **Lesen**: Der Bericht steht in der App wörtlich wie im Export; daneben Themen, Textstellen
   und Quellen (Abschnitt 6).
5. **Veröffentlichen** als PDF, HTML oder Kurzfassung als JPEG, zum Beispiel als Blogbeitrag;
   dazu Text (Markdown), Tabelle (CSV) und Einzelbilder (PNG).

## 4. Eingaben

Ziel: Alles, was man auch in gängige KI-Werkzeuge wie ChatGPT oder NotebookLM geben kann, soll
die App annehmen. Jede Quelle wird als Text mit Herkunft, Zeitpunkt und Prüfsumme gespeichert;
das Original bleibt im Projektordner.

| Eingabe | Formate | Verarbeitung | Stand |
|---|---|---|---|
| Text einfügen | beliebig | direkt | fertig |
| Textdateien | TXT, MD | Zeichensatz erkannt (UTF-8, UTF-16, sonst Windows-1252 mit Hinweis) | fertig (0.2) |
| Dokumente | PDF, DOCX, ODT, HTML | Text auslesen; versteckter Text in DOCX, ODT und HTML entfernt, in PDF gemeldet; Original im Projektordner | fertig (0.2) |
| Gescannte PDFs | Seiten ohne Textebene | nur diese Seiten per Texterkennung (300 dpi, bis zu vier gleichzeitig), Seiten mit Text bleiben unverändert; Hinweis nennt die Seiten und unsicher erkannte Wörter | fertig (0.5) |
| Weitere Dokumente | RTF, EPUB, PPTX | | geplant |
| Webseiten | Adresse | Hauptinhalt ohne Menüs, Werbung und versteckten Text, vor dem Übernehmen im Lesemodus mit ausgeblendeten Störern (Werbung, Verweise, Bildnachweise, Hinweise der Seite, Linklisten), jeder Absatz ein- und ausblendbar; vorher Prüfung des Nutzungsvorbehalts nach § 44b UrhG (robots.txt nach RFC 9309, TDMRep, Kopfzeilen, Meta-Angaben), auch nach jeder Weiterleitung | fertig (0.2) |
| Dateien aus dem Netz | Adresse einer Datei | wie lokale Dateien, mit derselben Prüfung | fertig (0.2) |
| Hineinziehen | Dateien ins Fenster ziehen | wie „Dateien wählen“ | fertig (0.2) |
| Tabellen | CSV, TSV, XLSX, XLS, ODS, auch per Adresse | Blatt und Textspalte wählen (Vorschlag aus den Daten); jede Zeile mit Text wird ein Beitrag, die Tabelle eine Quelle; optional Datums- und Gruppenspalte für Verlauf und Vergleich; bis 50.000 Zeilen | fertig (0.3) |
| Bilder | PNG, JPEG, WebP, TIFF, GIF, BMP, auch per Adresse | Texterkennung mit Tesseract 5.5 und dem Modell `deu` aus tessdata_best (Apache-2.0, eingebaut); dunkle Bildschirmfotos werden umgekehrt, kleine Schrift vergrößert, die Ausrichtung aus EXIF übernommen; Wörter unter 60 % Erkennungssicherheit zählen als unsicher | fertig (0.5) |
| Audio und Video | MP3, M4A, AAC, WAV, FLAC, Ogg Vorbis, AIFF; MP4, MOV, MKV, WebM; bis 3 Stunden | lokale Abschrift mit whisper.cpp (Modell einmal laden: Whisper Small oder Large v3 Turbo, MIT); Silero VAD lässt Stille und Musik aus; bekannte erfundene Sätze („Untertitel im Auftrag …“) werden markiert; Zeitmarke je Satzgruppe, Zitate nennen die Stelle; Sprechende werden nicht unterschieden | fertig (0.5) |
| Weitere Tonformate | Opus, WMA, AMR; HEIC und AVIF bei Bildern | Hinweis, die Datei als MP3/M4A bzw. JPEG zu speichern | geplant |
| E-Mails | EML, MBOX | Text ohne Anhänge; Absender werden nicht ausgewertet | geplant |

Prüfungen bei jeder Eingabe: Größenbegrenzung, Erkennung versteckten Texts (weiße Schrift,
winzige Schrift, ausgeblendete Ebenen), Hinweis bei fremder Sprache, keine ausführbaren Inhalte.

## 5. Analyse

**Sorgfalt vor Tempo (seit 0.12).** Kein Training. Beim ersten Start schlägt die App den
Sorgfaltsmodus vor; ein Klick lädt, prüft und aktiviert ihn (Fortschritt, anhalten,
fortsetzen, verwerfen). Quellen lassen sich währenddessen schon hinzufügen. Aktiv ist immer
genau ein Verfahren.

- **Warum:** Bis 0.11 bot die App sechs kleine Modelle (Qwen3 4B und 8B, Gemma 4 E4B und 12B,
  Ministral 3 3B und 8B). An PotTS (Meinungen) trafen sie 33 bis 61 %. Für eine App, die eine
  belegbare Analyse verspricht, ist das zu wenig. Der Standard der App ist seitdem: mindestens
  80 % Trefferquote, untere Grenze des 95-%-Intervalls ab 75 %, Abdeckung ab 70 % (belastbar);
  ab 75 % vorläufig; darunter Vorschau. Kein Modell unter 75 % kommt in den Katalog.
- **Verfahren** (`kern::sorgfalt`): zwei Modelle verschiedener Hersteller, beide Apache-2.0,
  von Hugging Face in fester Fassung mit SHA-256: Gemma aus dem Repository von Google, Qwen3.6 in
  der Fassung von ggml-org, den Entwicklern der Laufzeit llama.cpp:

  | Modell | Hersteller | Datei | Arbeitsspeicher |
  |---|---|---|---|
  | Gemma 4 26B-A4B (Q4) | Google DeepMind | 14,4 GB | zusammen ab 16 GB |
  | Qwen3.6 35B-A3B (Q4) | Alibaba Cloud | 20,5 GB | |

  Stufe 1: Gemma liest jeden Abschnitt zweimal (Anleitung in beiden Reihenfolgen der Klassen),
  Qwen einmal, ohne Nachdenken. Sagen alle drei dieselbe Klasse, gilt sie. Stufe 2 nur für den
  Rest: Beide Modelle denken vor der Antwort nach (höchstens 1024 Token). Sind sie dann einig,
  gilt die Klasse, sonst bleibt der Abschnitt **strittig** und zählt als „nicht beurteilbar“.
  Eine Mehrheitsentscheidung gibt es nicht. Beide Modelle haben je Anfrage nur 3 bis 4
  Milliarden aktive Parameter (Mixture of Experts), deshalb laufen sie auf der CPU.
- **Gemessen** (Hauptmessung 24.12.2026, PotTS (Konsens), 231 Tweets, bei denen sich zwei
  Fachleute unabhängig einig waren): Trefferquote 79 % (95 %: 72–85 %), Abdeckung 89 %. Knapp
  unter dem Standard, also **vorläufig**. Einzelheiten und Grenzen in
  [REFERENZMESSUNG.md](REFERENZMESSUNG.md).
- **Zeit statt Hardware:** im Mittel etwa 2 Minuten je Abschnitt auf 4 Kernen ohne Grafikkarte.
  Die Analyse läuft im Hintergrund mit niedriger Priorität (`nice`, unter Windows
  BELOW_NORMAL), zeigt Schritt (1 bis 5), Balken und geschätzte Restzeit und lässt andere
  Analysen bedienbar; es rechnet immer nur eine. Beim Nachdenken kommen mehrere Antworten erst
  nach vielen Minuten zugleich; dazwischen zählt die Oberfläche die Restzeit weiter, höchstens
  um die geschätzte Dauer des Schritts. Jede Antwort landet sofort im Zwischenspeicher
  der Analyse (`zwischenspeicher/<analyse>.jsonl`, Schlüssel aus Modell, Durchgang, Fassungen
  und Text); „Fortsetzen“ macht nach Anhalten, Absturz oder Neustart dort weiter. Nach
  erfolgreicher Analyse wird er gelöscht. llama.cpp wird ohne zweite, umgepackte Kopie der
  Gewichte gebaut (`GGML_CPU_REPACK=OFF`), so passen beide Modelle in 16 GB.
- **Einstellungen** (Zahnrad unten in der Seitenleiste, rechts daneben das Training): der Sorgfaltsmodus mit beiden Modellen,
  je „Auf Updates prüfen“ (fragt die Hugging-Face-API nach der aktuellen Fassung der Datei;
  eine neuere wird geladen, mit der dort veröffentlichten SHA-256 geprüft und erst
  danach genutzt; scheitert etwas, bleibt die bisherige Datei) und löschen (Modelldatei,
  Prüfsumme, unvollständige Downloads und Eintrag; nach Rückfrage). Eine aktualisierte Fassung
  ist nicht gemessen; Analysen damit gelten als Vorschau.
- **Eigene GGUF-Datei** (seit 0.11): Die App prüft Format, Architektur und Gesprächsvorlage,
  legt eine Kopie an und bewertet zur Probe einen Satz. Eigene Dateien sind nicht geprüft und
  gelten als Vorschau.
- **Frühere Modelle:** Die sechs Modelle bis 0.11 bietet die App nicht mehr an. Wer eines geladen
  hat, kann es weiter aktivieren; es gilt mit seiner alten Messung als Vorschau und bekommt
  keine Updates. Ältere Analysen damit tragen den Vermerk „Vorschau“; „Neu analysieren“ rechnet
  sie mit dem Sorgfaltsmodus. Die Datei von Qwen3 1.7B (0.6 und 0.7) entfernt die App beim
  Start.
- llama.cpp (MIT) läuft in einem eigenen Prozess (`sprachmodell/`), damit ein Absturz oder
  Speichermangel die App nicht mitreißt.
- Die Schnittstelle `Verfahren` im Kern bleibt. Die Demo-Wortliste dient nur den automatischen
  Tests und erscheint nicht in der App.

Verfahren:

   - Jeder Abschnitt wird für sich bewertet. Die Antwort ist durch eine Grammatik festgelegt
     (Wertungen mit Gegenstand, Richtung, wörtlichem Beleg; Unsicherheiten Ironie, Zitat,
     Kontext; Klasse). Gewählt wird stets das wahrscheinlichste Wort, ohne Zufall.
   - Eine Wertung zählt nur, wenn ihr Beleg im Abschnitt steht (bis auf Groß- und
     Kleinschreibung und ein abweichendes Zeichen je zehn); angezeigt wird die Textstelle
     selbst. Erfundene Belege werden verworfen und gemeldet. Die Klasse folgt aus den geprüften
     Belegen, nicht aus der Behauptung des Modells.
   - Mehrere Abschnitte laufen gleichzeitig (gemeinsamer Anfang der Anleitung einmal
     berechnet). Gleiche Abschnitte werden einmal bewertet, unveränderte aus der letzten Analyse
     mit demselben Modell übernommen.
   - Kennung des Verfahrens: Prüfsumme der Modelldatei und Fassung der Anleitung. Eine erneute
     Analyse derselben Quellen ergibt dasselbe Ergebnis (Übernahme). Neu bewertet können
     Grenzfälle von der Hardware und davon abhängen, welche Abschnitte gleichzeitig laufen:
     Gemessen an 14 Sätzen wich gemeinsam gegenüber einzeln bei einem Satz die vom Modell
     behauptete Klasse ab, die aus den Belegen abgeleitete Klasse nicht.
   - Gemessen auf 4 Kernen ohne Grafikkarte: 37 Abschnitte in 154 Sekunden samt Start des
     Modells, also etwa 4 Sekunden je Abschnitt bei 8 gleichzeitigen und gut eine Stunde je
     1.000 Abschnitte. Vorausgesetzt wird ein
     Prozessor mit AVX2, FMA, F16C und BMI2 (Intel seit 2013, AMD seit 2015); sonst sagt die App das.

**Gemessene Güte (Referenzmessung, seit 0.7).** Damit Aussagen über die Zuverlässigkeit von
Anfang an möglich sind, ohne dass der Nutzer etwas bewerten muss, ist das Modell an Texten mit
bekannter Bewertung gemessen.

- **Seit 20.12.2026 drei Messungen.** Hauptmessung ist PotTS (Meinungen) (Sidarenka 2016, MIT):
  bewertet nach den Meinungen samt Gegenstand, die Fachleute markiert haben, also nach dem, was
  die App bewertet. Nur sie entscheidet über „belastbar“. PotTS mit der Bewertung der Fassung und
  GermEval 2017 stehen zum Vergleich in App und Bericht. Messpläne (vor der Messung committet),
  Gründe, alle Ergebnisse und Grenzen: [REFERENZMESSUNG.md](REFERENZMESSUNG.md).
- Ergebnis mit Qwen3 4B und Anleitung in Fassung 3 (im dritten Anlauf): Makro-F1 0,61
  (0,55–0,66), **belastbar**. Zum Vergleich PotTS mit der Bewertung der Fassung 0,57 (0,51–0,62),
  GermEval 2017 0,54 (0,48–0,59). Die Hauptmessung enthält nur eindeutige Fälle, und die
  Anleitung wurde an PotTS-Lerndaten abgestimmt; bei anderen Texten kann die Güte niedriger
  liegen.
- Die folgenden Punkte beschreiben die erste Messung an GermEval 2017; für PotTS gelten
  dieselben Regeln.
- Datensatz: GermEval 2017 (Wojatzki, Ruppert, Holschneider, Zesch, Biemann), Lizenz
  CC BY 4.0: Tweets und Beiträge aus sozialen Medien über die Deutsche Bahn, Test- und
  Entwicklungsdaten. Die Lerndaten des Datensatzes dienen nur der Fehlersuche.
- Auswahl: als relevant markierte Texte, die die App als genau einen Abschnitt liest, ohne
  doppelte und ohne widersprüchlich bewertete; daraus mit festem Startwert je 100 positive,
  neutrale und negative. Ablauf wie in der App (bis 256 Abschnitte je Anfrage); Fehler zählen
  als „nicht beurteilbar“.
- Werkzeug: `kern/examples/referenz_messen.rs`. Ergebnis mit Prüfsummen der Dateien in
  `kern/daten/referenz/germeval2017.json`; die Texte selbst kommen nicht ins Repository.
- Gütemaß: Makro-F1 über die drei Klassen des Datensatzes mit 95-%-Intervall aus 2000
  Bootstrap-Stichproben (Perzentile, fester Startwert), Übereinstimmung mit Wilson-Intervall,
  F1 je Klasse, Verwechslungen. Sagt das Modell „gemischt“ oder „nicht beurteilbar“, ist das ein
  Fehler bei der richtigen Klasse.
- **Belastbar** ist ein Modell, wenn die Messung mindestens 30 Texte umfasst und die untere
  Grenze des Makro-F1 mindestens 0,50 beträgt (Raten bei drei gleich großen Klassen: etwa 0,33).
  Sonst ist jede Analyse damit eine Vorschau. Die Schwelle wird nicht nachträglich gesenkt, die
  Stichprobe nicht nachträglich geändert.
- Ergebnisse an derselben Stichprobe:

  | Modell | Makro-F1 (95 %) | Übereinstimmung (95 %) | F1 positiv / neutral / negativ | sagt „neutral“ |
  |---|---|---|---|---|
  | Qwen3 4B, Anleitung 3 (20.12.2026, in der App) | 0,54 (0,48–0,59) | 53 % (48–59 %) | 0,46 / 0,52 / 0,65 | 144 von 300 |
  | Qwen3 4B, Anleitung 2 (19.12.2026) | 0,55 (0,49–0,60) | 54 % (49–60 %) | 0,47 / 0,53 / 0,65 | 140 von 300 |
  | Qwen3 1.7B (18.12.2026, Vergleich) | 0,38 (0,32–0,44) | 40 % (34–45 %) | 0,26 / 0,46 / 0,42 | 197 von 300 |

  Die Intervalle von 4B und 1.7B überschneiden sich nicht: Qwen3 4B ist deutlich genauer. Als
  GermEval noch die Hauptmessung war, lag seine untere Grenze mit 0,49 knapp unter der Schwelle.
  Die Anleitung in Fassung 3 ändert an GermEval praktisch nichts. Die Zeiten der Messung (4B: 2125 Sekunden) taugen
  nicht zum Vergleich der Geschwindigkeit, weil nebenher anderes lief.
- Grenzen der Messung: Die Bewertungen in GermEval beziehen sich auf die Bahn und werten auch
  sachliche Nachrichten, etwa über einen WLAN-Test in der S-Bahn, als positiv; die App zählt
  nur ausdrückliche Wertungen mit Beleg. Qwen3 4B hält 51 der 100 positiv bewerteten Texte für
  neutral (Qwen3 1.7B: 74). Eine Durchsicht bei 1.7B zeigte beides: Nachrichten ohne Wertung
  (Fehler im Maßstab) und übersehenes Lob in Stichworten ohne ganzen Satz (Fehler des Modells).
  Bei anderen Textsorten kann die Güte abweichen. Ob das Modell diese Texte beim Training
  gesehen hat, ist nicht bekannt.
- Ändern sich Modell, Anleitung oder Grammatik, steigt `ANLEITUNG_FASSUNG`, und ein Test
  verlangt eine neue Messung, bevor die App wieder eine Güte nennt.

**Training (seit 0.13.1; in 0.13 „Stimmungs-Check“, vorher „Prüfen“ seit 0.4).** Steht unten in
der Seitenleiste rechts neben dem Zahnrad, als Karte „Training · Modell verbessern“ mit dem
Tagesring. Ein kurzes Spiel mit Karten, das
Analysen vollständiger macht und der App den Maßstab des Nutzers beibringt, ohne Vorkenntnisse
(`kern/src/stimmungscheck.rs`, `kern/src/entscheidung.rs`):

- Eine Runde hat fünf Karten mit drei großen Tasten (Lob, Neutral, Kritik), dazu „Beides“ und
  „Weiß nicht“. **Strittige Stellen** aus den eigenen Analysen kommen zuerst: Die Antwort
  entscheidet die Stelle („von dir entschieden“); sie zählt in den Anteilen mit, die
  Verfahrensurteile bleiben im Projekt erhalten, und Zurücknehmen stellt den alten Stand genau
  wieder her. **Abgleiche** sind blind bewertete Stichproben (feste Reihenfolge aus der
  Prüfsumme von Projekt und Text); sie ändern kein Ergebnis und ergeben die Übereinstimmung mit
  Wilson-Intervall. **Übungskarten** sind 22 ausgedachte Sätze mit Erklärung nach den Regeln der
  App. Tagesziel fünf Karten, Serie über Tage, sieben Stufen. Der Spielstand enthält keine Texte.
- **Mit deinen Beispielen:** Bewertungen des Nutzers werden zu Beispielen. Ab fünf Beispielen
  lesen im Sorgfaltsmodus beide Modelle die Stellen, die strittig geblieben sind, noch einmal,
  mit bis zu acht ähnlichsten Beispielen (höchstens drei je Klasse) in der Anleitung und ohne
  Nachdenken. Nur bei Einigkeit gilt ihr Urteil („mit deinen Beispielen entschieden“); eine
  Antwort des Nutzers geht immer vor. Das läuft am Ende jeder Analyse und auf Wunsch für fertige
  Analysen („Nachrechnen“), mit eigenem Zwischenspeicher.
- **Warum die Messung gültig bleibt:** Entscheidungen und Beispiel-Urteile betreffen nur
  Stellen, die das gemessene Verfahren offengelassen hat; sein Urteil bei allen anderen Stellen
  ist unverändert. Berichte nennen, wie viele Stellen der Nutzer oder seine Beispiele entschieden
  haben, und dass diese Urteile nicht zur Messung gehören. Die Übereinstimmung mit dem Nutzer
  vergleicht nur mit Verfahrensurteilen. Die Treffsicherheit der Beispiele misst die App getrennt
  an blinden Abgleichen bei Stellen, die sie mit Beispielen entschieden hat.
- **Bewusst anders als ursprünglich geplant:** Statt „Profi-Karten“ mit dem Urteil der
  Fachleute gibt es Übungskarten mit eigenen Sätzen, denn Texte aus den Datensätzen dürfen nicht
  in die App (Datenschutz, Rechte). Und statt eines nächtlichen Selbsttests an den Fachurteilen
  gilt: Beispiele entscheiden nur, was das Verfahren offenließ, und ihre Güte wird am Nutzer
  gemessen und getrennt ausgewiesen.

**Nicht mehr in der App (seit 0.7):** das eigene Modell (logistische Regression aus eigenen
Bewertungen, 0.6), Qwen3 1.7B und die Demo-Wortliste (eigene GGUF-Dateien sind seit 0.11
wieder möglich). Grund: Das eigene Modell braucht Hunderte Bewertungen von Hand, bevor es
brauchbar wird; das widerspricht dem Ziel „sofort einsatzbereit“.

**Gegenstände** (in der App „Themen“) nennt das Sprachmodell zu jedem Beleg. Der Kern vereinheitlicht
die Namen, bevor er zählt: Artikel fallen weg („Das Café am Ufer“ und „Café am Ufer“ sind ein Thema),
das Adjektiv steht so, wie es ohne Artikel heißt („das vegane Angebot“ wird „veganes Angebot“; das
Geschlecht verrät der Artikel im Text, Mehrdeutiges bleibt, wie das Modell es schreibt), und
Wortformen desselben Nomens zählen zusammen („Preis“ und „Preise“), ebenso „alte Brücke“ und
„Brücke“, wenn das Adjektiv nichts unterscheidet; kommt auch die „neue Brücke“ vor, bleiben alle
getrennt. Klasse und Beleg ändern sich dadurch nie. Ohne Sprachmodell gilt eine Näherung über
großgeschriebene Wörter mitten im Satz.

## 6. Ansichten und Bericht

| Ansicht | Zeigt | Wissenschaftliche Absicherung |
|---|---|---|
| Bericht | wörtlich das HTML des Exports (`kern::bericht::html_fuer_app`, in einem Shadow-Baum), daneben ein mitlaufendes Inhaltsverzeichnis | Wortlaut aus `kern::erzaehlung` für alle Formate; natürliche Häufigkeiten auf Zehntel gerundet, Spanne nach außen gerundet; Tacho ohne Schulnote: Zeiger = Saldo, Bogen = 95-%-Intervall (MOVER), Gesicht folgt derselben Regel wie die Antwort |
| Themen | Blasen: Fläche nach Nennungen, Farbe nach Saldo; ein Klick zeigt die Textstellen dazu. Darunter die Wortwolke: worüber (dunkel) und wie (farbig) geschrieben wird | Einzelnennungen zunächst ausgeblendet, Näherung benannt, Tabellen; in der Wolke Themen und wertende Wörter getrennt ausgewählt, je ab 2 Textstellen, höchstens 28 und 12; farbig nur wertende Wörter, Nomen und Namen nie, damit keine Person bewertet wird; feste Anordnung |
| Textstellen | Text mit eingefärbten Stellen und unterstrichenen Belegen, Begründung je Stelle | Belege mit Lage im Text, Verneinung ausgewiesen |
| Quellen | Karten mit Datum, Mischung und Hinweisen; Zeitraum der Quellen und Stichtag | Herkunft des Datums genannt (veröffentlicht, von Hand, je Zeile), Prüfsummen |

Das Training einer Analyse hat keinen eigenen Reiter; es öffnet sich aus dem Bericht („Selbst
entscheiden“) und aus dem Menü. Bis 0.13 gab es sieben Reiter; Übersicht und Verlauf zeigten
dasselbe wie der Bericht, nur anders formuliert.

Berichte für Leser ohne Vorwissen: zuerst „Worum es geht“ (was in den Quellen steht), dann wie
darüber geschrieben wird (Antwort mit Tacho, kurzer Text, Kacheln, Was gut ankommt, Was kritisiert
wird, Wo die Texte uneins sind, Stimmen, Wortwolke), die Quellen als Karten und zuletzt
„Einzelheiten“ in Boxen zum Aufklappen (Quelle für Quelle, Zeit, Wie sicher ist das?, Kurz erklärt,
genaue Zahlen, Methode und gemessene Güte, Fachbegriffe, Prüfsummen). Kein Bericht nennt Modelle
oder Programme; das ist eine Angabe zum System und steht in der App.

**„Worum es geht“** (seit 0.15, `kern::zusammenfassung`) schreibt als einziger Teil das
Sprachmodell. Damit nichts Erfundenes hineinkommt, arbeitet es in Schritten:

1. **Lesen:** Die Sätze der Quellen werden durchgezählt, die älteste Quelle zuerst, Quellen ohne
   Datum zuletzt, damit die Geschichte vorn beginnt. Bis 12.000 Zeichen zusammen schreibt das
   Modell direkt nach ihrem Wortlaut. Längere Quellen liest es in Stücken von höchstens 6000 Zeichen
   (höchstens 40 Stücke, gleichmäßig verteilt; der Bericht sagt es dann) und notiert Aussagen, jede
   mit den Nummern ihrer Sätze. Fehlt die Nummer oder eine Zahl der Aussage in der Quelle, fällt sie
   weg. Belege sind Satznummern und keine abgeschriebenen Zitate, weil Modelle beim Abschreiben Fehler
   machen.
2. **Schreiben:** Daraus entstehen Schlagzeile, Einstieg, Eckdaten und zwei bis vier Kapitel. Jeder
   Satz nennt die Stellen, auf denen er beruht.
3. **Prüfen:** Zahlen und Zitate vergleicht die App nach festen Regeln mit den Textstellen, den
   Inhalt im Sorgfaltsmodus das zweite Modell. Ein nicht belegter Satz bekommt eine neue Fassung,
   die wieder geprüft wird; bleibt sie unbelegt, entfällt er.

Der Teil ist der erste Schritt jeder Analyse und erscheint in der App, während die Auswertung noch
rechnet. Er gilt nur für genau die gelesenen Quellen (Prüfsummen). Scheitert er, läuft die
Auswertung weiter; er lässt sich später nachholen. Wie oft die Prüfung einen falschen Satz
übersieht, ist nicht gemessen; deshalb steht unter dem Text, dass ihn eine KI geschrieben hat.

Alle anderen Sätze entstehen nach festen Regeln aus den gezählten Ergebnissen, ohne Sprachmodell:
gleiche Daten, gleicher Text, keine erfundenen Aussagen. Den Wortlaut des vorderen Teils berechnet
`kern::erzaehlung` einmal für alle Formate. **HTML** als eine einzige Datei ohne Skripte und ohne
externe Adressen, mit eingebetteter Open Sans, hell und dunkel, auch auf dem Handy lesbar;
**PDF** mit Typst (Apache-2.0) und Titelblatt; **JPEG** als Kurzfassung (vorderer Teil, 1080
Pixel breit, mit Typst gesetzt); **Text** als Markdown. Dazu das Ergebnis je
Beitrag als **CSV** (Semikolon, UTF-8 mit BOM, geschützt gegen Formeln), damit es sich in Excel
oder LibreOffice weiterrechnen lässt.

**Zeitraum der Quellen** (seit 0.14): Der Analysezeitraum ist die Zeit, aus der die Texte stammen,
vom frühesten bis zum spätesten Datum. Er ist weder die Zeit, von der die Texte handeln (ein Artikel
von 2024 über 1863 zählt zu 2024), noch der Tag der Analyse. Das gilt für drei Tage um ein
Fußballspiel genauso wie für 160 Jahre über Abraham Lincoln:

- **Datum je Quelle:** aus der Seite, dem Dokument oder der Datumsspalte einer Tabelle, sonst von
  Hand. Es kann einen Tag, einen Monat oder nur ein Jahr nennen (`2026-05-14`, `2026-05`, `1863`);
  der Zeitraum ist so grob wie das gröbste Datum. Änderungen brauchen keine neue Analyse.
- **Einheit** im Verlauf: die feinste von Tag, Woche (ISO), Monat, Jahr, Jahrzehnt und Jahrhundert,
  die zu allen Daten passt, höchstens 40 Plätze braucht und im Mittel mindestens 10 eingeordnete
  Textstellen je belegtem Zeitraum hat.
- **Lücken:** Ab drei leeren Zeiträumen in Folge ist die Achse unterbrochen. Was zwischen zwei
  Unterbrechungen liegt, ist ein **Zeitabschnitt**; der Bericht vergleicht sie.
- **Stichtag** (freiwillig): ein benanntes Ereignis, das die Texte in „davor“ und „ab dann“ teilt.
  Zu grobe Daten zählen zu keiner Seite.
- **Ohne Datum** zählt eine Quelle im Ergebnis mit und fehlt nur im Verlauf; der Bericht sagt es.

Gruppen kommen aus der Gruppenspalte einer Tabelle; mehr als 12 werden zu „Übrige“ zusammengefasst.
Personen sind keine Gruppen: Der Dialog sagt das ausdrücklich.

**Einzelbilder** (PNG, mit Typst gesetzt): ein Teaserbild 1200 × 630 (Titel, Tacho, Antwort,
Saldo mit Intervall, Wortwolke) und jede Grafik einzeln; jedes Bild trägt Analyse, Datum und
Programm, bei nicht belastbarem Verfahren den Vermerk „Vorschau“. Tacho und Wortwolke entstehen
im Kern als SVG mit den Umrissen der Buchstaben (Open Sans, OFL-1.1), damit sie in App, HTML,
PDF und Bildern gleich aussehen. Open Sans ist die einzige Schrift in App, Berichten und Bildern.

Später: Datum aus Feeds.

## 7. Aufbau der Software

| Teil | Technik | Lizenz der Bausteine |
|---|---|---|
| Oberfläche | Svelte 5, TypeScript, D3 | MIT, ISC |
| Daten | Rust-Crate `sentiment-datum`: Tage, Monate und Jahre lesen, vergleichen, benennen | eigene |
| App-Rahmen | Tauri 2 (WebView2 unter Windows, WebKitGTK unter Linux) | MIT, Apache-2.0 |
| Analysekern | Rust-Crate `sentiment-kern`, ohne Oberfläche testbar | eigene |
| Einlesen | Rust-Crate `sentiment-einlesen`: pdf-extract, quick-xml, zip, scraper, ureq mit rustls, calamine, csv | MIT, Apache-2.0, ISC, Unlicense |
| PDF-Bericht und Bilder | Rust-Crate `sentiment-pdf`: Typst und typst-render mit eingebetteter Open Sans; JPEG über image | Apache-2.0, OFL-1.1, MIT |
| Tacho und Wortwolke | im Kern: ttf-parser (Umrisse und Unterschneidung), rust-stemmers (Grundformen) | MIT, Apache-2.0, BSD-3-Clause |
| Texterkennung und Abschrift | eigener Prozess `sentiment-erkennung`, ein Auftrag je Prozess (JSON-Zeilen): Tesseract 5.5.5 und Leptonica über tesseract-rs (fest gebaut, Modell `deu` eingebaut), hayro rastert PDF-Seiten, symphonia und rubato lesen Ton, whisper.cpp über whisper-rs mit Silero VAD | Apache-2.0, BSD-2-Clause, MIT, MPL-2.0; Modelle Apache-2.0 und MIT |
| Sprachmodell | eigener Prozess `sentiment-sprachmodell`: llama.cpp über llama-cpp-2, gebaut für AVX2, FMA, F16C und BMI2, unter Windows mit fest eingebundener C-Laufzeit; Modelle werden nicht mitgeliefert, sondern bei Bedarf geladen | MIT, Apache-2.0; Modelle Apache-2.0 |
| Ablage | je Projekt ein Ordner im Datenordner der App mit `projekt.json`, `originale/` und `eingang/` (geholte Webseiten und Tabellen vor dem Übernehmen, beim Start nach einem Tag entfernt), atomar und mit Schreiben auf die Platte gespeichert | eigene |
| Installationspakete | EXE (NSIS) für Windows, DEB und RPM für Linux | |
| Prüfungen | Rustfmt, Clippy, Tests, svelte-check, Lizenzprüfung (cargo-deny und npm) | |

## 8. Einsatzgrenzen

Bewertet wird die in Texten ausgedrückte Haltung, nicht Menschen. Die App erkennt keine
Gefühle, bewertet keine Personen und erstellt keine Kennzahlen je Person. In Abschriften
werden Sprechende nicht unterschieden; kommt das später dazu, heißen sie nur Person A, B …
Die Stimme selbst wird nicht ausgewertet, nur der abgeschriebene Text. Das hält die App aus den Hochrisiko-Bereichen der
KI-Verordnung heraus und steht in jedem Bericht.

## 9. Lizenz und Weitergabe

- Nur Bausteine mit Lizenzen, die jede Nutzung erlauben, auch eine kommerzielle, und ohne
  Copyleft (GPL verträgt sich nicht mit der nichtkommerziellen Lizenz der App); geprüft in jeder
  CI-Prüfung.
- MPL-2.0 (einige Bausteine von Tauri) ist erlaubt, weil sie nur je Datei gilt; diese Bausteine
  werden nicht verändert.
- Lizenzhinweise der fremden Bausteine stecken in jedem Paket: „Über die App“ zeigt sie mit
  Lizenztext und Quelle. `werkzeuge/hinweise/hinweise.mjs` erzeugt sie beim Bauen der Oberfläche
  aus den Rust-Crates der drei Programme (Linux und Windows), den npm-Modulen im Bundle und einer
  festen Liste für C/C++ und eingebaute Daten: llama.cpp mit seinen mitgelieferten Teilen,
  whisper.cpp, Tesseract, Leptonica, der WebView2 Loader unter Windows, die Schriften in
  `pdf/schriften/` (OFL-1.1, Bitstream Vera), das Texterkennungsmodell `deu` (Apache-2.0) und
  Silero VAD (MIT). Fehlt einem Baustein der Lizenztext, bricht der Bau ab. Schriften unter GPL,
  etwa New Computer Modern, werden nicht eingebaut.
- **Linux:** Es gibt ein Debian- und ein RPM-Paket. Beide nutzen die Bibliotheken des Systems und
  verlangen nur GTK 3 und WebKitGTK 4.1; es werden keine fremden Systembibliotheken weitergegeben.
  Ein AppImage gibt es nicht: Es brächte rund 170 davon mit, viele unter LGPL.
- **Windows:** das Installationsprogramm (EXE, nur für das eigene Benutzerkonto). Es ist nicht
  signiert: Aus dem Browser geladen warnt SmartScreen, über den Installationsbefehl in der Regel
  nicht; die „intelligente App-Steuerung“ von Windows 11 kann es ganz blockieren. Das README sagt das
  offen. Später vielleicht auch kostenlos über den Microsoft Store, der Pakete selbst signiert.
- **Installieren per Befehl:** eine Zeile für PowerShell (`installieren.ps1`) oder das Terminal
  (`installieren.sh`). Die Skripte laden das Paket der neuesten Veröffentlichung, prüfen die
  SHA-256 und installieren es. Die Prüfsumme schützt vor beschädigten Dateien, nicht vor einem
  gekaperten Konto, denn sie liegt am selben Ort; dagegen hilft erst eine Signatur.
- **Veröffentlichen:** Der Rechteinhaber startet den Ablauf „Veröffentlichen“ auf `main`. GitHub baut
  die Pakete, prüft die Installationsbefehle unter Windows und auf mehreren Linux-Systemen und
  veröffentlicht erst dann ([ENTWICKELN.md](ENTWICKELN.md)).
- **Updates:** denselben Befehl noch einmal ausführen. Die App sucht nicht selbst nach Updates und
  meldet nichts nach Hause.
- **Lizenz:** frei für nichtkommerzielle Nutzung, auch in Schulen, Hochschulen, gemeinnützigen
  Organisationen und Behörden, unter der PolyForm Noncommercial License 1.0.0
  ([LICENSE.md](../LICENSE.md), deutsch erklärt in [LIZENZ.md](../LIZENZ.md)). Kommerzielle Nutzung nur
  mit vorheriger Erlaubnis. Kein Verkauf: keine Testfassung, keine Lizenzprüfung, kein Konto. Der
  Quelltext ist einsehbar, aber nicht „Open Source“. Einzelheiten: [LIZENZMODELL.md](LIZENZMODELL.md).

## 10. Bisherige Fassungen

| Fassung | Inhalt |
|---|---|
| 0.1 | Grundgerüst: Projekte, Text und Textdateien, Demo-Analyse, vier Ansichten, HTML- und Textbericht, CI |
| 0.2 | Eingaben: PDF, DOCX, ODT, HTML, Webseiten und Dateien per Adresse mit § 44b-Prüfung, Hineinziehen von Dateien (fertig) |
| 0.3 | Tabellen (CSV, XLSX, XLS, ODS) mit Spaltenwahl, Verlauf über die Zeit, Vergleich von Gruppen, PDF-Bericht, Ergebnis als CSV (fertig) |
| 0.4 | Lokales Sprachmodell zuschaltbar, Prüfansicht für Trainingsbeispiele (fertig) |
| 0.5 | Bilder und gescannte PDFs mit Texterkennung, Audio und Video mit Abschrift (fertig) |
| 0.6 | Eigenes Modell: Training, Prüfdatensatz, gemessene Güte, Vergleich, Umschaltung (fertig, in 0.7 wieder entfernt) |
| 0.7 | Vereinfachung: ein Modell (Qwen3 4B), Laden mit einem Klick beim ersten Start, Referenzmessung an GermEval 2017, Prüfen freiwillig (fertig) |
| 1.0 | Lizenzhinweise und Handbuch in der App, Linux als Debian- und RPM-Paket (fertig) |
| 0.8 | Durchsicht: Lesemodus für Webseiten, Saldo mit 95-%-Intervall, nach außen gerundete Grenzen, Hinweis auf typische Fehler des Modells, sichereres Holen aus dem Netz, Aufräumen beim Start (fertig) |
| 0.9 | Wortwolke, Stimmungstacho, Kopf der Berichte wie eine Blogkarte, Teaserbild und Grafiken als PNG (fertig) |
| 0.10 | Gestaltung: Open Sans und ein Gestaltungssystem für App und Berichte, Berichte für Leser ohne Vorwissen (Geschichte vorne, Einzelheiten hinten), Kurzfassung als JPEG, Projekte in der Seitenleiste mit Ziehen und Menüs, schmale Fenster (fertig) |
| 0.11 | Name „Sentimental“, Modellwahl aus sechs Modellen (Qwen, Gemma, Ministral) mit Messung je Modell, eigene GGUF-Dateien, Einstellungen mit Modellverwaltung und Updates, Seitenleiste nur mit Zahnrad unten, Wortwolke füllt die Fläche, hell und dunkel mit gleicher Anordnung (fertig) |
| 0.12 | Sorgfaltsmodus: zwei starke Modelle prüfen sich gegenseitig, strittige Abschnitte bleiben strittig; Standard für belastbar (80 %, untere Grenze 75 %, Abdeckung 70 %); Analyse im Hintergrund mit Schritten, Restzeit und Fortsetzen; frühere Modelle aus dem Katalog genommen (fertig) |
| 0.13 | Stimmungs-Check: Karten mit Tagesziel, Serie und Stufen; strittige Stellen selbst entscheiden, blinde Abgleiche, Übungskarten; strittige Stellen mit deinen Beispielen nachrechnen (fertig) |
| 0.13.1 | Der Stimmungs-Check heißt „Training · Modell verbessern“ und steht unten in der Seitenleiste rechts neben dem Zahnrad (fertig) |
| 0.14 | Bericht als lesbarer Text mit Vorbehalt, Zeitraum der Quellen und Stichtag, vier Reiter (fertig) |
| 0.14.1 | Erste öffentliche Fassung: Quelltext einsehbar, Installation per Befehl unter Windows und Linux, Lizenz deutlicher erklärt, Anfragen zur kommerziellen Nutzung über ein Formular |
| 0.15.0 | Berichte beginnen mit „Worum es geht“: Zusammenfassung der Quellen, Satz für Satz an ihnen geprüft; Einzelheiten in Boxen zum Aufklappen; keine Modellnamen mehr in Berichten (fertig) |

## 11. Offene Punkte

- **Modellgüte:** Der Sorgfaltsmodus trifft 79 % (95 %: 72–85 %) und verfehlt den Standard
  knapp; Analysen gelten als vorläufig. Sachliche Texte erkennt er am schwächsten (39 von 62),
  und die zweite Stufe brach fast immer an der Grenze von 1024 Token ab. Ein neuer Anlauf braucht
  eine neue, unabhängige Referenz, denn alle negativen Konsens-Tweets aus PotTS sind verbraucht.
  Denkbar: ein eigener, von zwei Menschen bewerteter Prüfsatz und eine zweite Stufe mit längerem
  Nachdenken, beides nach einem vorab committeten Messplan. Das Training (seit 0.13) sammelt
  Bewertungen eines Nutzers; für einen Prüfsatz bräuchte es zwei unabhängige Bewertungen je Text
  und eine Freigabe der Texte.
- Mindestausstattung: 16 GB Arbeitsspeicher, etwa 36 GB Platz (SSD empfohlen), nur CPU.
  Grafikkarten (Vulkan, CUDA) würden den Sorgfaltsmodus deutlich beschleunigen; später, wenn
  Messungen auf Nutzerrechnern es rechtfertigen.
- **Code-Signatur:** Ohne sie warnt Windows bei Downloads aus dem Browser.

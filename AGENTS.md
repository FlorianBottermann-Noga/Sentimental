# Arbeitsregeln für dieses Repository

Diese Regeln gelten für alle, die hier mitarbeiten, auch für KI-Agenten.

## Grundsätze

- **Goldene Regel:** einfach, minimalistisch, leicht verständlich, unterhaltsam und trotzdem
  wissenschaftlich korrekt (siehe `docs/KONZEPT.md`, Abschnitt 2). Jede neue Ansicht und jeder
  Bericht wird daran gemessen.
- Keine Zahl ohne Unsicherheit, keine Bewertung ohne Beleg, kein nicht belastbares Verfahren
  ohne Kennzeichnung als Vorschau.
- Einsatzgrenzen: Texte bewerten, nicht Menschen. Keine Gefühlserkennung, keine Kennzahlen je
  Person, Sprecher nur als Person A, B …

## Code

- Bezeichner deutsch ohne Umlaute (`gegenstaende`), Texte für Nutzer mit Umlauten.
- Fachliches gehört in `kern/` (Analyse und Berichte) und `einlesen/` (Dateien, Tabellen und
  Netz), beide testbar ohne Oberfläche, nicht in `src-tauri/` oder `src/`. `pdf/` setzt nur den
  Typst-Quelltext, den `kern/` schreibt.
- Abrufe aus dem Netz nur über `einlesen::netz`: Dort wird der Nutzungsvorbehalt (§ 44b UrhG)
  geprüft. Diese Prüfung wird nicht umgangen oder abgeschwächt. Anfragen tragen keine
  persönlichen Daten.
- Einzige Ausnahme von der Vorbehaltsprüfung: `einlesen::netz::modell_laden` für die
  Sprachmodelle des Katalogs (`kern::sprachmodell::KATALOG`) und die Abschriftmodelle
  (`einlesen::erkennung::ABSCHRIFTMODELLE`), dazu `einlesen::netz::modell_fassung` für „Auf
  Updates prüfen“. Diese Dateien werden nicht analysiert, sondern ausgeführt; erlaubt sind nur
  Adressen unter `https://huggingface.co/`, und zwar im offiziellen Repository des Herstellers
  oder in einem dieser beiden Repositorys der Entwickler der eingebauten Laufzeiten:
  `ggml-org/Qwen3.6-35B-A3B-GGUF` (llama.cpp) und `ggerganov/whisper.cpp` (Abschriftmodelle).
  Weitere Quellen nur mit Zustimmung des Rechteinhabers. Die App nennt die Quelle, wie sie ist,
  und gibt eine umgewandelte Datei nicht als Datei des Herstellers aus. Geladen wird immer mit
  Prüfsumme und Größe: im Katalog fest (Commit, SHA-256), beim Update die im selben Repository
  veröffentlichte SHA-256. Neue Katalogmodelle nur mit Lizenzen, die jede Nutzung erlauben,
  auch eine kommerzielle (bisher Apache-2.0 und MIT); Lizenz vorher am Modell selbst prüfen.
- Sprachmodell (llama.cpp), Texterkennung (Tesseract) und Abschrift (whisper.cpp) laufen nur
  in eigenen Prozessen (`sprachmodell/`, `erkennung/`), nie in der App selbst: Ein Absturz in
  C++-Code reißt so die App nicht mit. Für die Entwicklung
  `cargo build -p sentiment-sprachmodell -p sentiment-erkennung`; zum Bündeln
  `node werkzeuge/prozesse-bereitstellen.mjs` und `--config src-tauri/tauri.prozesse.json`.
- Texterkennung und Abschrift melden ehrlich, was sie nicht sicher wissen: unsicher erkannte
  Wörter zählen, die Stelle in der Aufnahme nennen, verdächtige erfundene Sätze kennzeichnen.
  Sprechende werden nicht unterschieden oder benannt.
- Einfach bleibt einfach: Aktiv ist immer genau ein Verfahren. Angeboten wird nur, was den
  Standard der App erreicht oder ihm am nächsten kommt: heute der Sorgfaltsmodus
  (`kern::sorgfalt`, Gemma 4 26B-A4B und Qwen3.6 35B-A3B aus `kern::sprachmodell::KATALOG`).
  Seine beiden Modelle sind nur gemeinsam aktivierbar. Die Modelle bis 0.11 stehen in
  `FRUEHERE`: weiter nutzbar, wenn geladen, aber nicht mehr angeboten und nicht aktualisiert.
  Eigene GGUF-Dateien gehen weiter, sind nicht geprüft und gelten als Vorschau, ebenso
  aktualisierte Modelldateien bis zur neuen Messung. Die Demo-Wortliste dient nur den Tests.
- Lieber Zeit als ein schwaches Modell: Der Sorgfaltsmodus darf langsam sein (Minuten je
  Abschnitt), läuft im Hintergrund mit niedriger Priorität, sichert jede Antwort sofort im
  Zwischenspeicher der Analyse und setzt nach Abbruch dort fort. Schnelligkeit ist kein Grund,
  ein Modell unter dem Standard anzubieten.
- Der Standard (`guete::stufe`): **belastbar** bei Trefferquote ab 80 %, unterer Grenze des
  95-%-Intervalls (Wilson) ab 75 % und Abdeckung ab 70 % an der Hauptmessung, mindestens 30
  entschiedenen Texten; **vorläufig** ab 75 % Trefferquote; sonst **Vorschau**. Kein Modell unter
  75 % kommt in den Katalog. Strittige Abschnitte (die Modelle bleiben uneinig) zählen als „nicht
  beurteilbar“, werden aber als strittig benannt; es gibt keine Mehrheitsentscheidung. Die
  Hauptmessung ist PotTS (Konsens, MIT): Tweets, bei denen beide Fachleute unabhängig dieselbe
  Haltung markiert haben (`werkzeuge/potts_konsens.py`). Die Anleitung wird nur an Lerndaten
  abgestimmt, nie an den festen Stichproben. Messungen entstehen mit
  `kern/examples/sorgfalt_messen.rs` (frühere Modelle: `referenz_messen.rs`) nach einem vorher
  committeten Messplan (`docs/MESSPLAN-SORGFALT.md`, Ergebnisse in `docs/REFERENZMESSUNG.md`),
  die Ergebnisse liegen in `kern/daten/referenz/<Verfahren>/`, jede mit Namensnennung im Bericht.
  Schwellen werden nicht still gesenkt, Stichproben nicht nachträglich verändert und nicht zweimal
  verwendet, und ins Repository kommen keine Texte der Datensätze, nur die Ergebnisse.
- Ändert sich die Anleitung oder Grammatik des Sprachmodells, wird `ANLEITUNG_FASSUNG` erhöht.
  Die Fassung und die Prüfsumme des Modells gehören zur Kennung des Verfahrens: Alte Ergebnisse
  werden dann nicht übernommen, und die Referenzmessung gilt erst nach neuer Messung wieder
  (der Test `referenz::tests::messungen_gehoeren_zu_verfahren_der_app` erzwingt das). Ändert
  sich das Sorgfaltsverfahren selbst, wird `sorgfalt::FASSUNG` erhöht.
- Training und Beispiele (`kern::entscheidung`, `kern::stimmungscheck`): Bewertungen des
  Nutzers und Urteile mit seinen Beispielen entscheiden nur Abschnitte, die das gemessene
  Verfahren strittig gelassen hat; das Verfahrensurteil bleibt im Abschnitt erhalten und ist
  wiederherstellbar. Sie werden in App und Bericht als solche benannt und nie als Teil der
  Messung ausgegeben. Die Übereinstimmung mit dem Nutzer vergleicht nur mit Verfahrensurteilen.
  Übungskarten sind selbst geschriebene Sätze, nie Texte aus Datensätzen. Der Spielstand enthält
  keine Texte.
- Neue Abhängigkeiten nur mit Lizenzen, die jede Nutzung erlauben, auch eine kommerzielle, und
  ohne Copyleft (GPL verträgt sich nicht mit der nichtkommerziellen Lizenz der App);
  `deny.toml` und `werkzeuge/lizenzen-pruefen.mjs` dürfen dafür nicht gelockert werden, ohne
  dass der Rechteinhaber zustimmt.
- Das gilt auch für eingebaute Dateien wie Schriften (`kern/schriften/`), die die Lizenzprüfung
  nicht sieht: Lizenztext daneben legen, nichts unter GPL.
- Wortwolke und Tacho bewerten keine Menschen: In der Wortwolke sind nur klein geschriebene
  Wörter farbig, die in Belegen des Modells stehen (grün lobend, rot kritisch, violett beides);
  Nomen und Namen sind nie farbig, denn auch Namen von Personen können darin stehen. Die Regeln
  der Auswahl stehen im Kopf von `kern/src/wortwolke.rs` und in `wortwolke::METHODE` (Methode im
  Bericht); wer sie ändert, ändert beides. Hell und dunkel ist die Wolke dieselbe (eine
  Anordnung, nur andere Farben); die Farben stehen einmal in `kern/src/wortwolke.rs` und
  wortgleich in `src/app.css` (der Test prüft das). Das Gesicht im Tacho folgt derselben Regel wie die
  Schlagzeile (`Tendenz`), es gibt keine Schulnote.
- Lizenzhinweise: `werkzeuge/hinweise/hinweise.mjs` erzeugt sie beim `npm run build`; „Über die
  App“ zeigt sie. Neue C/C++-Quellen oder eingebaute Daten, die in keinem Crate-Wurzelordner
  liegen, kommen in die Liste `ZUSATZ`. Fehlt einem Baustein der Lizenztext, bricht der Bau ab;
  diese Prüfung wird nicht abgeschaltet.
- Das Handbuch steht in `docs/HANDBUCH.md` und erscheint so in der App (Hilfe, F1). Ändert sich
  die Bedienung, wird es mit angepasst. Es nutzt nur Überschriften, Absätze, Listen, **fett** und
  `Code`; mehr versteht `src/lib/handbuch.ts` nicht.
- Versionen fest angeben (npm exakt, Cargo mit `Cargo.lock`).
- Testdaten sind frei erfunden (`docs/beispiele/`, Namen wie Alex Beispiel, Adressen unter
  `example.org`). Keine echten Personen, Firmen oder Kundendaten.

## Gestaltung

- Eine Schrift überall: Open Sans (`kern/schriften/`, OFL-1.1) in App, Berichten, PDF und
  Bildern. Keine weitere Schrift, keine Systemschriften als Ersatz.
- Größen, Abstände, Radien und Farben der App stehen als Variablen in `src/app.css`
  (`--gr-…`, `--a1` bis `--a7`, `--rund…`). Komponenten nutzen diese Variablen statt eigener
  Pixelwerte; Schriftstärken nur 400, 600, 700 und 800.
- Grün, Rot, Violett und Grau bedeuten Lob, Kritik, gemischt und neutral. Andere
  Hervorhebungen (etwa gewählte Spalten) bleiben neutral (`--markiert`). Bedienelemente folgen
  dem Gestaltungssystem statt der Systemoptik: eigene Auswahllisten, Fokusrahmen nur bei
  Bedienung per Tastatur, keine einzelnen Wörter in der letzten Zeile (`text-wrap`).
- Vorne das Verständliche, hinten die Einzelheiten: Berichte beginnen mit „Worum es geht“ (was in
  den Quellen steht), dann folgen Antwort, Themen, Stimmen und Grafiken. Vergleiche, Methode, Güte
  und Fachbegriffe stehen unter „Einzelheiten“ in Boxen, die beim Öffnen des Berichts zu sind.
  Weggelassen wird dabei nichts, und auch die einfache Fassung nennt jede Zahl mit ihrer
  Unsicherheit.
- Berichte nennen keine Modelle, Programme oder Prüfsummen von Modellen
  (`kein_bericht_nennt_ein_modell`). Womit gerechnet wurde, zeigt die App über dem Bericht.
- Der Bericht ist in App und Export derselbe (`kern::bericht::html_fuer_app`); die Oberfläche baut
  keine zweite Fassung davon. Den Wortlaut liefert allein `kern::erzaehlung`, nach festen Regeln und
  ohne Sprachmodell, immer mit Vorbehalt („scheint“, „Lesart, kein Beweis“). Berichte sprechen
  niemanden an (kein „du“), denn Dritte lesen sie.
- Die einzige Ausnahme ist „Worum es geht“: Diesen Teil schreibt das Sprachmodell
  (`kern::zusammenfassung`). Dort steht nur, was belegt ist: Jeder Satz nennt seine Quellen, Zahlen
  und Zitate werden nach festen Regeln verglichen, der Inhalt vom jeweils anderen Modell. Was nicht
  belegt ist, fällt weg. Der Bericht sagt, dass eine KI den Teil geschrieben hat. Ändern sich die
  Anleitungen, steigt `FASSUNG`, und die Beispiele in `docs/beispiele/` werden mit
  `zusammenfassung_proben` neu gelesen.
- Anzeige: „Textstelle“, „Lob“, „Kritik“, „neutral“, „gemischt“, „nicht einordenbar“, „Thema“
  (`Klasse::anzeige`). `Klasse::name` steht in der gemessenen Anleitung und in Messdateien und wird
  nicht für die Anzeige geändert.
- Zeitraum heißt immer: aus welcher Zeit die Texte stammen, nicht wovon sie handeln
  (`kern::zeit`, `datum/`). Daten können Tag, Monat oder Jahr sein; nie genauer anzeigen, als die
  Angabe ist.
- Vier Reiter je Analyse: Bericht, Themen, Textstellen, Quellen. Weitere kommen nicht dazu.
- Begriffe in der Oberfläche: Eine **Analyse** ist eine Sammlung von Quellen mit Ergebnis (im
  Code `Projekt`, gespeichert als `projekt.json`). Ein **Projekt** bündelt Analysen in der
  Seitenleiste (im Code `Ordner`, gespeichert in `projekte/ordner.json`).
- Ziehen und Ablegen in der Seitenleiste läuft über Zeigerereignisse, nicht über HTML-Ziehen
  (unter Windows gesperrt, solange die App Dateien annimmt). Alles, was per Ziehen geht, geht
  auch über ein Menü mit der Tastatur.
- Fenster ab 640 Pixel Breite: Unter 900 Pixeln wird die Seitenleiste schmal und legt sich
  aufgeklappt über den Inhalt. Unten in der Seitenleiste stehen nur das Zahnrad „Einstellungen“
  (Modelle, Abschrift, Hilfe, „Über die App“) und rechts daneben die Karte „Training · Modell
  verbessern“ mit dem Tagesring. In der schmalen Leiste steht der Ring über dem Zahnrad. Weitere
  Einträge kommen dort nicht hin.
- Der Stimmungs-Check heißt in der Oberfläche, im Bericht und in der Doku „Training“ (bis 0.13
  „Stimmungs-Check“); im Code bleibt der Name `stimmungscheck` (Dateien, Befehle,
  `stimmungscheck.json`).
- Die App heißt „Sentimental“; Crates und Programme heißen im Code `sentiment-…`.

## Prüfen vor jedem Commit

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

```bash
npm run check && npm run build && npm run lizenzen && npm run schutz
```

`npm run schutz` (`werkzeuge/schutz-pruefen.mjs`) sucht nach E-Mail-Adressen, Schlüsseln,
Benutzerordnern, Metadaten in Bildern und toten Verweisen. Alles hier ist öffentlich: Findet die
Prüfung etwas, wird die Stelle bereinigt, nicht die Prüfung gelockert.

## Sicherheit und Rechte

- Keine Geheimnisse im Repository (Signaturschlüssel, Zertifikate, Zugangsdaten). Sie werden nie
  in einen Chat kopiert.
- Keine Prüfungen abschalten, keine Force-Pushes auf `main`.
- Rechte: © 2026 Florian Bottermann-Noga. Die App steht unter der PolyForm Noncommercial License
  1.0.0 (`LICENSE.md`, wortgleich mit der Zeile „Required Notice“; deutsch erklärt in `LIZENZ.md`).
- Lizenz (`docs/LIZENZMODELL.md`): frei für nichtkommerzielle Nutzung, kommerziell nur nach Anfrage
  per E-Mail oder über das Formular in diesem Repository. Kein Verkauf: keine Testfassung, keine Lizenzprüfung, keine
  Konten, keine Telemetrie; die App ist für alle gleich.
- Der Quelltext ist einsehbar, aber nicht „Open Source“. App, README und Doku nennen ihn nie so.
- Dieses Repository ist öffentlich, auch der Verlauf, die Issues und die Protokolle der Prüfungen:
  keine Kontaktdaten außer denen des Rechteinhabers aus `LIZENZ.md` › Kontakt (Entscheidung vom
  30. 12. 2026; die Prüfung erlaubt genau diese eine Mailadresse), keine internen Pläne, keine echten Texte oder Namen. Datensätze zum
  Messen werden weder zitiert noch über Kennungen einzelner Beiträge auffindbar gemacht.
- Commits des Rechteinhabers und seiner Agenten tragen als Autor und Committer nur dessen anonyme
  GitHub-Adresse (`…@users.noreply.github.com`), ohne weitere Adressen und ohne Links zu
  Chat-Sitzungen im Commit-Text.
- Veröffentlicht wird nur, wenn der Rechteinhaber den Ablauf „Veröffentlichen“ selbst startet
  (`docs/ENTWICKELN.md`). Vorher: Fassung erhöhen und `docs/NEUES.md` anpassen.
- Beiträge anderer nur mit der Zusage aus `CONTRIBUTING.md` („Rechte an Beiträgen“).

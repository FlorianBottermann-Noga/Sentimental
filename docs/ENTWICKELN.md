# Entwickeln

Für alle, die den Quelltext lesen, selbst bauen oder mitarbeiten wollen. Die App benutzen: siehe
[README](../README.md) und [Handbuch](HANDBUCH.md). Für den Quelltext gilt dieselbe
[Lizenz](../LIZENZ.md) wie für die App: frei nur für nichtkommerzielle Zwecke.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `kern/` | Analysekern in Rust: Datenmodell, Zerlegung, Sprachmodell-Anleitung und Auswertung, Statistik, Berichte |
| `datum/` | Datumsangaben mit Genauigkeit (Tag, Monat, Jahr) |
| `einlesen/` | Einlesen in Rust: Text, PDF, DOCX, ODT, HTML, Tabellen, Abruf aus dem Netz mit Vorbehaltsprüfung |
| `pdf/` | Bericht als PDF: setzt den Typst-Quelltext aus `kern/` mit eingebetteten Schriften |
| `sprachmodell/` | Modellprozess mit llama.cpp: liest Anfragen als JSON-Zeilen, antwortet in fester Grammatik |
| `erkennung/` | Erkennungsprozess: Texterkennung (Tesseract) und Abschrift (whisper.cpp, Silero VAD), ein Auftrag je Prozess |
| `src-tauri/` | Desktop-App (Tauri 2): Ablage der Projekte, Dateien, Befehle für die Oberfläche |
| `src/` | Oberfläche (Svelte 5, TypeScript, D3) |
| `docs/` | Handbuch, Konzept, Messungen, erfundene Beispieltexte |
| `werkzeuge/` | Hilfsskripte: Lizenzen, Schutzprüfung, Installationstests, Entwicklungs-Verknüpfung |
| `installieren.ps1`, `installieren.sh` | Installationsbefehle für Windows und Linux |

## Bauen und starten

Voraussetzungen: Rust (stabil), Node.js 22, unter Linux zusätzlich die Tauri-Pakete
(`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`, `libayatana-appindicator3-dev`,
`libssl-dev`, `patchelf`). Unter Windows genügt WebView2 (in Windows 10 und 11 enthalten).

```bash
npm ci
```

Sprachmodell, Texterkennung und Abschrift laufen in eigenen Programmen, die die App neben sich
sucht. Einmal bauen (braucht CMake und einen C++-Compiler, unter Linux zusätzlich `clang`; Tesseract
und Leptonica lädt der Bau selbst mit Prüfsumme):

```bash
cargo build -p sentiment-sprachmodell -p sentiment-erkennung
```

```bash
npm run tauri dev
```

Installationspakete bauen (unter Linux `.deb` und `.rpm`, unter Windows das Installationsprogramm):

```bash
node werkzeuge/prozesse-bereitstellen.mjs
```

```bash
npm run tauri build -- --config src-tauri/tauri.prozesse.json
```

## Prüfen

Dieselben Prüfungen laufen auf GitHub bei jedem Pull Request (Ablauf „Prüfen“):

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

```bash
npm run check && npm run build && npm run lizenzen && npm run schutz
```

```bash
cargo deny --locked check advisories licenses bans sources
```

## Ausprobieren

Ein Beispielbericht aus den erfundenen Texten in `docs/beispiele/`:

```bash
cargo run -p sentiment-kern --example beispielprojekt -- "Neue Stadtbibliothek" docs/beispiele/bibliothek-*.txt --html bericht.html > /dev/null
```

Zeigen, was die App aus einer Datei oder Adresse übernehmen würde:

```bash
cargo run -p sentiment-einlesen --example abrufen -- https://example.org/
```

Ein Sprachmodell an eigenen Sätzen ausprobieren (eine Zeile je Abschnitt):

```bash
cargo run --release -p sentiment-kern --example sprachmodell_messen -- target/release/sentiment-sprachmodell <modell.gguf> <abschnitte.txt>
```

Die Zusammenfassung der Quellen („Worum es geht“) mit echten Modellen schreiben lassen. Das Werkzeug
zeigt jede Frage und jede Antwort und übernimmt beim nächsten Mal alle Antworten, deren Frage gleich
geblieben ist (`-` statt des zweiten Modells: eines schreibt und prüft):

```bash
cargo run --release -p sentiment-kern --example zusammenfassung_proben -- target/release/sentiment-sprachmodell <gemma.gguf> <qwen.gguf> <antworten.jsonl> <projekt.json> --html bericht.html
```

Ein Projekt dafür schreibt `beispielprojekt` (oben) in die Standardausgabe.

## Messung wiederholen

Nötig nach jeder Änderung an Modellen, Anleitung, Grammatik oder Verfahren (Messplan in
[MESSPLAN-SORGFALT.md](MESSPLAN-SORGFALT.md), Ergebnis in [REFERENZMESSUNG.md](REFERENZMESSUNG.md)).
Zuerst die Konsens-Tabelle aus den beiden Fassungen des Korpus schreiben (Fassungen und Prüfsummen
stehen in `kern/daten/referenz/sorgfalt/potts-konsens.json`):

```bash
python3 -I werkzeuge/potts_konsens.py <PotTS master> <PotTS eexpression-revision> <konsens.tsv>
```

Dann je Durchgang ein Aufruf. Die Ausgaben enthalten Wörter aus den Tweets und gehören in einen
Ordner außerhalb des Repositorys; ein abgebrochener Aufruf setzt beim nächsten fort.

```bash
cargo run --release -p sentiment-kern --example sorgfalt_messen -- messen target/release/sentiment-sprachmodell <gemma.gguf> <konsens.tsv> <aus>/gemma-d1.jsonl --teil haupt --durchgang 1
```

Durchgang 2 mit `--durchgang 2`, Qwen mit seiner Datei, die zweite Stufe mit `--denken 1024
--kontext 16384 --nur <strittige.txt>`. `sorgfalt_messen auswerten … --strittig` schreibt die
strittigen Kennungen, `--tabelle` die Tabelle mit laufenden Nummern und ohne Text, und
`sorgfalt_messen referenz` daraus die Messung für die App. Die Messungen der früheren Modelle
(`referenz_messen`) bleiben in `kern/daten/referenz/<Kennung>/` und gelten für ältere Analysen weiter.

## Neueste Entwicklung testen

Eine Verknüpfung auf dem Desktop holt bei jedem Start den neuesten erfolgreichen Lauf des Ablaufs
„Bauen“, gleich von welchem Branch, installiert ihn und startet die App. Ohne Netz startet sie die
installierte Fassung. Sie braucht die GitHub CLI (`gh`) mit einem beliebigen GitHub-Konto, weil GitHub
Bauten nur nach einer Anmeldung herausgibt; das Skript hilft bei beidem.

Windows (PowerShell):

```powershell
$d = "$env:TEMP\Sentiment-Entwicklung.ps1"; irm https://raw.githubusercontent.com/FlorianBottermann-Noga/Sentimental/main/werkzeuge/entwicklungsstand/Sentiment-Entwicklung.ps1 -OutFile $d; powershell -NoProfile -ExecutionPolicy Bypass -File $d
```

Linux (Terminal):

```bash
wget -nv -O /tmp/sentiment-entwicklung.sh https://raw.githubusercontent.com/FlorianBottermann-Noga/Sentimental/main/werkzeuge/entwicklungsstand/sentiment-entwicklung.sh && bash /tmp/sentiment-entwicklung.sh
```

- Unter Windows installiert das Skript für das eigene Benutzerkonto, ohne Administratorrechte. Unter
  Linux nutzt es die Paketverwaltung und fragt bei jeder neuen Fassung nach dem Passwort.
- Bauten bleiben 14 Tage auf GitHub. Ist der neueste abgelaufen, stößt das Skript einen neuen Bau an
  (30 bis 60 Minuten); das geht nur mit Schreibrecht auf dieses Repository.
- Das Windows-Skript hält sich selbst aktuell. Dafür `$SkriptFassung` bei jeder Änderung erhöhen.
- Entfernen mit `-Entfernen` (Windows) oder `--entfernen` (Linux). Die Entwicklungsfassung nutzt
  dieselben Analysen und Modelle wie eine installierte App.

Analysen und Modelle liegen nur auf dem Rechner: unter Windows in
`%APPDATA%\io.github.florianbottermann-noga.sentimental`, unter Linux in
`~/.local/share/io.github.florianbottermann-noga.sentimental`.

## Veröffentlichen

Nur der Rechteinhaber.

1. Fassung erhöhen (`Cargo.toml`, `package.json`, `src-tauri/tauri.conf.json`),
   [NEUES.md](NEUES.md) anpassen und nach `main` bringen.
2. Unter „Actions“ den Ablauf **Veröffentlichen** öffnen und auf **Run workflow** klicken.

Den Rest macht GitHub: Es prüft den Quelltext, baut die Pakete, testet die Installationsbefehle unter
Windows und auf sieben Linux-Systemen und legt erst dann die Veröffentlichung an. Das dauert etwa eine
Stunde. Schlägt etwas fehl, wird nichts veröffentlicht. Ein Zugangsschlüssel ist nicht nötig.

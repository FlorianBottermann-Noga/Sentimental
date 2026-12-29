#!/usr/bin/env python3
"""PotTS (Konsens): Tweets, bei denen beide Fachleute unabhängig dieselbe Haltung markiert haben.

Entwicklerwerkzeug für die Sorgfaltsmessung (docs/MESSPLAN-SORGFALT.md). Liest die
Originalfassung des Potsdam Twitter Sentiment Corpus (Uladzimir Sidarenka, MIT,
https://github.com/WladimirSidorenko/PotTS) mit den Markierungen beider Fachleute und schreibt
eine Tabelle `kennung<TAB>klasse<TAB>text` für `referenz_messen --datensatz potts-konsens`.

Aufruf:
    python3 -I werkzeuge/potts_konsens.py <PotTS-Fassung für Fachperson 1> \
        <PotTS-Fassung für Fachperson 2> <ausgabe.tsv> [--stapel 1,2,…]

Fachperson 1 aus `master`, Fachperson 2 aus `eexpression-revision`, wie die README des Korpus
empfiehlt (Fassungen und Prüfsummen schreibt das Werkzeug in `<ausgabe.tsv>.json`). Gelesen werden
nur die Stapel 7, 8 und 9 (Entwicklungs- und Testdaten); an den übrigen wurde die Anleitung
verbessert. Mit `--stapel` andere Stapel, etwa die Lerndaten zum Ausprobieren des Werkzeugs.

Je Fachperson und Tweet:
- keine Markierung einer Meinung (Ebene `sentiment`): neutral;
- nur positive Meinungen: positiv; nur negative: negativ; beides: gemischt;
- Tweets mit einer als ironisch markierten Meinung (`sarcasm="true"`) oder einem Vergleich
  (`polarity="comparison"`) fallen weg, bei beiden Fachleuten.
Konsens: beide Fachleute kommen zur selben Klasse positiv, neutral oder negativ.
Der Text ist die Folge der Token mit Leerzeichen, wie in den übrigen Fassungen von PotTS.
"""
import hashlib
import json
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

STAPEL = ("7", "8", "9")
NS = "{www.eml.org/NameSpaces/sentiment}"


def sha256(pfad: Path) -> str:
    return hashlib.sha256(pfad.read_bytes()).hexdigest()


def xml(pfad: Path):
    """Liest eine Datei des Korpus; eigene Entitäten (DTD-Tricks) werden abgelehnt."""
    daten = pfad.read_bytes()
    if b"<!ENTITY" in daten:
        raise SystemExit(f"{pfad}: Entitätsdefinition, wird nicht gelesen")
    return ET.fromstring(daten)


def tweets(korpus: Path, name: str):
    """Kennungen und Token je Tweet, dazu die Zuordnung Token → Tweet."""
    worte = xml(korpus / "basedata" / f"{name}.words.xml")
    quelle = (korpus / "source" / f"{name}.xml").read_text(encoding="ascii")
    kennungen = re.findall(r'<tweet id="(\d+)"', quelle)
    folge, aktuell, zu_tweet = [], [], {}
    for w in worte:
        if w.text == "EOL":
            folge.append(aktuell)
            aktuell = []
            continue
        zu_tweet[w.get("id")] = len(folge)
        aktuell.append(w.text or "")
    if aktuell:
        folge.append(aktuell)
    if len(folge) != len(kennungen):
        raise SystemExit(f"{name}: {len(folge)} Tweets in den Token, {len(kennungen)} in der Quelle")
    return kennungen, folge, zu_tweet


def klassen(korpus: Path, name: str, zu_tweet: dict, anzahl: int):
    """Klasse je Tweet nach den Meinungen einer Fachperson; None = fällt weg."""
    datei = korpus / "markables" / f"{name}_sentiment_level.xml"
    richtungen = [set() for _ in range(anzahl)]
    weg = [False] * anzahl
    for m in xml(datei).iter(f"{NS}markable"):
        erstes = m.get("span").split(",")[0].split("..")[0]
        i = zu_tweet[erstes]
        p = m.get("polarity")
        if m.get("sarcasm") == "true" or p not in ("positive", "negative"):
            weg[i] = True
        else:
            richtungen[i].add(p)
    aus = []
    for r, w in zip(richtungen, weg):
        if w:
            aus.append(None)
        elif not r:
            aus.append("neutral")
        elif r == {"positive"}:
            aus.append("positiv")
        elif r == {"negative"}:
            aus.append("negativ")
        else:
            aus.append("gemischt")
    return aus


def fassung(pfad: Path) -> str:
    return subprocess.run(["git", "-C", str(pfad), "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()


def main():
    stapel = STAPEL
    if len(sys.argv) == 6 and sys.argv[4] == "--stapel":
        stapel = tuple(sys.argv[5].split(","))
    elif len(sys.argv) != 4:
        raise SystemExit(__doc__)
    eins, zwei, ausgabe = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    k1, k2 = eins / "corpus" / "annotator-1", zwei / "corpus" / "annotator-2"
    namen = sorted(p.name[: -len(".words.xml")] for p in (eins / "corpus" / "basedata").glob("*.words.xml") if p.name.split(".")[0] in stapel)
    # Nur Dateien, die beide Fachleute bearbeitet haben (Fachperson 1 hat einige ausgelassen).
    namen = [n for n in namen if (k1 / "markables" / f"{n}_sentiment_level.xml").exists() and (k2 / "markables" / f"{n}_sentiment_level.xml").exists()]
    zeilen, dateien, zaehler = [], [], {}
    for name in namen:
        kennungen, folge, zu_tweet = tweets(eins / "corpus", name)
        kennungen2, folge2, _ = tweets(zwei / "corpus", name)
        if kennungen != kennungen2 or folge != folge2:
            raise SystemExit(f"{name}: die beiden Fassungen haben verschiedene Tweets")
        a = klassen(k1, name, zu_tweet, len(folge))
        b = klassen(k2, name, zu_tweet, len(folge))
        for kennung, token, x, y in zip(kennungen, folge, a, b):
            schluessel = "weg" if x is None or y is None else (x if x == y else "uneinig")
            zaehler[schluessel] = zaehler.get(schluessel, 0) + 1
            if schluessel in ("positiv", "neutral", "negativ"):
                zeilen.append(f"{kennung}\t{schluessel}\t{' '.join(token)}\n")
        for pfad in (eins / "corpus" / "basedata" / f"{name}.words.xml", eins / "corpus" / "source" / f"{name}.xml", k1 / "markables" / f"{name}_sentiment_level.xml", k2 / "markables" / f"{name}_sentiment_level.xml"):
            dateien.append({"name": str(pfad.relative_to(eins if pfad.is_relative_to(eins) else zwei)), "sha256": sha256(pfad)})
    ausgabe.write_text("".join(zeilen), encoding="utf-8")
    info = {"fassung_fachperson_1": fassung(eins), "fassung_fachperson_2": fassung(zwei), "stapel": list(stapel), "teile": namen, "zaehlung": zaehler, "dateien": dateien}
    Path(str(ausgabe) + ".json").write_text(json.dumps(info, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(zaehler, ensure_ascii=False))


if __name__ == "__main__":
    main()

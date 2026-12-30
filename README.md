# Sentimental

**Worum geht es, und wie wird darüber geschrieben?** Sentimental liest Texte, fasst sie zusammen,
zeigt, was gelobt und was kritisiert wird, und macht daraus einen Bericht, den jeder versteht. Alles
läuft auf deinem eigenen Rechner, kein Text verlässt ihn.

Kostenlos für Privatleute, Schulen, Behörden und gemeinnützige Organisationen. Für Windows und
Linux, auf Deutsch.

![Ein Bericht: die Frage als Überschrift, darunter „Worum es geht“ mit Schlagzeile, den wichtigsten Angaben und der Geschichte in kurzen Kapiteln](docs/bilder/bericht.png)

## Installieren

**Windows 10 oder 11:** PowerShell öffnen (Startmenü, „PowerShell“ tippen), diese Zeile einfügen und
Enter drücken. Administratorrechte brauchst du nicht.

```powershell
irm https://raw.githubusercontent.com/FlorianBottermann-Noga/Sentimental/main/installieren.ps1 | iex
```

**Linux** (Ubuntu ab 22.04, Debian ab 12, Linux Mint ab 21, Fedora, openSUSE Tumbleweed): Terminal
öffnen, diese Zeile einfügen und Enter drücken. Das System fragt nach deinem Passwort.

```bash
curl -fsSL https://raw.githubusercontent.com/FlorianBottermann-Noga/Sentimental/main/installieren.sh | sh
```

Meldet das Terminal „curl: Befehl nicht gefunden“, nimm stattdessen diese Zeile:

```bash
wget -nv -O- https://raw.githubusercontent.com/FlorianBottermann-Noga/Sentimental/main/installieren.sh | sh
```

Der Befehl lädt die neueste Fassung, prüft ihre Prüfsumme und installiert sie. Wer lieber selbst
herunterlädt, findet die Dateien unter
[Releases](https://github.com/FlorianBottermann-Noga/Sentimental/releases/latest).

<details>
<summary>Windows blockiert die Datei?</summary>

Die App ist noch nicht digital signiert. Lädst du die EXE-Datei im Browser herunter, warnt Windows
beim Öffnen („Der Computer wurde durch Windows geschützt“); mit „Weitere Informationen“ und
„Trotzdem ausführen“ geht es weiter. Mit dem Befehl oben erscheint diese Warnung in der Regel
nicht. Ist in Windows 11 die „intelligente App-Steuerung“ eingeschaltet, kann sie die App ganz
blockieren.

</details>

## Was du brauchst

- einen 64-Bit-Prozessor von Intel oder AMD, ab etwa 2015
- 16 GB Arbeitsspeicher
- etwa 36 GB freien Platz, am besten auf einer SSD

Beim ersten Start lädt die App mit einem Klick zwei Sprachmodelle (zusammen etwa 35 GB). Danach
arbeitet sie ohne Internet; nur Webseiten holt sie, wenn du es möchtest.

## So geht es

1. **Frage stellen,** etwa „Wie kommt die neue Stadtbibliothek an?“
2. **Quellen hinzufügen:** Texte, PDF, Word, Tabellen, Webseiten, Bilder, Scans, Audio und Video
3. **Analysieren.** Die App lässt sich Zeit, etwa zwei Minuten je Textstelle, und arbeitet im
   Hintergrund. Du kannst jederzeit anhalten und später weitermachen.
4. **Bericht lesen und speichern,** als PDF, HTML oder Bild, zum Beispiel für einen Blogbeitrag. Er
   beginnt mit einer Zusammenfassung der Quellen; Zahlen und Methode stehen in Boxen zum Aufklappen

Mehr steht im [Handbuch](docs/HANDBUCH.md), das auch in der App steckt (Taste F1).

| Themen: was gelobt und kritisiert wird | Wortwolke |
|---|---|
| ![Themen als Blasen, groß nach Häufigkeit, grün bei Lob und rot bei Kritik](docs/bilder/themen.png) | ![Wortwolke: Themen dunkel, lobende Wörter grün, kritische rot](docs/bilder/wortwolke.png) |
| **Textstellen mit Belegen** | **Verlauf über die Zeit** |
| ![Text mit eingefärbten Stellen und unterstrichenen Belegen](docs/bilder/textstellen.png) | ![Lob und Kritik je Jahrhundert mit Spannen und einem Stichtag](docs/bilder/zeit.png) |

Alle Beispiele sind frei erfunden.

## Wie verlässlich ist das?

Zwei Sprachmodelle verschiedener Hersteller, Gemma 4 von Google und Qwen3.6 von Alibaba, prüfen sich
gegenseitig. Werden sie sich nicht einig, zeigt die App die Stelle als „strittig“, statt zu raten.

In einem Test mit 231 deutschen Tweets, bei denen sich zwei Fachleute einig waren, traf dieses
Verfahren in **79 %** der Fälle dasselbe Urteil (95-%-Intervall 72–85 %); bei 89 % der Texte legte es
sich fest. Das Ziel von 80 % ist damit knapp verfehlt. Deshalb steht über jedem Bericht „Vorläufig“,
und jede Zahl nennt ihre Unsicherheit. Ein Bericht ist eine Lesart der Quellen, kein Beweis.

Auch die Zusammenfassung am Anfang schreibt eine KI. Jeder Satz wird mit den Textstellen verglichen,
auf die er sich beruft; was dort nicht steht, fällt weg. Ob die Quellen recht haben, prüft die App
nicht.

Die App bewertet Texte, nicht Menschen. Sie erkennt keine Gefühle und bildet keine Kennzahlen zu
einzelnen Personen.

## Deine Daten

Kein Konto, keine Werbung, keine Auswertung deines Verhaltens. Texte, Analysen und Berichte bleiben
auf deinem Rechner. Ins Internet geht die App nur, wenn du ein Modell lädst, nach einer neueren
Fassung davon suchst (beides bei huggingface.co) oder eine Webseite holst.

## Aktualisieren und entfernen

**Aktualisieren:** denselben Befehl noch einmal ausführen. Analysen und Modelle bleiben erhalten.

**Entfernen:** unter Windows in den Einstellungen unter „Apps“. Unter Ubuntu, Debian und Linux Mint
mit diesem Befehl, unter Fedora mit `dnf` und unter openSUSE mit `zypper` statt `apt`:

```bash
sudo apt remove sentimental
```

Deine Analysen und die Modelle bleiben dabei auf dem Rechner. Wo sie liegen, steht im
[Handbuch](docs/HANDBUCH.md#deine-daten).

## Lizenz

© 2026 Florian Bottermann-Noga. Sentimental ist frei für **nichtkommerzielle** Nutzung.

| Wer oder wofür | Erlaubt? |
|---|---|
| Privat, Hobby, Lernen | ja, kostenlos |
| Öffentliche Verwaltung und Behörden | ja, kostenlos |
| Gemeinnützige Organisationen | ja, kostenlos |
| Schulen, Hochschulen, öffentliche Forschung | ja, kostenlos |
| Unternehmen, Selbstständige, bezahlte Aufträge | nur mit vorheriger Erlaubnis |
| Verkaufen, in ein Produkt einbauen, als Dienst anbieten | nur mit vorheriger Erlaubnis |

Das gilt für die App und für den Quelltext. Es gilt die
[PolyForm Noncommercial License 1.0.0](LICENSE.md), auf Deutsch erklärt in [LIZENZ.md](LIZENZ.md).

**Kommerzielle Nutzung: bitte vorher fragen.** Florian Bottermann-Noga steht einer kommerziellen
Nutzung grundsätzlich offen gegenüber, möchte aber vorher ausdrücklich kontaktiert und um
Einwilligung gebeten werden: per E-Mail an [mail@bottermann-noga.com](mailto:mail@bottermann-noga.com) oder
öffentlich über das [Formular](https://github.com/FlorianBottermann-Noga/Sentimental/issues/new?template=kommerzielle-nutzung.yml).
Dieser Hinweis ist noch keine Erlaubnis; sie gilt erst mit einer ausdrücklichen Zusage in Textform.

*Commercial use: the author is open to it in principle, but asks to be contacted expressly beforehand
and asked for consent: mail@bottermann-noga.com ([contact details](#kontakt)).
This note is not a permission.*

## Quelltext

Der ganze Quelltext liegt hier. Jeder kann nachlesen, wie die App rechnet und dass sie keine Texte
verschickt. **Einsehbar heißt nicht „Open Source“:** Open-Source-Lizenzen erlauben auch die
kommerzielle Nutzung, diese Lizenz nicht. Wer den Quelltext oder Teile davon verkaufen, in ein
Produkt einbauen oder in einem Unternehmen einsetzen will, braucht vorher eine Erlaubnis.

| Thema | Datei |
|---|---|
| Aufbau, selbst bauen, veröffentlichen | [docs/ENTWICKELN.md](docs/ENTWICKELN.md) |
| Konzept und Methode | [docs/KONZEPT.md](docs/KONZEPT.md) |
| Messungen mit allen Ergebnissen, auch den schlechten | [docs/REFERENZMESSUNG.md](docs/REFERENZMESSUNG.md) |
| Mitmachen | [CONTRIBUTING.md](CONTRIBUTING.md) |

## Fehler und Ideen

Schreib ein [Issue](https://github.com/FlorianBottermann-Noga/Sentimental/issues/new/choose). Issues
sind öffentlich: Bitte keine persönlichen Daten und keine vertraulichen Texte hineinschreiben.
Sicherheitslücken meldest du bitte [vertraulich](SECURITY.md).

## Kontakt

Florian Bottermann-Noga<br>
Im Hufschmied 8<br>
45894 Gelsenkirchen<br>
Nordrhein-Westfalen, Deutschland

E-Mail: [mail@bottermann-noga.com](mailto:mail@bottermann-noga.com)<br>
Website: [bottermann-noga.com](https://bottermann-noga.com)

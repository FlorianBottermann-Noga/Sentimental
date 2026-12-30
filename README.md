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

© 2026 Florian Bottermann-Noga. **Sentimental ist Open Source** und steht unter der [GNU General
Public License, Version 3](LICENSE) (GPL-3.0-only).

- **Nutzen:** Jeder darf Sentimental kostenlos nutzen, privat wie beruflich, auch in Unternehmen und
  Behörden.
- **Ansehen und ändern:** Der Quelltext liegt offen. Du darfst ihn lesen, ändern und
  weiterverwenden.
- **Weitergeben:** Du darfst Sentimental weitergeben, auch verändert und auch gegen Geld. Dann
  gehören die GPL 3 und der Quelltext dazu, und Änderungen müssen erkennbar sein.

Das gilt auch für alle früheren Versionen in diesem Repository, selbst wenn dort noch die PolyForm
Noncommercial License steht. Diese Zusammenfassung ist keine Lizenz: Verbindlich ist der englische
Text in [LICENSE](LICENSE). Der [Haftungsausschluss](#haftungsausschluss) ergänzt ihn (Abschnitt 7 a
der GPL).

Auf Deutsch erklärt ist die Lizenz in [LIZENZ.md](LIZENZ.md). Bausteine und Modelle anderer behalten
ihre eigenen Lizenzen.

*Sentimental is open source under the [GNU General Public License, version 3](LICENSE)
(GPL-3.0-only): anyone may use, study, change and share it, commercially too. Whoever passes it
on, changed or not, has to do so under the GPL 3 and with the source code. This also applies to
all earlier versions in this repository.*

## Privates Projekt

Sentimental ist ein rein privates Projekt von Florian Bottermann-Noga. Es ist außerhalb seiner
Arbeitszeit und ausschließlich mit privaten Ressourcen entstanden und hat nichts mit seiner
beruflichen Tätigkeit in der öffentlichen Verwaltung zu tun.

*Sentimental is a purely private project by Florian Bottermann-Noga. It was created outside his
working hours, using private resources only, and has nothing to do with his professional work in
public administration.*

## Haftungsausschluss

Florian Bottermann-Noga hat Sentimental nach bestem Wissen und Gewissen entwickelt, getestet und
optimiert, auch mit Hilfe von künstlicher Intelligenz. Trotzdem kann der Code Fehler enthalten. **Du
nutzt Sentimental auf eigenes Risiko.** Sichere deine Daten regelmäßig und prüfe wichtige Ergebnisse
selbst.

Sentimental wird kostenlos und ohne Gewähr bereitgestellt. Die Haftung für Schäden aus der Nutzung
ist ausgeschlossen, soweit das Gesetz das zulässt, etwa für Schäden durch Fehler im Code,
Datenverlust, Ausfälle oder falsche Ergebnisse.

Nicht ausgeschlossen ist die Haftung bei Vorsatz und grober Fahrlässigkeit, bei Verletzung von
Leben, Körper oder Gesundheit, für arglistig verschwiegene Mängel sowie nach dem
Produkthaftungsgesetz und anderen zwingenden Vorschriften.

Auswertungen von Texten sind Einschätzungen und können falsch sein. Triff keine wichtige
Entscheidung allein danach.

### Disclaimer

Florian Bottermann-Noga has developed, tested and optimised Sentimental to the best of his knowledge
and belief, also with the help of artificial intelligence. The code may still contain errors. **You
use Sentimental at your own risk.** Back up your data regularly and check important results
yourself.

Sentimental is provided free of charge and without warranty. Liability for damage arising from its
use is excluded as far as the law allows, for example for damage caused by errors in the code, data
loss, outages or wrong results.

Liability is not excluded for intent and gross negligence, for injury to life, body or health, for
defects that were fraudulently concealed, or under the German Product Liability Act and other
mandatory law. If the language versions differ, the German one applies.

## Quelltext

Der ganze Quelltext liegt hier und ist **Open Source**. Jeder kann nachlesen, wie die App rechnet
und dass sie keine Texte verschickt.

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

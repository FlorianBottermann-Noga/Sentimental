# Lizenz und Weitergabe

Verbindlich ist allein der Lizenztext in [LICENSE](../LICENSE). Dieses Dokument erklärt, warum
Sentimental diese Lizenz hat und was daraus folgt. Es ist keine Rechtsberatung.

## Kurz

- **Open Source** unter der GNU General Public License, Version 3 (GPL-3.0-only), deutsch erklärt in
  [LIZENZ.md](../LIZENZ.md). Bis zum 30. Dezember 2026 galt die PolyForm Noncommercial License; die GPL
  gilt auch für die früheren Versionen in diesem Repository.
- **Jeder darf** die App nutzen, ansehen, ändern und weitergeben, auch beruflich.
- **Kein Verkauf durch den Rechteinhaber:** keine Testfassung, keine Lizenzprüfung, kein Konto, keine
  Telemetrie. Die App ist für alle gleich.

## Warum die GPL 3

- **Nachprüfbar:** Die App verspricht, dass Texte den Rechner nicht verlassen und dass jede Zahl nach
  festen Regeln entsteht. Mit dem Quelltext kann das jeder nachlesen.
- **Bleibt offen:** Wer eine veränderte Fassung weitergibt, muss ihren Quelltext ebenfalls offenlegen.
  Niemand kann daraus ein geschlossenes Produkt machen.
- **Anerkannt und verbreitet:** Die Open Source Initiative führt sie als Open-Source-Lizenz.
- **Verworfen:** MIT und Apache-2.0 erlauben auch geschlossene Fassungen. PolyForm Noncommercial
  schließt kommerzielle Nutzung aus und ist deshalb kein Open Source.

## Beiträge anderer

Wer etwas beiträgt, behält seine Rechte und stellt den Beitrag unter dieselbe Lizenz
([CONTRIBUTING.md](../CONTRIBUTING.md)).

## Fremde Bausteine und Modelle

- Eingebaut wird nur, was sich mit der GPL 3 verträgt und jede Nutzung erlaubt. Zugelassen sind
  freizügige Lizenzen und die MPL-2.0. Jede Prüfung auf GitHub kontrolliert das (`deny.toml`,
  `werkzeuge/lizenzen-pruefen.mjs`).
- „Über die App“ zeigt alle Bausteine mit Lizenztext und Quelle; die Liste entsteht beim Bauen.
- Die Linux-Pakete nutzen die Bibliotheken des Systems und geben keine fremden Systembibliotheken
  weiter. Ein AppImage gibt es deshalb nicht: Es brächte rund 170 davon mit, viele unter LGPL.
- Die Modelle (Gemma 4 und Qwen3.6 unter Apache-2.0, Whisper unter MIT) lädt die App bei Bedarf; sie
  stehen unter den Lizenzen ihrer Urheber.

## Quellen

- [GNU General Public License, Version 3](https://www.gnu.org/licenses/gpl-3.0.html), wortgleich in
  [LICENSE](../LICENSE)
- [The Open Source Definition](https://opensource.org/osd)

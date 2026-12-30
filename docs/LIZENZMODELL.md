# Lizenz und Weitergabe

Verbindlich ist allein der Lizenztext in [LICENSE.md](../LICENSE.md). Dieses Dokument erklärt, warum
Sentimental diese Lizenz hat und was daraus folgt. Es ist keine Rechtsberatung.

## Kurz

- **Frei für nichtkommerzielle Nutzung:** privat, in der öffentlichen Verwaltung, in gemeinnützigen
  Organisationen, in Schulen und Hochschulen, in Forschung und Lehre. Kostenlos und ohne zu fragen.
- **Kommerzielle Nutzung nur mit vorheriger Erlaubnis** des Rechteinhabers.
- **Quelltext einsehbar, aber nicht „Open Source“.** Für ihn gilt dieselbe Lizenz wie für die App.
- **Lizenztext:** [PolyForm Noncommercial License 1.0.0](../LICENSE.md), deutsch erklärt in
  [LIZENZ.md](../LIZENZ.md).
- **Kein Verkauf:** keine Testfassung, keine Lizenzprüfung, kein Konto, keine Telemetrie. Die App ist
  für alle gleich.

## Warum PolyForm Noncommercial

- **Fertiger Lizenztext für Software,** von Anwälten geschrieben und seit 2019 verbreitet. Er regelt
  Nutzung, Weitergabe, Änderungen, Patente und Verstöße.
- **Nennt die gewünschten Nutzer ausdrücklich:** Bildungseinrichtungen, öffentliche
  Forschungseinrichtungen, gemeinnützige Organisationen, Einrichtungen für Gesundheit, Sicherheit und
  Umweltschutz und Behörden, unabhängig davon, woher ihr Geld kommt. Ein Unternehmen, das für eine
  Behörde arbeitet, fällt nicht darunter.
- **Alles andere bleibt beim Rechteinhaber:** Was die Lizenz nicht erlaubt, also kommerzielle Nutzung,
  braucht eine eigene Erlaubnis.
- **Verworfen:**
  - Creative Commons „nicht kommerziell“ (CC BY-NC 4.0): Creative Commons rät selbst davon ab, seine
    Lizenzen für Software zu nutzen.
  - Eine selbst formulierte Lizenz: leichter lesbar, aber ungeprüft und ohne Praxis.
  - Open-Source-Lizenzen (MIT, Apache, GPL): Sie erlauben immer auch kommerzielle Nutzung.

## Warum der Quelltext offenliegt

- **Nachprüfbar:** Die App verspricht, dass Texte den Rechner nicht verlassen und dass jede Zahl nach
  festen Regeln entsteht. Mit dem Quelltext kann das jeder nachlesen.
- **Trotzdem nicht „Open Source“:** Nach der Definition der Open Source Initiative darf eine
  Open-Source-Lizenz keine Nutzung ausschließen, auch keine kommerzielle. Die richtige Bezeichnung ist
  „Quelltext einsehbar, frei für nichtkommerzielle Nutzung“ (englisch *source-available*).
- **Was das erlaubt:** lesen, für nichtkommerzielle Zwecke ändern und weitergeben, jeweils mit
  Lizenztext und der Zeile „Required Notice“.
- **Was es nicht erlaubt:** Quelltext, App oder Teile davon verkaufen, in ein Produkt einbauen, als
  Dienst anbieten oder in einem Unternehmen einsetzen.

## Was erlaubt ist

| Nutzung | Erlaubt? |
|---|---|
| Privat: eigene Texte, Lernen, Hobby, ein privater Blog | ja |
| Schule, Hochschule, Unterricht, Abschlussarbeiten, Forschung | ja |
| Gemeinnützige Organisation, Verein für einen nichtkommerziellen Zweck, Behörde | ja |
| Weitergeben an andere, mit Lizenztext und „Required Notice“ | ja; auch sie dürfen nur nichtkommerziell nutzen |
| Im Unternehmen, für bezahlte Aufträge, Marktforschung, Analysen für Kunden | nur mit Erlaubnis |
| Grenzfälle, etwa ein Blog mit Werbung oder Arbeit als Selbstständige | im Zweifel fragen |

Die App prüft das nicht technisch. Sie nennt die Lizenz unter „Über die App“ und im Handbuch.

## Anfragen für kommerzielle Nutzung

Per E-Mail an [mail@bottermann-noga.com](mailto:mail@bottermann-noga.com) oder über das Formular
[Anfrage zur kommerziellen Nutzung](https://github.com/FlorianBottermann-Noga/Sentimental/issues/new?template=kommerzielle-nutzung.yml).
Das Formular legt ein Issue an, und Issues sind öffentlich sichtbar. Die vollständigen Kontaktdaten
stehen in [LIZENZ.md](../LIZENZ.md#kontakt). Eine Erlaubnis gilt erst, wenn der
Rechteinhaber sie in Textform gegeben hat: für wen, wofür und wie lange.

## Beiträge anderer

Wer etwas beiträgt, behält seine Rechte und erlaubt dem Rechteinhaber, den Beitrag unter dieser und
jeder anderen Lizenz weiterzugeben ([CONTRIBUTING.md](../CONTRIBUTING.md)). Ohne diese Zusage könnte
der Rechteinhaber keine Erlaubnis für kommerzielle Nutzung mehr geben.

## Fremde Bausteine und Modelle

- Alle eingebauten Bausteine haben Lizenzen, die jede Nutzung erlauben, auch eine kommerzielle. GPL und
  anderes Copyleft für das ganze Programm sind ausgeschlossen, weil sie keine Einschränkung wie „nur
  nichtkommerziell“ erlauben. Jede Prüfung auf GitHub kontrolliert das (`deny.toml`,
  `werkzeuge/lizenzen-pruefen.mjs`).
- „Über die App“ zeigt alle Bausteine mit Lizenztext und Quelle; die Liste entsteht beim Bauen.
- Die Linux-Pakete nutzen die Bibliotheken des Systems und geben keine fremden Systembibliotheken
  weiter. Ein AppImage gibt es deshalb nicht: Es brächte rund 170 davon mit, viele unter LGPL.
- Die Modelle (Gemma 4 und Qwen3.6 unter Apache-2.0, Whisper unter MIT) lädt die App bei Bedarf; sie
  stehen unter den Lizenzen ihrer Urheber.

## Quellen

Gelesen am 19.12.2026.

- [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0),
  wortgleich aus [polyformproject/polyform-licenses](https://github.com/polyformproject/polyform-licenses/blob/1.0.0/PolyForm-Noncommercial-1.0.0.md)
- [Creative Commons zu Software](https://creativecommons.org/faq/#can-i-apply-a-creative-commons-license-to-software)
- [The Open Source Definition](https://opensource.org/osd), Punkt 6

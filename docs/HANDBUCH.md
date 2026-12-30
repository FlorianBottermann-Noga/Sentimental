# Handbuch

Sentimental zeigt dir, wie Texte über etwas urteilen: was sie loben, was sie kritisieren und wo sie neutral bleiben, jeweils mit den Wörtern, die das belegen. Daraus schreibt die App einen Bericht, den jeder versteht. Alles läuft auf deinem Rechner.

## Was du brauchst

- Windows 10 oder 11 (64 Bit) oder ein 64-Bit-Linux
- 16 GB Arbeitsspeicher und etwa 36 GB freien Speicherplatz, am besten auf einer SSD
- einen Prozessor ab etwa 2015 (er braucht die Befehle AVX2, FMA, F16C und BMI2)
- Internet nur zum Laden der Modelle und zum Holen von Webseiten

## In fünf Schritten zum Bericht

1. **Sorgfaltsmodus laden.** Beim ersten Start schlägt die App den Sorgfaltsmodus vor: zwei Sprachmodelle verschiedener Hersteller, Gemma 4 von Google und Qwen3.6 von Alibaba, die sich gegenseitig prüfen (zusammen etwa 35 GB). Ein Klick lädt, prüft und aktiviert beide; während sie laden, kannst du schon weiterarbeiten. „Anhalten“ unterbricht den Download, „Fortsetzen“ macht dort weiter.
2. **Analyse anlegen.** Klicke links auf „Neue Analyse“. Gib ihr einen Namen und, wenn du magst, eine Frage, etwa „Wie kommt die neue Stadtbibliothek an?“. Die Frage steht später als Überschrift über dem Bericht. Gespeichert wird mit „Anlegen“ oder mit der ersten Quelle; „Abbrechen“ verwirft alles.
3. **Quellen hinzufügen.** Füge Text ein, wähle Dateien, zieh sie ins Fenster oder hol eine Webseite über ihre Adresse. Sag der App bei jeder Quelle, von wann sie stammt, falls sie es nicht selbst erkennt; ein Jahr genügt.
4. **Analysieren.** Klicke auf „Analysieren“. Die App lässt sich Zeit: etwa zwei Minuten je Textstelle (meist ein Satz) auf einem üblichen Rechner. Die Analyse läuft im Hintergrund, du kannst andere Analysen öffnen und weiterarbeiten. Zuerst entsteht die Zusammenfassung deiner Quellen; du kannst sie schon lesen, während die Auswertung noch rechnet. Oben siehst du den Schritt und die geschätzte Restzeit. „Anhalten“ sichert alles bisher Gerechnete; „Fortsetzen“ macht dort weiter, auch nach einem Neustart.
5. **Bericht lesen und speichern.** Der Bericht öffnet sich von selbst. „Bericht speichern“ legt ihn als PDF, HTML oder Bild ab, auf Wunsch auch als Text, Tabelle oder Einzelbilder.

## Die Seitenleiste

Oben steht „Neue Analyse“. Ganz unten stehen das Zahnrad für die **Einstellungen** und rechts daneben **Training · Modell verbessern** (siehe unten). Der Ring im Training zeigt, wie viel vom Tagesziel du heute geschafft hast, die Zahl daneben, wie viele strittige Stellen auf dich warten. Ein Klick auf das Training öffnet es, „Zurück“ oder Escape führt zu deiner Analyse zurück.

Darunter stehen deine **Analysen**; beim Start öffnet sich die zuletzt geöffnete. Mehrere Analysen kannst du in **Projekten** bündeln, etwa alle zu einem Thema:

- **Projekt anlegen:** das Ordnersymbol neben „Analysen“, sobald es Projekte gibt neben „Projekte“.
- **Analyse in ein Projekt legen:** die Analyse mit der Maus auf das Projekt ziehen. Zurück unter „Analysen“ ziehen nimmt sie wieder heraus.
- **Menü:** Fahr über eine Zeile und klicke auf „⋯“. Dort kannst du umbenennen, löschen oder eine Analyse in ein Projekt verschieben (das geht auch mit der Tastatur). Löschst du ein Projekt, bleiben die Analysen darin erhalten.
- **Einklappen:** Das Symbol oben rechts in der Leiste klappt sie zu einer schmalen Leiste mit Symbolen zusammen. Unten stehen dann der Ring des Trainings und darunter das Zahnrad; ein Punkt am Ring heißt, dass strittige Stellen warten. In schmalen Fenstern legt sich die Leiste beim Aufklappen über den Inhalt.

Name, Frage, „Neu analysieren“, Verschieben und Löschen der offenen Analyse findest du auch im Menü „⋯“ rechts neben ihrem Namen. „Selbst einschätzen“ öffnet dort das Training nur für diese Analyse.

## Einstellungen

Das Zahnrad links unten öffnet die Einstellungen:

- **Sprachmodell:** Oben steht der Sorgfaltsmodus mit seinen beiden Modellen, Download, Arbeitsspeicher, Dauer und gemessener Trefferquote. Bei jedem der beiden Modelle prüft das Pfeilsymbol auf Updates, der Papierkorb löscht es mit allen zugehörigen Dateien (nach einer Rückfrage). Ohne beide Modelle ist der Sorgfaltsmodus nicht nutzbar; „Rest laden“ holt das fehlende nach.
- **Auf Updates prüfen:** fragt dort, woher das Modell stammt (Hugging Face), nach einer neueren Fassung. Gibt es eine, lädt die App sie, prüft ihre Prüfsumme und nutzt sie danach. Geht dabei etwas schief, bleibt die bisherige Fassung unverändert. Eine neuere Fassung ist noch nicht gemessen; Analysen damit gelten als Vorschau.
- **Weitere Modelle:** eigene Modelldateien und Modelle früherer Fassungen der App (etwa Qwen3 4B), falls du sie geladen hattest. Aktiv ist immer genau ein Verfahren. Keines dieser Modelle erreicht den Standard der App; Analysen damit gelten als Vorschau. Frühere Modelle bekommen keine Updates mehr.
- **Eigene Modelldatei einbinden:** eine GGUF-Datei eines Modells, das Anweisungen folgt („Instruct“). Die App prüft das Format, legt eine Kopie an und bewertet zur Probe einen Satz. Eigene Modelle sind nicht geprüft; Analysen damit gelten als Vorschau.
- **Abschrift von Audio und Video:** welches Abschriftmodell gewählt ist; dort lädst, wechselst und löschst du es.
- **Hilfe und Info:** dieses Handbuch (auch mit F1) und „Über die App“.

## Quellen

- **Text einfügen:** Text hineinkopieren, auf Wunsch mit Titel und Datum.
- **Dokumente:** PDF, Word (DOCX), ODT, HTML, Text und Markdown. Versteckte Textstellen (etwa weiße Schrift) entfernt die App aus Word, ODT und HTML; bei PDF meldet sie solche Stellen.
- **Tabellen:** CSV, TSV, Excel (XLSX, XLS) und ODS. Die App schlägt vor, welche Spalte den Text enthält und welche das Datum oder eine Gruppe (etwa einen Standort). Jede Zeile wird für sich eingeordnet. Wähle keine Namen von Personen als Gruppe.
- **Bilder und Scans:** PNG, JPEG, WebP, TIFF, GIF, BMP und gescannte PDF. Die App erkennt den Text darin. Handschrift erkennt sie schlecht.
- **Audio und Video:** MP3, M4A, AAC, WAV, FLAC, Ogg, AIFF, MP4, MOV, MKV und WebM. Beim ersten Mal lädst du ein Abschriftmodell (Whisper, 190 oder 574 MB). Stille und Musik werden übersprungen. Wer spricht, wird nicht unterschieden. Jede Textstelle nennt ihre Stelle in der Aufnahme, etwa „bei 0:18“.
- **Webseiten:** Adresse einfügen und „Holen“ klicken. Die Seite öffnet im **Lesemodus**: nur der Artikel, Werbung, Menüs, Verweise auf andere Artikel und Hinweise der Seite (Cookies, Abo, Newsletter) sind ausgeblendet. Fahr mit der Maus über einen Absatz, um ihn aus- oder einzublenden; „Ausgeblendetes zeigen“ zeigt, was die App weggelassen hat und warum. Analysiert wird genau der Text, den du übernimmst. Hat sich der Anbieter die Textanalyse vorbehalten (§ 44b UrhG), übernimmt die App nichts und nennt den Grund. Seiten hinter einer Anmeldung oder Seiten, die ihren Text erst im Browser nachladen, gehen nicht; füge den Text dann selbst ein.

Jede Quelle steht als Karte da, mit Art, Herkunft, Datum und nach der Analyse mit ihrer eigenen Mischung aus Lob und Kritik. Hinweise nennen etwa entfernte Textstellen oder unsicher erkannte Wörter. Das Original bleibt in der Analyse gespeichert. Unter „Prüfsummen“ steht zu jeder Quelle eine Zeichenfolge, die zeigt, ob ein Text genau derselbe ist.

## Zeitraum und Stichtag

Jeder Bericht nennt den **Zeitraum der Quellen**: die Zeit, aus der die Texte stammen, vom frühesten bis zum spätesten Datum. Er ergibt sich von selbst aus den Quellen. Zwei Beispiele:

- **Ein Fußballspiel:** Artikel vom 15. bis 18. Mai 2026 ergeben den Zeitraum „15.–18. Mai 2026“, und der Bericht zeigt die Stimmung Tag für Tag.
- **Abraham Lincoln:** Ein Leserbrief von 1863, eine Rede von 1963 und ein Blogbeitrag von 2024 ergeben „1863–2024“. Der Bericht erkennt die langen Lücken und vergleicht die Zeitabschnitte miteinander.

Es zählt, wann ein Text entstanden oder erschienen ist, nicht, wovon er handelt: Ein Artikel von 2024 über 1863 zählt zu 2024.

- **Datum einer Quelle:** Bei Webseiten, vielen Dokumenten und Tabellen mit Datumsspalte findet die App es selbst. Sonst klicke auf der Karte auf „+ Datum angeben“. Möglich sind ein Tag („14.5.2026“), ein Monat („Mai 2026“) oder nur ein Jahr („1863“). Ein vorhandenes Datum änderst du mit einem Klick darauf; ein leeres Feld entfernt es.
- **Ohne Datum:** Die Quelle zählt im Ergebnis ganz normal mit, sie fehlt nur im Verlauf über die Zeit.
- **Stichtag:** Gab es ein Ereignis, nach dem sich der Ton geändert haben könnte, etwa ein Spiel, eine Eröffnung oder ein Gesetz? Gib ihm unter den Quellen einen Namen und ein Datum. Der Bericht vergleicht dann die Texte davor mit denen ab diesem Tag und sagt, ob der Unterschied deutlich ist.

Datum und Stichtag kannst du jederzeit ändern. Neu analysieren musst du dafür nicht.

## Die vier Reiter

- **Bericht:** genau das, was du auch speicherst, mit einem Inhaltsverzeichnis daneben. Was darin steht, erklärt der Abschnitt „Berichte“. Fahr mit der Maus über Grafiken, um die Zahlen dazu zu sehen. Ein Klick auf eine Internetadresse kopiert sie.
- **Themen:** oben die Themen als Blasen. Je größer eine Blase, desto öfter kommt das Thema vor; je grüner, desto mehr Lob, je röter, desto mehr Kritik. Ein Klick auf eine Blase zeigt alle Textstellen dazu. Darunter die **Wortwolke**: Je mehr Textstellen ein Wort nennen, desto größer steht es da. Ohne Farbe stehen Themen und Namen, farbig und kursiv die Wörter, mit denen gelobt (grün) oder kritisiert (rot) wird, violett die, die beides tun. Sie stammen nur aus den Belegen, „nicht frisch“ zählt als eigenes Wort, und Namen oder Dinge sind nie farbig. Füllwörter, Zahlen und Allerweltswörter fehlen. **Hell** und **Dunkel** ändern nur die Farben.
- **Textstellen:** der Text jeder Quelle, eingefärbt nach Lob und Kritik, die Belege unterstrichen. Ein Klick auf eine Textstelle zeigt Thema, Einordnung und Beleg.
- **Quellen:** alle Quellen, ihr Zeitraum und der Stichtag. Hier fügst du weitere hinzu oder entfernst welche. Vor der ersten Analyse stehen die Quellen direkt oben.

Unter den Grafiken öffnet „Als Tabelle“ die Zahlen dazu.

## Wie belastbar ist das Ergebnis?

Der Sorgfaltsmodus wurde an 231 deutschen Tweets gemessen, bei denen sich zwei Fachleute über die Bewertung einig waren (aus dem frei verfügbaren Korpus PotTS). Gezählt wird, wie oft er dasselbe sagt wie die Fachleute (**Trefferquote**) und bei wie vielen Texten er sich überhaupt festlegt (**Abdeckung**). Sind sich die beiden Modelle auch nach dem Nachdenken uneinig, bleibt eine Textstelle **strittig**: Sie zählt dann als „nicht einordenbar“ und geht nicht in die Anteile ein. Lieber ehrlich „strittig“ als ein geratenes Urteil.

Der Standard der App: Eine Analyse gilt als **belastbar**, wenn das Verfahren in der Messung mindestens 80 % trifft, die untere Grenze des 95-%-Intervalls bei mindestens 75 % liegt und es sich bei mindestens 70 % der Texte festlegt. Ab 75 % Trefferquote gilt es als **vorläufig**, darunter als **Vorschau**. Der Sorgfaltsmodus traf 79 % (95-%-Intervall 72–85 %) bei 89 % Abdeckung. Er verfehlt den Standard also knapp; über seinen Ergebnissen steht „Vorläufig“. Kritik erkannte er am sichersten, sachliche Texte am schwächsten: In sie liest er manchmal eine Wertung hinein. Jeder Bericht nennt diese Werte.

Deine eigenen Texte können sich vom Datensatz unterscheiden. Wie gut die App zu deinem Maßstab passt, zeigt das Training. Dort kannst du auch strittige Stellen selbst entscheiden.

Ironie, Zitate und fehlender Kontext werden als Unsicherheit ausgewiesen, nicht stillschweigend gewertet.

## Training

Ein kurzes Spiel, das deine Analysen vollständiger macht und der App deinen Maßstab beibringt. Du öffnest es links unten, rechts neben dem Zahnrad. Eine Runde hat fünf Karten, je Karte brauchst du etwa zehn Sekunden. Es gibt drei Arten:

- **Strittige Stelle:** Die beiden Modelle waren sich uneinig. Deine Antwort entscheidet die Stelle. In der Analyse ist sie dann als „von dir entschieden“ markiert (unter „Textstellen“ mit einem Häkchen) und zählt in den Anteilen mit.
- **Abgleich:** Die App hat hier schon geurteilt, zeigt ihr Urteil aber erst nach deiner Antwort. Daraus entsteht die **Übereinstimmung mit dir**. Am Ergebnis der Analyse ändert ein Abgleich nichts.
- **Übungskarte:** ein ausgedachter Satz mit Erklärung, zum Einüben der Regeln. Übungskarten kommen vor allem am Anfang.

Du antwortest mit **Lob**, **Neutral** oder **Kritik**. Neutral heißt: ohne Wertung. Dazu gibt es **Beides** (Lob und Kritik zugleich) und **Weiß nicht** (die Stelle kommt dann nicht wieder). Bewerte, wie die Stelle über etwas spricht, nicht die Person, die schreibt.

- Tasten 1, 2 und 3: Lob, Neutral, Kritik; 4: Beides; 5: Weiß nicht
- Enter, Leertaste oder Pfeil nach rechts: weiter
- Z oder Rücktaste: Antwort zurücknehmen

Dein **Tagesziel** sind fünf Karten. Spielst du an mehreren Tagen hintereinander, wächst deine **Serie**. Mit der Zahl deiner Karten steigst du **Stufen** auf, von „Neugierig“ bis „Meisterhaft“.

**Mit deinen Beispielen:** Deine Antworten werden zu Beispielen. Ab fünf Beispielen liest der Sorgfaltsmodus Stellen, die strittig geblieben sind, noch einmal. Diesmal sieht er bis zu acht deiner Beispiele, die diesen Stellen am ähnlichsten sind. Nur wenn sich beide Modelle dann einig sind, gilt ihr Urteil; die Stelle ist als „mit deinen Beispielen entschieden“ markiert. Das geschieht am Ende jeder Analyse von selbst. Für fertige Analysen gibt es im Training „Nachrechnen“. Deine eigene Antwort geht immer vor.

**Was das für die Wissenschaftlichkeit heißt:** Die gemessene Trefferquote des Verfahrens bleibt unberührt. Deine Entscheidungen und Beispiele betreffen nur Stellen, die das Verfahren offengelassen hat. Die Berichte nennen, wie viele Stellen du oder deine Beispiele entschieden haben. Die Übereinstimmung mit dir zeigt, wie gut die App zu deinem Maßstab passt; eine Messung gegenüber Fachleuten ersetzt sie nicht. Wie gut deine Beispiele treffen, misst die App getrennt: an Abgleichen bei Stellen, die sie mit deinen Beispielen entschieden hat.

## Berichte

Jeder Bericht erzählt erst, was in den Quellen steht, und zeigt dann, wie darüber geschrieben wird. Wer ihn liest, muss weder das Thema noch die Quellen kennen:

- **Worum es geht:** eine kurze, gegliederte Zusammenfassung der Quellen mit Schlagzeile und den wichtigsten Angaben auf einen Blick. Die kleinen Zahlen hinter den Absätzen nennen die Quellen; ein Klick führt zu ihrer Karte.
- **Die Antwort** auf deine Frage in einem Satz, dazu der Stimmungstacho. Der Zeiger zeigt, ob Lob oder Kritik überwiegt, der Bogen darüber, wie stark dieser Wert schwanken kann. Das Gesicht lacht nur, wenn deutlich mehr gelobt wird, und schaut nur traurig, wenn deutlich mehr kritisiert wird.
- **Kurz gesagt:** das Ergebnis als kurzer Text zum Lesen
- **Auf einen Blick:** wie viele Textstellen loben, neutral sind oder kritisieren, als „etwa 5 von 10“ mit Spanne
- **Was gut ankommt und was kritisiert wird:** die häufigsten Themen, jeweils mit einem wörtlichen Beispiel
- **Wo die Texte uneins sind:** Themen, die gelobt und kritisiert werden
- **Stimmen aus den Texten** und die **Wortwolke**
- **Quellen:** jede Quelle als Karte

Zum Schluss folgen die **Einzelheiten** in Boxen, die du bei Bedarf aufklappst: jede Quelle als Streifen vom Anfang bis zum Ende, der Verlauf über die Zeit, wie sicher das Ergebnis ist, was eine Sentimentanalyse ist, die genauen Anteile mit 95-%-Intervall, Methode und gemessene Güte, Fachbegriffe und Prüfsummen. So lässt sich jede Zahl nachprüfen. Im PDF stehen sie ausgeklappt auf den hinteren Seiten.

**So entsteht „Worum es geht“:** Diesen Teil schreibt eine KI auf deinem Rechner. Zu jedem Satz nennt sie die Stellen in deinen Quellen, auf denen er beruht. Danach vergleicht ein zweites Modell jeden Satz mit diesen Stellen; Zahlen und Zitate prüft die App nach festen Regeln. Was nicht belegt ist, fällt weg. Ob deine Quellen recht haben, prüft die App nicht. Fehlt einem älteren Bericht dieser Teil, klicke über dem Bericht auf „Zusammenfassung schreiben“; die Analyse selbst bleibt, wie sie ist. Bei sehr kurzen Quellen entfällt er.

**Eine Lesart, kein Beweis:** Der Bericht sagt, was in deinen Quellen steht, nicht, was wahr ist oder was alle denken. Deshalb heißt es dort „Auf Grundlage der analysierten Quellen scheint es so zu sein …“. Alles, was der Bericht zu Lob und Kritik sagt, entsteht nach festen Regeln aus den gezählten Ergebnissen. Einen Unterschied nennt er nur dann deutlich, wenn der Zufall ihn kaum erklären kann.

**Womit gerechnet wurde,** steht nicht im Bericht, sondern in der App in der Zeile darüber.

Unter **Bericht speichern** wählst du:

- **PDF:** zum Weitergeben und Drucken
- **HTML:** eine einzige Datei mit allen Grafiken, hell und dunkel, auch auf dem Handy lesbar; fertig für einen Blogbeitrag
- **Bild (JPEG):** die Kurzfassung als ein hohes Bild (1080 Pixel breit) für Blog und soziale Netze
- **Text (Markdown):** für eigene Texte und Websites
- **Tabelle (CSV):** das Ergebnis je Quelle oder Tabellenzeile, für Excel und LibreOffice
- **Einzelbilder (PNG):** ein neuer Ordner mit einem Teaserbild (1200 × 630 Pixel) und jeder Grafik einzeln, die Wortwolke hell und dunkel, etwa zum Hochladen in WordPress

## Was die App nicht tut

Die App bewertet Texte, nicht Menschen. Sie erkennt keine Gefühle, bildet keine Kennzahlen je Person und unterscheidet in Aufnahmen nicht, wer spricht.

## Deine Daten

Analysen, Projekte, Quellen und Modelle bleiben auf deinem Rechner. Die App verbindet sich nur mit dem Internet, wenn du eine Webseite holst, ein Modell lädst oder es auf Updates prüfst; die Modelle kommen von huggingface.co.

Deine Analysen und Projekte liegen im Datenordner der App:

- Windows: `%APPDATA%\io.github.florianbottermann-noga.sentimental\projekte`
- Linux: `~/.local/share/io.github.florianbottermann-noga.sentimental/projekte`

Zum Sichern kopierst du diesen Ordner. Der Spielstand des Trainings liegt eine Ebene darüber in `stimmungscheck.json`. Er enthält keine Texte, nur Zähler und Prüfsummen.

Außerdem liegt dort `protokoll.txt`. Darin hält die App bei Fehlern fest, was an welcher Stelle schiefging, höchstens 1 MB und nie Texte oder Adressen aus deinen Quellen. Die Datei verlässt deinen Rechner nicht; beim Melden eines Fehlers hilft sie weiter. Was beim Laden oder Erkennen nur vorübergehend gebraucht wird, liegt im Ordner `zwischenablage` und wird danach gelöscht.

## Wenn etwas nicht klappt

- **„Dieser Prozessor kann kein …“:** Das Sprachmodell braucht einen Prozessor ab etwa 2015 (mit AVX2, FMA, F16C und BMI2). Text einfügen und Dateien lesen geht trotzdem.
- **Download abgebrochen:** „Fortsetzen“ macht an derselben Stelle weiter. Jede Modelldatei wird nach dem Laden mit ihrer Prüfsumme kontrolliert.
- **Webseite wird nicht übernommen:** Die App nennt den Grund. Füge den Text selbst ein, wenn du ihn nutzen darfst. Aus Sicherheitsgründen folgt die App keiner Weiterleitung auf eine unverschlüsselte Adresse (http://) oder auf ein Gerät im eigenen Netz. Ist die Angabe zum Nutzungsvorbehalt (tdmrep.json) gerade nicht erreichbar, versuch es später noch einmal.
- **Analyse dauert lange:** Das ist Absicht. Der Sorgfaltsmodus braucht auf einem Rechner mit 4 Prozessorkernen ohne Grafikkarte im Mittel etwa zwei Minuten je Textstelle, für 50 Textstellen also knapp zwei Stunden. Strittige Textstellen dauern länger, weil beide Modelle nachdenken. Die App rechnet mit niedriger Priorität, damit dein Rechner bedienbar bleibt. Du kannst sie jederzeit anhalten und später fortsetzen.
- **Zu wenig Arbeitsspeicher:** Unter 16 GB lädt der Sorgfaltsmodus seine Modelle nur mit Mühe; die Analyse wird dann sehr langsam oder bricht ab. Schließe andere große Programme.
- **Eine Analyse ist beschädigt:** Sie bleibt in der Seitenleiste stehen und nennt beim Öffnen den Grund. Alle anderen Analysen funktionieren weiter. Hast du den Datenordner gesichert, kannst du ihren Ordner daraus zurückholen.
- **Eigene Modelldatei wird abgelehnt:** Die App nennt den Grund, etwa „keine GGUF-Datei“, „ein Bildteil, kein Sprachmodell“ oder „ohne Gesprächsvorlage“. Nimm die GGUF-Datei eines Instruct-Modells.

## Über die App

„Über die App“ in den Einstellungen zeigt die Fassung, die Lizenz der App und die Lizenzen aller Bausteine anderer Urheber, die in der App stecken. Dieses Handbuch öffnest du jederzeit dort oder mit der Taste F1.

**Neue Fassung holen:** Führ den Befehl, mit dem du Sentimental installiert hast, noch einmal aus. Er steht unter `github.com/FlorianBottermann-Noga/Sentimental`. Deine Analysen und Modelle bleiben erhalten.

Analysen, die mit einem früheren Modell wie Qwen3 4B entstanden sind, gelten seit dem Sorgfaltsmodus als Vorschau, weil diese Modelle den Standard der App klar verfehlen; „Neu analysieren“ rechnet sie mit dem Sorgfaltsmodus neu.

Die App ist frei für nichtkommerzielle Nutzung: für Privatleute, Behörden, gemeinnützige Organisationen, Schulen und Hochschulen. Für kommerzielle Nutzung brauchst du vorher eine Erlaubnis; frag per E-Mail an `mail@bottermann-noga.com`. Der Quelltext liegt unter `github.com/FlorianBottermann-Noga/Sentimental`. Er ist einsehbar, damit sich nachprüfen lässt, was die App tut, aber nicht „Open Source“: Auch für ihn gilt die nichtkommerzielle Lizenz.

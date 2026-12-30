//! Datenmodell: Projekt, Quelle, Analyse. Alles ist serialisierbar (JSON, camelCase), damit die
//! App ein Projekt als lesbare Datei speichern und die Oberfläche es direkt anzeigen kann.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Fassung des Projektformats (steigt, wenn sich die gespeicherte Form ändert).
pub const PROJEKTFORMAT: u32 = 1;
/// Größter Text einer Quelle in Bytes (etwa 4000 Buchseiten).
pub const QUELLE_MAX_BYTES: usize = 8 * 1024 * 1024;
/// Längster Projektname in Zeichen.
pub const NAME_MAX: usize = 120;

/// Die Bewertung eines Abschnitts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Klasse {
    Positiv,
    Neutral,
    Negativ,
    /// Positives und Negatives im selben Abschnitt.
    Gemischt,
    /// Das Verfahren kann den Abschnitt nicht verlässlich einordnen (etwa eine Frage).
    NichtBeurteilbar,
}

impl Klasse {
    /// Die vier Klassen, die als bewertbar zählen, in fester Reihenfolge.
    pub const BEWERTBAR: [Klasse; 4] = [Klasse::Positiv, Klasse::Neutral, Klasse::Gemischt, Klasse::Negativ];

    /// Der technische Name, wie er in der Anleitung an die Modelle und in Messdateien steht.
    /// Für Menschen: [`Klasse::anzeige`].
    pub fn name(self) -> &'static str {
        match self {
            Klasse::Positiv => "positiv",
            Klasse::Neutral => "neutral",
            Klasse::Negativ => "negativ",
            Klasse::Gemischt => "gemischt",
            Klasse::NichtBeurteilbar => "nicht beurteilbar",
        }
    }

    /// So heißt die Klasse in App und Bericht.
    pub fn anzeige(self) -> &'static str {
        match self {
            Klasse::Positiv => "Lob",
            Klasse::Neutral => "neutral",
            Klasse::Negativ => "Kritik",
            Klasse::Gemischt => "gemischt",
            Klasse::NichtBeurteilbar => "nicht einordenbar",
        }
    }
}

/// Woher eine Quelle stammt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuellenArt {
    /// Eingetippt oder eingefügt.
    Eingabe,
    /// Aus einer Datei.
    Datei,
    /// Von einer Adresse im Internet.
    Adresse,
}

/// Eine Quelle eines Projekts: ein Text mit Herkunft und Prüfsumme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quelle {
    pub id: String,
    pub art: QuellenArt,
    pub titel: String,
    /// Der Text, wie er analysiert wird (unverändert, nur Zeilenenden vereinheitlicht).
    pub text: String,
    /// Dateiname oder Adresse, falls vorhanden.
    pub herkunft: Option<String>,
    /// SHA-256 des Texts (Hex): Ein Bericht nennt sie, damit jeder die Grundlage prüfen kann.
    pub sha256: String,
    pub zeichen: usize,
    /// Zeitpunkt des Hinzufügens; bei Webseiten zugleich der Abruf.
    pub hinzugefuegt: DateTime<Utc>,
    /// Format der Datei oder Seite (`pdf`, `docx`, `odt`, `html`, `txt`, `md`), falls eingelesen.
    #[serde(default)]
    pub format: Option<String>,
    /// Wann der Text entstanden oder erschienen ist, so genau wie bekannt: `JJJJ-MM-TT`,
    /// `JJJJ-MM` oder `JJJJ` ([`crate::datum::Datum`]). Webseiten nennen es oft selbst; sonst
    /// lässt es sich von Hand angeben.
    #[serde(default)]
    pub datum: Option<String>,
    /// Das Datum wurde von Hand angegeben (nicht aus der Quelle gelesen).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub datum_von_hand: bool,
    /// Hinweise vom Einlesen, etwa entfernter versteckter Text oder der geprüfte Nutzungsvorbehalt.
    #[serde(default)]
    pub hinweise: Vec<String>,
    /// Dateiname der aufbewahrten Originaldatei im Projektordner, falls vorhanden.
    #[serde(default)]
    pub original: Option<String>,
    /// Bei Tabellen: die gewählten Spalten.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabelle: Option<TabellenInfo>,
    /// Bei Tabellen: wo im Text jede Zeile beginnt, mit Datum und Gruppe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zeilen: Vec<Zeile>,
    /// Bei Abschriften: wo im Text welche Stelle der Aufnahme beginnt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zeitmarken: Vec<Zeitmarke>,
    /// Wie der Text gewonnen wurde, wenn er nicht in der Datei stand (Texterkennung, Abschrift).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub erkennung: Option<Erkennung>,
}

/// Ein Verfahren, mit dem Text aus Bildern, Scans oder Aufnahmen gewonnen wurde.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Erkennung {
    pub art: Erkennungsart,
    /// Programm und Modell, etwa „Tesseract 5.5.5, Modell „deu“ aus tessdata_best“.
    pub verfahren: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Erkennungsart {
    /// Bilder und gescannte PDF-Seiten.
    Texterkennung,
    /// Audio und Tonspuren von Videos.
    Abschrift,
}

/// Eine Stelle in einer Abschrift: Ab Byte `von` im Text der Quelle steht, was ab `sekunde` in
/// der Aufnahme gesagt wird.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Zeitmarke {
    pub von: usize,
    pub sekunde: f64,
}

/// Welche Spalten einer Tabelle gelesen wurden.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabellenInfo {
    pub blatt: Option<String>,
    pub textspalte: String,
    pub datumsspalte: Option<String>,
    pub gruppenspalte: Option<String>,
}

/// Eine Tabellenzeile in einer Quelle: Sie beginnt bei Byte `von` im Text der Quelle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Zeile {
    /// Zeilennummer wie im Tabellenprogramm (Kopfzeile ist 1).
    pub nr: usize,
    pub von: usize,
    /// `JJJJ-MM-TT`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datum: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gruppe: Option<String>,
}

/// Eine Zeile, wie sie zum Hinzufügen einer Tabelle übergeben wird.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeueZeile {
    pub nr: usize,
    pub text: String,
    pub datum: Option<String>,
    pub gruppe: Option<String>,
}

/// Ein Projekt: Quellen und die letzte Analyse.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Projekt {
    pub format: u32,
    pub id: String,
    pub name: String,
    /// Die Frage, die die Analyse beantworten soll (freiwillig), etwa „Wie kommt die neue
    /// Stadtbibliothek an?“. Sie steht über dem Bericht; ohne Frage steht dort der Name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frage: Option<String>,
    pub angelegt: DateTime<Utc>,
    pub geaendert: DateTime<Utc>,
    pub quellen: Vec<Quelle>,
    pub analyse: Option<Analyse>,
    /// Von Hand bewertete Abschnitte (Prüfansicht, freiwillig): Maßstab für das Verfahren an den
    /// eigenen Texten.
    #[serde(default)]
    pub pruefungen: Vec<Pruefung>,
    /// Ein Ereignis, an dem sich die Quellen in „davor“ und „ab dann“ teilen lassen (freiwillig),
    /// etwa ein Spieltag, eine Eröffnung oder eine Wahl.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stichtag: Option<Stichtag>,
    /// „Worum es geht“: was in den Quellen steht. Gilt nur, solange die Quellen dieselben sind
    /// ([`Projekt::zusammenfassung_zu`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zusammenfassung: Option<crate::zusammenfassung::Zusammenfassung>,
}

/// Ein Stichtag: ein Ereignis mit Namen und Datum (`JJJJ-MM-TT`, `JJJJ-MM` oder `JJJJ`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stichtag {
    pub name: String,
    pub datum: String,
}

/// Ein von Hand bewerteter Abschnitt. Bewertet wird blind, ohne die Antwort des Verfahrens zu
/// sehen. Die Prüfung gilt für jeden Abschnitt mit genau diesem Text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pruefung {
    pub text: String,
    pub klasse: Klasse,
    pub zeit: DateTime<Utc>,
}

/// Was ein Verfahren über sich sagt; steht in jeder Analyse und in jedem Bericht.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerfahrenInfo {
    pub kennung: String,
    pub name: String,
    pub fassung: String,
    /// Kurz, wie es arbeitet (für den Abschnitt „Methode“).
    pub beschreibung: String,
    /// Sind die Ergebnisse für Aussagen geeignet? Eine Demo ist es nicht.
    pub belastbar: bool,
    /// Gemessen, aber unter dem Ziel für „belastbar“, und doch so gut, dass das Ergebnis für
    /// vorläufige Schlüsse taugt ([`referenz::vorlaeufig`](crate::referenz::vorlaeufig)). Sonst,
    /// wenn nicht belastbar: Vorschau.
    #[serde(default)]
    pub vorlaeufig: bool,
    /// Wichtige Einschränkungen in einem Satz.
    pub hinweis: String,
    /// Nennt das Verfahren zu jedem Beleg seinen Gegenstand (Sprachmodell)? Sonst werden
    /// Gegenstände aus großgeschriebenen Wörtern angenähert.
    #[serde(default)]
    pub gegenstaende_genannt: bool,
    /// Messung an einem Datensatz mit bekannter Bewertung, wenn es für dieses Verfahren eine gibt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referenz: Option<crate::referenz::Referenzmessung>,
    /// Weitere Messungen zum Vergleich; sie entscheiden nicht, ob das Verfahren belastbar ist.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weitere_referenzen: Vec<crate::referenz::Referenzmessung>,
}

/// Ein Wort, auf dem eine Bewertung beruht. `von` und `bis` zählen UTF-16-Einheiten im Text
/// des Abschnitts (so markiert die Oberfläche direkt im angezeigten Text).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Beleg {
    pub von: usize,
    pub bis: usize,
    pub wort: String,
    /// `positiv` oder `negativ`, nach einer Verneinung schon umgekehrt.
    pub richtung: Klasse,
    pub verneint: bool,
    /// Worüber geurteilt wird, wenn das Verfahren es nennt (Sprachmodell).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gegenstand: Option<String>,
}

/// Ein Abschnitt (meist ein Satz) einer Quelle mit seiner Bewertung. Die Abschnitte einer Quelle
/// ergeben aneinandergereiht genau ihren Text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Abschnitt {
    pub quelle_id: String,
    /// Laufende Nummer innerhalb der Quelle, ab 1.
    pub nr: usize,
    pub text: String,
    pub klasse: Klasse,
    pub belege: Vec<Beleg>,
    /// Kurze Hinweise wie „Verneinung“ oder „Frage“.
    pub hinweise: Vec<String>,
    /// Bei Tabellen: Nummer der Zeile, aus der der Abschnitt stammt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zeile: Option<usize>,
    /// Datum der Zeile oder, sonst, das Veröffentlichungsdatum der Quelle (`JJJJ-MM-TT`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datum: Option<String>,
    /// Bei Tabellen: Gruppe der Zeile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gruppe: Option<String>,
    /// Bei Abschriften: Sekunde in der Aufnahme, an der der Abschnitt (ungefähr) beginnt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zeit: Option<f64>,
    /// Hat nicht das gemessene Verfahren entschieden, sondern du oder die App mit deinen
    /// Beispielen? Nur bei Abschnitten, die das Verfahren strittig ließ (`crate::entscheidung`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entscheid: Option<Entscheid>,
}

/// Wer über einen Abschnitt entschieden hat, den das gemessene Verfahren strittig ließ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntschiedenVon {
    /// Du selbst, im Training.
    Du,
    /// Beide Modelle einig, nachdem sie deine Beispiele gelesen haben.
    Beispiele,
}

/// Ein Urteil über einen Abschnitt: Klasse, Belege und Hinweise.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Urteil {
    pub klasse: Klasse,
    #[serde(default)]
    pub belege: Vec<Beleg>,
    #[serde(default)]
    pub hinweise: Vec<String>,
}

/// Entscheidung über einen strittigen Abschnitt. Das Urteil des gemessenen Verfahrens bleibt
/// erhalten: So lässt sich die Entscheidung zurücknehmen, und die Übereinstimmung mit dir wird nur
/// an Urteilen gemessen, die wirklich vom Verfahren stammen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entscheid {
    pub von: EntschiedenVon,
    /// Das strittige Urteil des gemessenen Verfahrens.
    pub verfahren: Urteil,
    /// Das Urteil mit deinen Beispielen, wenn es eines gibt. Es bleibt auch dann erhalten, wenn du
    /// danach selbst entscheidest: Daran misst die App, wie gut deine Beispiele wirken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beispiele: Option<Urteil>,
}

/// Anteil einer Klasse an den bewertbaren Abschnitten mit 95-%-Intervall (Wilson).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Anteil {
    pub klasse: Klasse,
    pub anzahl: usize,
    pub anteil: f64,
    pub unten: f64,
    pub oben: f64,
}

/// Kennzahlen über eine Menge von Abschnitten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kennzahlen {
    pub abschnitte: usize,
    pub bewertbar: usize,
    pub nicht_beurteilbar: usize,
    /// Je bewertbarer Klasse (positiv, neutral, negativ, gemischt).
    pub anteile: Vec<Anteil>,
    /// Stimmungssaldo: Anteil positiv minus Anteil negativ (von −1 bis 1); das Intervall dazu
    /// liefert [`crate::statistik::saldo_intervall`] aus den Anzahlen.
    pub saldo: Option<f64>,
    /// Weniger als 30 bewertbare Abschnitte: Anteile schwanken stark.
    pub kleine_stichprobe: bool,
    /// Vorsichtige Gesamtaussage, siehe [`Tendenz`].
    pub tendenz: Tendenz,
}

/// Gesamtaussage über positiv gegen negativ. Eine Seite überwiegt nur, wenn das 95-%-Intervall
/// des Saldos ganz über oder ganz unter null liegt und es genug wertende Abschnitte gibt
/// ([`crate::statistik::tendenz`]): dasselbe Maß, das der Tacho zeigt. Sonst lieber „kein
/// deutlicher Unterschied“ als eine Aussage, die die Daten nicht tragen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tendenz {
    Positiv,
    Negativ,
    Ausgeglichen,
    Offen,
}

impl Tendenz {
    /// Kurze Schlagzeile für Oberfläche und Bericht.
    pub fn schlagzeile(self) -> &'static str {
        match self {
            Tendenz::Positiv => "Mehr Lob als Kritik",
            Tendenz::Negativ => "Mehr Kritik als Lob",
            Tendenz::Ausgeglichen => "Kein deutlicher Unterschied",
            Tendenz::Offen => "Nichts einzuordnen",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuellenKennzahlen {
    pub quelle_id: String,
    pub titel: String,
    pub kennzahlen: Kennzahlen,
}

/// Ein Gegenstand (ein Kandidat dafür), über den in den Quellen gesprochen wird.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gegenstand {
    pub name: String,
    /// Weitere Wortformen, die hier mitgezählt sind („Preise“ bei „Preis“).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formen: Vec<String>,
    pub nennungen: usize,
    pub positiv: usize,
    pub neutral: usize,
    pub negativ: usize,
    pub gemischt: usize,
    /// (positiv − negativ) / Nennungen in bewertbaren Abschnitten, von -1 bis 1.
    pub saldo: f64,
}

/// Das Ergebnis einer Analyse.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analyse {
    pub erstellt: DateTime<Utc>,
    pub verfahren: VerfahrenInfo,
    /// Kennung und SHA-256 jeder analysierten Quelle (zeigt, ob die Analyse noch aktuell ist).
    pub pruefsummen: Vec<(String, String)>,
    pub abschnitte: Vec<Abschnitt>,
    pub kennzahlen: Kennzahlen,
    pub je_quelle: Vec<QuellenKennzahlen>,
    pub gegenstaende: Vec<Gegenstand>,
    /// Verlauf über die Zeit, wenn Abschnitte aus mindestens zwei Zeiträumen ein Datum haben.
    #[serde(default)]
    pub zeitraum: Option<Zeitreihe>,
    /// Vergleich nach Gruppen, wenn Tabellenzeilen mindestens zwei Gruppen haben.
    #[serde(default)]
    pub gruppen: Option<Gruppen>,
    /// Mit welchen Beispielen die strittigen Abschnitte zuletzt nachgerechnet wurden (Prüfsumme
    /// der Anleitung, `crate::sorgfalt::beispiel_lauf`); leer, wenn noch nie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beispiele: Option<String>,
}

/// Zeiteinheit eines Verlaufs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Zeiteinheit {
    Tag,
    Woche,
    Monat,
    Jahr,
    Jahrzehnt,
    Jahrhundert,
}

impl Zeiteinheit {
    pub fn name(self) -> &'static str {
        match self {
            Zeiteinheit::Tag => "Tag",
            Zeiteinheit::Woche => "Woche",
            Zeiteinheit::Monat => "Monat",
            Zeiteinheit::Jahr => "Jahr",
            Zeiteinheit::Jahrzehnt => "Jahrzehnt",
            Zeiteinheit::Jahrhundert => "Jahrhundert",
        }
    }

    /// „3 Tage“, „1 Woche“, „12 Jahrzehnte“
    pub fn anzahl(self, n: usize) -> String {
        let (ein, viele) = match self {
            Zeiteinheit::Tag => ("Tag", "Tage"),
            Zeiteinheit::Woche => ("Woche", "Wochen"),
            Zeiteinheit::Monat => ("Monat", "Monate"),
            Zeiteinheit::Jahr => ("Jahr", "Jahre"),
            Zeiteinheit::Jahrzehnt => ("Jahrzehnt", "Jahrzehnte"),
            Zeiteinheit::Jahrhundert => ("Jahrhundert", "Jahrhunderte"),
        };
        if n == 1 {
            format!("1 {ein}")
        } else {
            format!("{n} {viele}")
        }
    }
}

/// Ein Zeitraum eines Verlaufs mit den Kennzahlen seiner Abschnitte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Zeitpunkt {
    /// Erster Tag des Zeitraums (`JJJJ-MM-TT`).
    pub von: String,
    /// Kurze Bezeichnung: „28.11.2026“, „KW 48/2026“, „Nov 2026“, „2026“, „1860er“ oder „19. Jh.“.
    pub bezeichnung: String,
    pub kennzahlen: Kennzahlen,
    /// So viele leere Zeiträume liegen ausgelassen vor diesem (mindestens
    /// [`crate::zeit::LUECKE_MIN`]): Die Achse ist hier unterbrochen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub luecke_davor: Option<usize>,
}

/// Verlauf über die Zeit: die Zeiträume vom ersten bis zum letzten Datum. Einzelne leere bleiben
/// als Lücke sichtbar, lange leere Strecken sind ausgelassen ([`Zeitpunkt::luecke_davor`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Zeitreihe {
    pub einheit: Zeiteinheit,
    pub punkte: Vec<Zeitpunkt>,
    /// Abschnitte ohne Datum (fehlen im Verlauf).
    pub ohne_datum: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GruppenKennzahlen {
    pub gruppe: String,
    /// Tabellenzeilen dieser Gruppe.
    pub beitraege: usize,
    pub kennzahlen: Kennzahlen,
}

/// Vergleich nach Gruppen (Spalte einer Tabelle), die größten zuerst.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gruppen {
    /// Name der Gruppenspalte, wenn alle Tabellen dieselbe nutzen.
    pub spalte: Option<String>,
    pub je_gruppe: Vec<GruppenKennzahlen>,
    /// So viele kleinere Gruppen sind unter „Übrige“ zusammengefasst.
    pub zusammengefasst: usize,
    /// Abschnitte aus Tabellenzeilen ohne Gruppe (fehlen im Vergleich).
    pub ohne_gruppe: usize,
}

/// Ein Fehler bei der Eingabe, in einfachen Worten.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eingabefehler(pub String);

impl std::fmt::Display for Eingabefehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Eingabefehler {}

/// Meldung, wenn sich eine Datumsangabe nicht lesen lässt.
pub const DATUM_FEHLER: &str = "Dieses Datum lässt sich nicht lesen. Möglich sind ein Tag (14.5.2026), ein Monat (Mai 2026) oder ein Jahr (1863), das Jahr immer vollständig.";

/// SHA-256 als Hexziffern.
pub fn pruefsumme(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

fn name_pruefen(name: &str) -> Result<String, Eingabefehler> {
    let n: String = name.trim().chars().filter(|c| !c.is_control()).collect();
    if n.is_empty() {
        return Err(Eingabefehler("Bitte gib dem Projekt einen Namen.".into()));
    }
    if n.chars().count() > NAME_MAX {
        return Err(Eingabefehler(format!("Der Name ist zu lang (höchstens {NAME_MAX} Zeichen).")));
    }
    Ok(n)
}

impl Projekt {
    pub fn neu(name: &str) -> Result<Projekt, Eingabefehler> {
        let jetzt = Utc::now();
        Ok(Projekt {
            format: PROJEKTFORMAT,
            id: uuid::Uuid::new_v4().to_string(),
            name: name_pruefen(name)?,
            frage: None,
            angelegt: jetzt,
            geaendert: jetzt,
            quellen: Vec::new(),
            analyse: None,
            pruefungen: Vec::new(),
            stichtag: None,
            zusammenfassung: None,
        })
    }

    pub fn umbenennen(&mut self, name: &str) -> Result<(), Eingabefehler> {
        self.name = name_pruefen(name)?;
        self.geaendert = Utc::now();
        Ok(())
    }

    /// Setzt die Frage der Analyse; leer heißt: keine Frage.
    pub fn frage_setzen(&mut self, frage: &str) -> Result<(), Eingabefehler> {
        let frage = frage.split_whitespace().collect::<Vec<_>>().join(" ");
        if frage.chars().count() > 200 {
            return Err(Eingabefehler("Die Frage ist zu lang (höchstens 200 Zeichen).".into()));
        }
        self.frage = (!frage.is_empty()).then_some(frage);
        self.geaendert = Utc::now();
        Ok(())
    }

    /// Die Überschrift für Berichte: die Frage, sonst der Name.
    pub fn ueberschrift(&self) -> &str {
        self.frage.as_deref().unwrap_or(&self.name)
    }

    /// Fügt eine Quelle hinzu. Zeilenenden werden vereinheitlicht (`\n`), sonst bleibt der Text,
    /// wie er ist. Leere Texte und zu große werden abgelehnt.
    pub fn quelle_hinzufuegen(&mut self, art: QuellenArt, titel: &str, text: &str, herkunft: Option<String>) -> Result<&mut Quelle, Eingabefehler> {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if text.trim().is_empty() {
            return Err(Eingabefehler("Die Quelle enthält keinen Text.".into()));
        }
        if text.len() > QUELLE_MAX_BYTES {
            return Err(Eingabefehler(format!("Die Quelle ist zu groß (höchstens {} MB Text).", QUELLE_MAX_BYTES / 1024 / 1024)));
        }
        let titel = {
            let t: String = titel.trim().chars().filter(|c| !c.is_control()).take(200).collect();
            if t.is_empty() {
                format!("Quelle {}", self.quellen.len() + 1)
            } else {
                t
            }
        };
        let jetzt = Utc::now();
        self.quellen.push(Quelle {
            id: uuid::Uuid::new_v4().to_string(),
            art,
            titel,
            sha256: pruefsumme(&text),
            zeichen: text.chars().count(),
            text,
            herkunft,
            hinzugefuegt: jetzt,
            format: None,
            datum: None,
            datum_von_hand: false,
            hinweise: Vec::new(),
            original: None,
            tabelle: None,
            zeilen: Vec::new(),
            zeitmarken: Vec::new(),
            erkennung: None,
        });
        self.geaendert = jetzt;
        Ok(self.quellen.last_mut().expect("eben hinzugefügt"))
    }

    /// Fügt eine Tabelle als eine Quelle hinzu: Die Texte der Zeilen stehen durch eine Leerzeile
    /// getrennt hintereinander, [`Quelle::zeilen`] merkt sich, wo jede beginnt.
    pub fn tabelle_hinzufuegen(
        &mut self,
        art: QuellenArt,
        titel: &str,
        herkunft: Option<String>,
        info: TabellenInfo,
        zeilen: Vec<NeueZeile>,
    ) -> Result<&mut Quelle, Eingabefehler> {
        let mut text = String::new();
        let mut lagen = Vec::with_capacity(zeilen.len());
        for z in zeilen {
            let t = z.text.replace("\r\n", "\n").replace('\r', "\n");
            let t = t.trim();
            if t.is_empty() {
                continue;
            }
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            lagen.push(Zeile { nr: z.nr, von: text.len(), datum: z.datum, gruppe: z.gruppe });
            text.push_str(t);
        }
        if lagen.is_empty() {
            return Err(Eingabefehler("Die Tabelle enthält keinen Text.".into()));
        }
        let q = self.quelle_hinzufuegen(art, titel, &text, herkunft)?;
        q.tabelle = Some(info);
        q.zeilen = lagen;
        Ok(q)
    }

    /// Setzt von Hand, wann eine Quelle entstanden ist: „14.5.2026“, „Mai 2026“ oder „1863“; leer
    /// entfernt die Angabe. Die Bewertungen einer vorhandenen Analyse bleiben, nur Zeitraum und
    /// Verlauf werden neu gezählt. Tabellen mit Datumsspalte nehmen kein Datum an: Dort hat
    /// jede Zeile ihr eigenes.
    pub fn datum_setzen(&mut self, quelle_id: &str, eingabe: &str) -> Result<(), Eingabefehler> {
        let datum = match eingabe.trim() {
            "" => None,
            e => Some(crate::datum::Datum::lesen(e).ok_or_else(|| Eingabefehler(DATUM_FEHLER.into()))?.iso()),
        };
        let q = self.quellen.iter_mut().find(|q| q.id == quelle_id).ok_or_else(|| Eingabefehler("Diese Quelle gibt es in der Analyse nicht.".into()))?;
        if q.tabelle.as_ref().is_some_and(|t| t.datumsspalte.is_some()) {
            return Err(Eingabefehler("In dieser Tabelle hat jede Zeile ihr eigenes Datum (aus der Datumsspalte).".into()));
        }
        q.datum_von_hand = datum.is_some();
        q.datum = datum.clone();
        if let Some(mut a) = self.analyse.take() {
            for x in a.abschnitte.iter_mut().filter(|x| x.quelle_id == quelle_id) {
                x.datum = datum.clone();
            }
            crate::entscheidung::neu_zaehlen(self, &mut a);
            self.analyse = Some(a);
        }
        self.geaendert = Utc::now();
        Ok(())
    }

    /// Setzt den Stichtag (Name und Datum) oder entfernt ihn, wenn beides leer ist.
    pub fn stichtag_setzen(&mut self, name: &str, datum: &str) -> Result<(), Eingabefehler> {
        let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).collect();
        if name.is_empty() && datum.trim().is_empty() {
            self.stichtag = None;
            self.geaendert = Utc::now();
            return Ok(());
        }
        if name.is_empty() {
            return Err(Eingabefehler("Bitte gib dem Stichtag einen Namen, etwa „Spieltag“ oder „Eröffnung“.".into()));
        }
        if name.chars().count() > 60 {
            return Err(Eingabefehler("Der Name des Stichtags ist zu lang (höchstens 60 Zeichen).".into()));
        }
        let datum = crate::datum::Datum::lesen(datum).ok_or_else(|| Eingabefehler(DATUM_FEHLER.into()))?.iso();
        self.stichtag = Some(Stichtag { name, datum });
        self.geaendert = Utc::now();
        Ok(())
    }

    pub fn quelle_entfernen(&mut self, id: &str) -> Result<(), Eingabefehler> {
        let vorher = self.quellen.len();
        self.quellen.retain(|q| q.id != id);
        if self.quellen.len() == vorher {
            return Err(Eingabefehler("Diese Quelle gibt es im Projekt nicht.".into()));
        }
        self.geaendert = Utc::now();
        Ok(())
    }

    /// Speichert die Bewertung von Hand für einen Abschnittstext (ersetzt eine frühere).
    pub fn pruefen(&mut self, text: &str, klasse: Klasse) {
        let text = text.trim();
        self.pruefungen.retain(|p| p.text != text);
        self.pruefungen.push(Pruefung { text: text.to_string(), klasse, zeit: Utc::now() });
        self.geaendert = Utc::now();
    }

    /// Nimmt die Bewertung von Hand für einen Abschnittstext zurück.
    pub fn pruefung_entfernen(&mut self, text: &str) {
        let text = text.trim();
        self.pruefungen.retain(|p| p.text != text);
        self.geaendert = Utc::now();
    }

    /// Passt die Analyse noch zu den Quellen (gleiche Quellen, gleiche Prüfsummen)?
    pub fn analyse_aktuell(&self, a: &Analyse) -> bool {
        self.pruefsummen() == a.pruefsummen
    }

    /// Kennung und Prüfsumme jeder Quelle, wie sie jetzt sind.
    pub fn pruefsummen(&self) -> Vec<(String, String)> {
        self.quellen.iter().map(|q| (q.id.clone(), q.sha256.clone())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frage_setzen_und_ueberschrift() {
        let mut p = Projekt::neu("Bibliothek").unwrap();
        assert_eq!(p.ueberschrift(), "Bibliothek");
        p.frage_setzen("  Wie kommt die   neue Bibliothek an?  ").unwrap();
        assert_eq!(p.frage.as_deref(), Some("Wie kommt die neue Bibliothek an?"));
        assert_eq!(p.ueberschrift(), "Wie kommt die neue Bibliothek an?");
        assert!(p.frage_setzen(&"x".repeat(201)).is_err());
        p.frage_setzen(" ").unwrap();
        assert_eq!(p.frage, None);
        // Ohne Frage fehlt das Feld in der Datei, alte Dateien ohne Feld lassen sich lesen.
        let json = serde_json::to_string(&p).unwrap();
        assert!(!json.contains("frage"));
        assert_eq!(serde_json::from_str::<Projekt>(&json).unwrap().frage, None);
    }

    #[test]
    fn quellen_werden_geprueft_und_gezaehlt() {
        let mut p = Projekt::neu("  Umfrage Mensa  ").unwrap();
        assert_eq!(p.name, "Umfrage Mensa");
        assert!(Projekt::neu("   ").is_err());
        assert!(Projekt::neu(&"x".repeat(NAME_MAX + 1)).is_err());
        let q = p.quelle_hinzufuegen(QuellenArt::Eingabe, "", "Zeile eins\r\nZeile zwei", None).unwrap();
        assert_eq!(q.text, "Zeile eins\nZeile zwei");
        assert_eq!(q.titel, "Quelle 1");
        assert_eq!(q.zeichen, 21);
        assert_eq!(q.sha256, pruefsumme("Zeile eins\nZeile zwei"));
        assert!(p.quelle_hinzufuegen(QuellenArt::Eingabe, "leer", " \n\t ", None).is_err());
        let id = p.quellen[0].id.clone();
        p.quelle_entfernen(&id).unwrap();
        assert!(p.quellen.is_empty());
        assert!(p.quelle_entfernen(&id).is_err());
    }

    #[test]
    fn projekt_als_json_mit_camel_case() {
        let mut p = Projekt::neu("Test").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Datei, "a.txt", "Text", Some("a.txt".into())).unwrap();
        let j = serde_json::to_value(&p).unwrap();
        assert!(j["quellen"][0]["hinzugefuegt"].is_string());
        assert_eq!(j["quellen"][0]["art"], "datei");
        let zurueck: Projekt = serde_json::from_value(j).unwrap();
        assert_eq!(zurueck, p);
    }

    #[test]
    fn tabelle_als_quelle() {
        let mut p = Projekt::neu("Umfrage").unwrap();
        let info = TabellenInfo { blatt: None, textspalte: "Antwort".into(), datumsspalte: Some("Datum".into()), gruppenspalte: None };
        let z = |nr, t: &str, d: Option<&str>| NeueZeile { nr, text: t.into(), datum: d.map(Into::into), gruppe: None };
        let q = p
            .tabelle_hinzufuegen(
                QuellenArt::Datei,
                "umfrage.csv",
                Some("umfrage.csv".into()),
                info.clone(),
                vec![z(2, " Gut. ", Some("2026-11-28")), z(3, "  ", None), z(4, "Zwei\r\nZeilen.", None)],
            )
            .unwrap();
        assert_eq!(q.text, "Gut.\n\nZwei\nZeilen.");
        assert_eq!(q.zeilen, vec![Zeile { nr: 2, von: 0, datum: Some("2026-11-28".into()), gruppe: None }, Zeile { nr: 4, von: 6, datum: None, gruppe: None }]);
        assert_eq!(q.tabelle.as_ref().unwrap().textspalte, "Antwort");
        assert!(p.tabelle_hinzufuegen(QuellenArt::Datei, "leer", None, info, vec![z(2, " ", None)]).is_err());
        let j = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Projekt>(&j).unwrap(), p);
        // Ältere Projekte ohne Tabellenfelder lassen sich weiter lesen.
        let mut alt = serde_json::to_value(&p).unwrap();
        alt["quellen"][0].as_object_mut().unwrap().remove("zeilen");
        alt["quellen"][0].as_object_mut().unwrap().remove("tabelle");
        assert!(serde_json::from_value::<Projekt>(alt).unwrap().quellen[0].zeilen.is_empty());
    }

    #[test]
    fn pruefsumme_ist_sha256() {
        assert_eq!(pruefsumme("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}

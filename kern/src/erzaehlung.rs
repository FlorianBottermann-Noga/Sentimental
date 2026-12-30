//! Die Erzählung einer Analyse: alle Texte und Daten des vorderen Teils eines Berichts, einmal
//! berechnet.
//!
//! Ein Bericht ist zuerst ein Text zum Lesen, den jeder versteht. Er beginnt mit „Worum es geht“,
//! dem Inhalt der Quellen ([`crate::zusammenfassung`]). Dann folgt, wie darüber geschrieben wird:
//! die Antwort in einem Satz, ein Tacho, „Kurz gesagt“, natürliche Häufigkeiten („etwa 4 von 10
//! Textstellen loben“), was gelobt und was kritisiert wird, wo die Texte uneins sind, Stimmen
//! aus den Texten, die Wortwolke und die Quellen. Alles Weitere steht unter „Einzelheiten“, im
//! HTML-Bericht und in der App in Feldern zum Aufklappen: der Vergleich der Quellen, ihr
//! Zeitraum, „Wie sicher ist das?“, eine kurze Erklärung, genaue Zahlen und die Methode (siehe
//! [`crate::bericht`]).
//!
//! „Worum es geht“ formuliert ein Sprachmodell, das nur Belegtes schreiben darf. Alle anderen
//! Absätze entstehen hier nach festen Regeln aus den gezählten Ergebnissen: In jedem Satz steht
//! nur, was die Zahlen tragen, und derselbe Stand ergibt denselben Text. Welche Modelle gerechnet
//! haben, nennt kein Bericht; die App hält es zur Analyse fest.
//!
//! HTML, PDF, Kurzfassung, Markdown und die Übersicht der App lesen den vorderen Teil von hier,
//! damit der Wortlaut überall gleich ist. Für die App ist alles serialisierbar (camelCase).
//!
//! Regeln (docs/KONZEPT.md, Abschnitt 2):
//! - Die Antwort folgt der vorsichtigen [`Tendenz`]: Eine Seite „überwiegt“ nur, wenn das
//!   95-%-Intervall des Saldos ganz auf ihrer Seite liegt und genug Textstellen werten.
//! - Jede Häufigkeit hat ihre Spanne (95-%-Intervall nach Wilson), nach außen auf Zehntel
//!   gerundet, damit sie nie schmaler aussieht, als sie ist.
//! - Jede Aussage über Gelobtes oder Kritisiertes zeigt einen wörtlichen Beleg.
//! - Im vorderen Teil heißen Abschnitte „Textstellen“, positiv „Lob“ und negativ „Kritik“.
//! - Der Bericht ist eine Lesart der Quellen, kein Beweis: Der Text sagt „scheint“ und „in den
//!   Texten“, und „Wie sicher ist das?“ nennt die Grenzen. Er beschreibt, wie geschrieben wird,
//!   nicht, wie etwas oder jemand ist.
//! - Ein Unterschied zwischen Teilen (Quellen, Zeitabschnitte, vor und ab einem Stichtag) heißt
//!   nur „deutlich“, wenn sich die 95-%-Intervalle der beiden Salden nicht überschneiden. Das
//!   ist strenger als die Gesamtaussage, weil viele solche Vergleiche möglich sind.

use crate::bericht::{abgerufen, anteil_von, anzahl, aus_dem_netz, format_name, fundstelle, gruppen_titel, nach_quelle, stimmen, vorschau, VERLAUF_FELDER, WENIG};
use crate::datum::{Datum, Spanne};
use crate::grafik::Symbol;
use crate::modell::{Abschnitt, Analyse, Anteil, Beleg, Erkennungsart, Kennzahlen, Klasse, Projekt, Quelle, QuellenArt, Tendenz};
use crate::statistik::WERTEND_MIN;
use crate::zeit::Zeitraum;
use crate::zusammenfassung::{quellen_von, Satz};
use serde::Serialize;
use std::collections::HashMap;
use std::fmt::Write as _;

/// So viele Gegenstände zeigen „Was gut ankommt“ und „Was kritisiert wird“ höchstens.
pub const THEMEN_MAX: usize = 4;
/// So viele Themen zeigt „Wo die Texte uneins sind“ höchstens.
pub const UNEINS_MAX: usize = 3;
/// So viele Stimmen je Richtung (Lob, Kritik).
pub const STIMMEN_JE_RICHTUNG: usize = 2;
/// Längster Beleg in Zeichen, der ungekürzt erscheint (längere enden mit „…“).
pub const BELEG_MAX: usize = 160;
/// Ab so vielen Quellen steht beim Vergleich der beiden Enden der Hinweis auf den Zufall.
pub const VIELE_QUELLEN: usize = 7;

/// Ab so vielen eingeordneten Textstellen kann eine Quelle als freundlichste oder kritischste
/// genannt werden.
const QUELLE_MIN: usize = 5;
/// Unter diesem Betrag des Saldos halten sich Lob und Kritik „ungefähr die Waage“.
pub const WAAGE: f64 = 0.05;

/// Alles für den vorderen Teil eines Berichts, in der Reihenfolge des Berichts.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Erzaehlung {
    /// Überzeile, Titel und die Antwort in einem Satz.
    pub kopf: Kopf,
    /// „Worum es geht“: der Inhalt der Quellen; `None`, solange es keine Zusammenfassung gibt.
    pub worum: Option<Worum>,
    /// Überschrift über Antwort und Tacho, wenn davor „Worum es geht“ steht.
    pub stimmung: Option<String>,
    /// „Kurz gesagt“: das Bild in wenigen Sätzen, mit Vorbehalt.
    pub kurz: Lesetext,
    /// Tacho und Kacheln mit natürlichen Häufigkeiten.
    pub blick: Blick,
    /// „Was gut ankommt“: die am häufigsten gelobten Gegenstände.
    pub lob: Themen,
    /// „Was kritisiert wird“: die am häufigsten kritisierten Gegenstände.
    pub kritik: Themen,
    /// „Wo die Texte uneins sind“; `None`, wenn kein Thema Lob und Kritik zugleich bekommt.
    pub uneins: Option<Uneins>,
    /// Wenige starke Zitate mit Fundstelle.
    pub stimmen: Stimmen,
    /// Überschrift und Lesehilfe der Wortwolke; `None`, wenn kein Wort oft genug vorkommt.
    pub wortwolke: Option<Teil>,
    /// Vergleich der Quellen, Verlauf durch den Text und nach Gruppen.
    pub entwicklung: Entwicklung,
    /// „Aus welcher Zeit die Quellen stammen“; `None`, wenn keine Textstelle ein Datum hat.
    pub zeit: Option<Zeitteil>,
    /// „Wie sicher ist das?“: was der Bericht sagen kann und was nicht.
    pub sicherheit: Sicherheit,
    /// „Kurz erklärt“: was eine Sentimentanalyse ist, in drei Schritten.
    pub erklaerung: Erklaerung,
    /// Karten der Quellen.
    pub quellen: Quellenteil,
    /// Überschrift und Einleitung des hinteren Teils („Einzelheiten“).
    pub weitere: Teil,
}

/// „Worum es geht“: was in den Quellen steht, als kurze Geschichte.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Worum {
    /// „Worum es geht“
    pub ueberzeile: String,
    /// Die Schlagzeile; fehlt sie, trägt die Überzeile den Teil allein.
    pub ueberschrift: Option<String>,
    /// Worum es geht, in ein bis drei Sätzen.
    pub einstieg: Quellenabsatz,
    /// Die wichtigsten Angaben, etwa „Endstand“ und „2:1“.
    pub eckdaten: Vec<Fakt>,
    pub kapitel: Vec<Quellenabsatz>,
    /// „Was jede Quelle sagt“; leer bei einer einzigen Quelle.
    pub je_quelle: Vec<Quellenabsatz>,
    /// Wie der Text entstanden ist und was er nicht sagt.
    pub hinweis: String,
}

/// Ein Absatz und die Quellen, auf denen er beruht (leer, wenn es nur eine Quelle gibt).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quellenabsatz {
    pub titel: Option<String>,
    pub text: String,
    pub quellen: Vec<Verweis>,
}

/// Verweis auf eine Quelle: ihre Nummer im Teil „Quellen“ und ihr Titel.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verweis {
    pub nummer: usize,
    pub titel: String,
}

/// Überschrift und Lesehilfe (ein Satz, wie man das Bild liest) eines Teils.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Teil {
    /// Überschrift des Teils.
    pub ueberschrift: String,
    /// Ein bis zwei Sätze, wie man das Bild liest.
    pub lesehilfe: String,
}

/// Überschrift und Absätze zum Lesen.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lesetext {
    /// „Kurz gesagt“
    pub ueberschrift: String,
    /// Zuerst das Bild, zuletzt der Vorbehalt.
    pub absaetze: Vec<String>,
}

/// Der Kopf des Berichts.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kopf {
    /// „Sentimentanalyse · erstellt am 22.12.2026“ (Datum der Analyse in Ortszeit, nicht der
    /// Zeitraum der Quellen).
    pub ueberzeile: String,
    /// Die Frage der Analyse, sonst der Projektname ([`Projekt::ueberschrift`]).
    pub titel: String,
    /// Ist der Titel die Frage (und nicht der Projektname)?
    pub ist_frage: bool,
    /// Die Antwort in einem Satz in einfacher Sprache, nach der [`Tendenz`].
    pub antwort: String,
    /// Ein bis zwei Sätze, wie sicher die Antwort ist.
    pub einordnung: String,
    /// „Ausgewertet: 37 Textstellen aus 3 Quellen. Zeitraum der Quellen: 14.–18. Mai 2026.“
    pub grundlage: String,
    /// Dasselbe als kurze Angaben: Textstellen, Quellen, Zeitraum der Quellen.
    pub fakten: Vec<Fakt>,
    /// „Eine Lesart dieser Quellen, kein Beweis.“
    pub vorbehalt: String,
    /// Hinweis, wenn das Verfahren nicht belastbar ist ([`crate::bericht::vorschau`]).
    pub vorschau: Option<String>,
    /// Derselbe Vorbehalt in einem Satz, den jeder versteht.
    pub vorschau_kurz: Option<String>,
    /// „Vorläufig“ oder „Vorschau“, wenn das Verfahren nicht belastbar ist
    /// ([`crate::bericht::kennzeichen`]).
    pub kennzeichen: Option<String>,
    /// Die Tendenz, aus der die Antwort folgt (`positiv`, `negativ`, `ausgeglichen`, `offen`).
    pub tendenz: Tendenz,
}

/// Eine kurze Angabe im Kopf: „79“ „Textstellen“.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fakt {
    pub wert: String,
    pub bezeichnung: String,
}

/// „Auf einen Blick“: Tacho, Kacheln und Verteilung.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Blick {
    /// „Auf einen Blick“
    pub ueberschrift: String,
    /// Der Absatz in Worten: was gezählt wurde.
    pub erzaehlt: String,
    /// Der Tacho; `None`, wenn nichts bewertbar war.
    pub tacho: Option<Zeiger>,
    /// Lob, Neutral, Kritik (leer, wenn nichts bewertbar war).
    pub kacheln: Vec<Kachel>,
    /// Alle Klassen mit Anzahl für den Balken der Verteilung (Lob, Neutral, Gemischt, Kritik,
    /// nicht beurteilbar).
    pub verteilung: Vec<Anzahl>,
    /// Kurze Sätze zu gemischten, strittigen und nicht einordenbaren Textstellen, zu
    /// Entscheidungen von Hand und zur kleinen Stichprobe.
    pub nebenbei: Vec<String>,
}

/// Der Stimmungstacho: Saldo (Anteil Lob minus Anteil Kritik) mit 95-%-Intervall (MOVER).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Zeiger {
    /// Saldo von −1 (nur Kritik) bis +1 (nur Lob).
    pub saldo: f64,
    /// Untere Grenze des 95-%-Intervalls.
    pub unten: f64,
    /// Obere Grenze des 95-%-Intervalls.
    pub oben: f64,
    /// „+0,14“
    pub wert: String,
    /// „−0,08 bis +0,35“ (nach außen gerundet)
    pub spanne: String,
    /// In Worten: „Auf 100 Textstellen kommen 14 mehr mit Lob als mit Kritik.“
    pub satz: String,
    /// Die Spanne in Worten: „Die Spanne reicht von 8 mehr mit Kritik bis 35 mehr mit Lob (95 %).“
    pub spanne_satz: String,
    /// Wie man den Tacho liest.
    pub lesehilfe: String,
}

/// Eine Kachel: eine Klasse als natürliche Häufigkeit mit Spanne.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kachel {
    /// `positiv`, `neutral` oder `negativ` (für die Farbe).
    pub klasse: Klasse,
    /// „Lob“, „Neutral“ oder „Kritik“.
    pub bezeichnung: String,
    /// „etwa 5 von 10“, „weniger als 1 von 10“, „keine“ oder „alle“.
    pub haeufigkeit: String,
    /// „Textstellen loben“ (bei „1 von 10“ in der Einzahl: „Textstellen lobt“).
    pub verb: String,
    /// Beides als Satz: „Etwa 5 von 10 Textstellen loben.“
    pub satz: String,
    /// Die Spanne (95-%-Intervall), nach außen auf Zehntel gerundet: „3 bis 7 von 10“.
    pub spanne: String,
    /// „17 von 37 gezählt“
    pub gezaehlt: String,
    /// Textstellen dieser Klasse.
    pub anzahl: usize,
    /// Bewertbare Textstellen (Nenner).
    pub von: usize,
    /// Genauer Anteil (0 bis 1) und sein 95-%-Intervall nach Wilson, für Grafiken.
    pub anteil: f64,
    pub unten: f64,
    pub oben: f64,
}

/// Eine Klasse mit Anzahl.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Anzahl {
    /// Die Klasse (für die Farbe).
    pub klasse: Klasse,
    /// „Lob“, „Neutral“, „Gemischt“, „Kritik“ oder „Nicht einordenbar“.
    pub bezeichnung: String,
    /// Textstellen dieser Klasse.
    pub anzahl: usize,
}

/// Die am häufigsten gelobten oder kritisierten Gegenstände.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Themen {
    /// „Was gut ankommt“ oder „Was kritisiert wird“.
    pub ueberschrift: String,
    /// Der Absatz in Worten: was am häufigsten gelobt (kritisiert) wird.
    pub erzaehlt: String,
    /// Was die Liste zeigt; bei angenäherten Gegenständen mit Hinweis darauf.
    pub lesehilfe: String,
    /// `Positiv` (gelobt) oder `Negativ` (kritisiert).
    pub klasse: Klasse,
    /// Höchstens [`THEMEN_MAX`], häufigste zuerst; leer, wenn es keine gibt.
    pub liste: Vec<Thema>,
}

/// Ein Gegenstand mit Beleg.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Thema {
    /// Name des Gegenstands („Lesesaal“).
    pub name: String,
    /// So oft gelobt (bzw. kritisiert): Textstellen mit diesem Gegenstand in dieser Richtung.
    pub anzahl: usize,
    /// „dreimal gelobt“, „einmal kritisiert“
    pub anzahl_text: String,
    /// Ein wörtlicher Beleg aus dem Text, ohne Anführungszeichen am Rand (die Berichte setzen
    /// ihn selbst in „…“); lange Textstellen gekürzt, mit „…“.
    pub beleg: Option<String>,
    /// Woher der Beleg stammt ([`crate::bericht::fundstelle`]).
    pub fundstelle: Option<String>,
}

/// „Wo die Texte uneins sind“: Themen, die Lob und Kritik zugleich bekommen.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Uneins {
    pub ueberschrift: String,
    /// Der Absatz in Worten.
    pub erzaehlt: String,
    pub lesehilfe: String,
    /// Höchstens [`UNEINS_MAX`], die strittigsten zuerst.
    pub liste: Vec<Streitpunkt>,
}

/// Ein Thema mit Lob und Kritik, je mit einem wörtlichen Beleg.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Streitpunkt {
    pub name: String,
    pub lob: usize,
    pub kritik: usize,
    /// „zweimal gelobt, dreimal kritisiert“
    pub anzahl_text: String,
    pub beleg_lob: Option<Zitat>,
    pub beleg_kritik: Option<Zitat>,
}

/// Ein wörtliches Zitat mit Fundstelle, ohne Anführungszeichen am Rand.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Zitat {
    pub text: String,
    pub fundstelle: Option<String>,
}

/// „Stimmen aus den Texten“.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stimmen {
    /// „Stimmen aus den Texten“
    pub ueberschrift: String,
    /// Was markiert ist.
    pub lesehilfe: String,
    /// Abwechselnd Lob und Kritik.
    pub liste: Vec<Stimme>,
}

/// Ein Zitat: eine ganze Textstelle mit ihren Belegen.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stimme {
    /// `positiv` oder `negativ`.
    pub klasse: Klasse,
    /// „Lob“ oder „Kritik“.
    pub bezeichnung: String,
    /// Die Textstelle ohne Leerraum am Ende und ohne lose Anführungszeichen am Rand.
    pub text: String,
    /// Die Belege; `von` und `bis` zählen UTF-16-Einheiten in `text`.
    pub belege: Vec<Beleg>,
    /// Quelle und Stelle („interview.mp3, bei 1:05“, „umfrage.xlsx, Zeile 12“).
    pub fundstelle: Option<String>,
}

/// „Quelle für Quelle“: Vergleich der Quellen und der Verlauf durch jeden Text.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entwicklung {
    /// „Quelle für Quelle“, bei einer Quelle „Vom Anfang bis zum Ende des Textes“ oder „Von der
    /// ersten bis zur letzten Zeile“.
    pub ueberschrift: String,
    /// Der Absatz in Worten: wie sich die Quellen unterscheiden; `None` bei einer Quelle.
    pub erzaehlt: Option<String>,
    /// Lesehilfe zum Verlauf durch den Text.
    pub lesehilfe: String,
    /// Je Quelle ein Streifen.
    pub quellen: Vec<Verlaufszeile>,
    /// Nach Gruppen, wenn eine Tabelle Gruppen hat.
    pub gruppen: Option<Teil>,
}

/// Ein Streifen im Verlauf (die Felder liefert [`crate::bericht::verlauf_felder`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verlaufszeile {
    /// Die Quelle (`Quelle::id`).
    pub quelle_id: String,
    /// Titel der Quelle.
    pub titel: String,
    /// „12 Textstellen · 6 Lob · 4 Kritik“
    pub zusammenfassung: String,
}

/// „Aus welcher Zeit die Quellen stammen“: Zeitraum, Zeitbild und Vergleiche über die Zeit.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Zeitteil {
    pub ueberschrift: String,
    /// Der Absatz in Worten: Zeitraum, Zeitabschnitte, Stichtag, Anfang und Ende.
    pub erzaehlt: String,
    /// Was das Datum einer Quelle bedeutet (wann der Text entstand, nicht worüber er spricht).
    pub anmerkung: String,
    /// Wie man das Zeitbild liest; `None`, wenn alle datierten Textstellen aus einem Zeitraum
    /// stammen (dann gibt es kein Bild, siehe [`crate::zeitbild`]).
    pub lesehilfe: Option<String>,
    /// Der Zeitraum der Quellen mit Zeitabschnitten und Stichtag ([`crate::zeit::zeitraum`]).
    pub zeitraum: Zeitraum,
    /// Die datierten Quellen für das Zeitbild, die frühesten zuerst.
    pub strahl: Vec<Strahlpunkt>,
    /// Stichtag und Zeitabschnitte als Zeilen mit Balken.
    pub vergleiche: Vec<Zeitvergleich>,
}

/// Eine datierte Quelle im Zeitbild.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Strahlpunkt {
    pub titel: String,
    /// „14. Mai 2026“, „1863“, bei Tabellen die Spanne ihrer Zeilen: „3.–20. Mai 2026“.
    pub datum: String,
    pub textstellen: usize,
    /// Erster und letzter Zeitraum der Quelle: Lage in `Analyse::zeitraum.punkte` (beide 0,
    /// wenn es keinen Verlauf gibt).
    pub platz_von: usize,
    pub platz_bis: usize,
}

/// Ein Vergleich über die Zeit als Zeilen: vor und ab dem Stichtag oder die Zeitabschnitte.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Zeitvergleich {
    pub ueberschrift: String,
    pub zeilen: Vec<Vergleichszeile>,
}

/// Eine Zeile eines Vergleichs.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Vergleichszeile {
    pub name: String,
    /// „12 Textstellen · 3 Lob · 1 Kritik“
    pub zusammenfassung: String,
    /// Alle Klassen mit Anzahl (Reihenfolge wie im Balken).
    pub verteilung: Vec<Anzahl>,
    /// Weniger als [`WENIG`] bewertbare Textstellen.
    pub blass: bool,
}

/// „Wie sicher ist das?“: die Grenzen des Berichts in wenigen Punkten.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sicherheit {
    pub ueberschrift: String,
    /// Je Punkt ein kurzer Titel und zwei bis vier Sätze.
    pub punkte: Vec<Schritt>,
    /// Der Schlusssatz: keine absolute Richtigkeit, Verweis auf die Einzelheiten.
    pub schluss: String,
}

/// „Kurz erklärt: Was ist eine Sentimentanalyse?“
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Erklaerung {
    /// Die Überschrift als Frage.
    pub ueberschrift: String,
    /// Das Bild mit den zwei Textmarkern, in wenigen Sätzen.
    pub einleitung: String,
    /// Zerlegen, Einordnen, Auszählen.
    pub schritte: Vec<Schritt>,
}

/// Ein Schritt der Erklärung (Bild dazu: [`crate::grafik::schritt`]) oder ein Punkt unter „Wie
/// sicher ist das?“.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schritt {
    /// „Zerlegen“, „Einordnen“, „Auszählen“
    pub titel: String,
    /// Zwei bis vier Sätze mit den Zahlen dieser Analyse (Textstellen, Verfahren, gemessene Güte).
    pub text: String,
}

/// „Quellen“.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quellenteil {
    /// „Quellen“
    pub ueberschrift: String,
    /// Wie viele Quellen, Hinweis auf die Prüfsummen und bei Seiten aus dem Netz auf § 44b UrhG.
    pub lesehilfe: String,
    /// Eine Karte je Quelle, in der Reihenfolge des Projekts.
    pub karten: Vec<QuellenKarte>,
}

/// Eine Quelle, wie sie auf ihrer Karte steht.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuellenKarte {
    /// `Quelle::id`
    pub id: String,
    /// Nummer, unter der „Worum es geht“ auf die Quelle verweist; `None` bei einer einzigen.
    pub nummer: Option<usize>,
    /// Symbol der Art (`webseite`, `dokument`, `tabelle`, `bild`, `audio`, `video`, `text`);
    /// als SVG: [`crate::grafik::symbol`].
    pub symbol: Symbol,
    /// Art der Quelle: „Webseite“, „PDF“, „Excel-Tabelle“, „Eingefügter Text“ …
    pub art: String,
    /// Titel der Quelle.
    pub titel: String,
    /// Dateiname oder Adresse, wenn sie sich vom Titel unterscheidet.
    pub herkunft: Option<String>,
    /// Die Adresse als Verweis, wenn die Quelle aus dem Netz stammt.
    pub adresse: Option<String>,
    /// Aus welcher Zeit die Quelle stammt: „14. Mai 2026“, „1863“, bei Tabellen die Spanne
    /// ihrer Zeilen. `None` ohne Datum.
    pub datum: Option<String>,
    /// Woher das Datum kommt: „veröffentlicht“, „von Hand datiert“, „Datum der Zeilen“.
    pub datum_art: Option<String>,
    /// „abgerufen am 19.12.2026“, „40 Zeilen“ …
    pub angaben: Vec<String>,
    /// Textstellen dieser Quelle.
    pub textstellen: usize,
    /// „12 Textstellen · 6 Lob · 4 Kritik“
    pub zusammenfassung: String,
    /// Alle Klassen mit Anzahl (Reihenfolge wie im Balken).
    pub verteilung: Vec<Anzahl>,
    /// Hinweise vom Einlesen, etwa entfernter versteckter Text.
    pub hinweise: Vec<String>,
}

/// Name einer Klasse im vorderen Teil.
pub fn bezeichnung(k: Klasse) -> &'static str {
    match k {
        Klasse::Positiv => "Lob",
        Klasse::Neutral => "Neutral",
        Klasse::Negativ => "Kritik",
        Klasse::Gemischt => "Gemischt",
        Klasse::NichtBeurteilbar => "Nicht einordenbar",
    }
}

/// Ein Anteil in Zehnteln, gerundet.
fn zehntel(x: f64) -> i64 {
    (x * 10.0 + 1e-9).round() as i64
}

/// Natürliche Häufigkeit: „etwa 5 von 10“, an den Rändern „weniger als 1 von 10“ und „mehr
/// als 9 von 10“, „keine“ und „alle“ nur, wenn es genau so ist.
pub fn von_zehn(anzahl: usize, von: usize, anteil: f64) -> String {
    if anzahl == 0 {
        return "keine".into();
    }
    if anzahl == von {
        return "alle".into();
    }
    etwa_von_zehn(anteil)
}

/// Ein Anteil als „etwa 6 von 10“ (an den Rändern „weniger als 1“ und „mehr als 9 von 10“).
pub fn etwa_von_zehn(anteil: f64) -> String {
    match zehntel(anteil) {
        z if z <= 0 => "weniger als 1 von 10".into(),
        z if z >= 10 => "mehr als 9 von 10".into(),
        z => format!("etwa {z} von 10"),
    }
}

/// Ein 95-%-Intervall in Zehnteln, nach außen gerundet: „3 bis 7 von 10“; reicht es
/// bis 0 oder 10, „höchstens 4 von 10“ oder „mindestens 7 von 10“.
pub fn spanne_von_zehn(unten: f64, oben: f64) -> String {
    let u = (unten * 10.0 + 1e-9).floor().clamp(0.0, 10.0) as i64;
    let o = (oben * 10.0 - 1e-9).ceil().clamp(0.0, 10.0) as i64;
    match (u, o) {
        (0, 10) => "0 bis 10 von 10".into(),
        (0, o) => format!("höchstens {o} von 10"),
        (u, 10) => format!("mindestens {u} von 10"),
        (u, o) if u >= o => format!("etwa {u} von 10"),
        (u, o) => format!("{u} bis {o} von 10"),
    }
}

/// „1 Textstelle“, „3 Textstellen“
pub(crate) fn textstellen(n: usize) -> String {
    if n == 1 {
        "1 Textstelle".into()
    } else {
        format!("{n} Textstellen")
    }
}

fn gross(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|e| e.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// „einer Quelle“, „3 Quellen“ (nach „aus“ und „in“)
fn n_quellen(n: usize) -> String {
    if n == 1 {
        "einer Quelle".into()
    } else {
        format!("{n} Quellen")
    }
}

/// „einmal“, „dreimal“, „17-mal“: bis zwölf in Worten, wie man es schreibt.
fn mal(n: usize) -> String {
    const WORTE: [&str; 12] = ["ein", "zwei", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun", "zehn", "elf", "zwölf"];
    match n.checked_sub(1).and_then(|i| WORTE.get(i)) {
        Some(w) => format!("{w}mal"),
        None => format!("{n}-mal"),
    }
}

/// „a“, „a und b“, „a, b und c“
fn aufzaehlung(teile: &[String]) -> String {
    match teile {
        [] => String::new(),
        [a] => a.clone(),
        [anfang @ .., letztes] => format!("{} und {letztes}", anfang.join(", ")),
    }
}

/// „Lob in einer und Kritik in 3 von 12 Textstellen“ (nach „gibt es“)
fn bild(k: &Kennzahlen) -> String {
    if k.abschnitte == 1 {
        return match (anzahl(k, Klasse::Positiv), anzahl(k, Klasse::Negativ)) {
            (1, _) => "Lob in der einzigen Textstelle".into(),
            (_, 1) => "Kritik in der einzigen Textstelle".into(),
            _ => "weder Lob noch Kritik in der einzigen Textstelle".into(),
        };
    }
    let in_ = |n: usize| match n {
        0 => "in keiner".to_string(),
        1 => "in einer".into(),
        n => format!("in {n}"),
    };
    let von = format!("von {}", textstellen(k.abschnitte));
    match (anzahl(k, Klasse::Positiv), anzahl(k, Klasse::Negativ)) {
        (0, 0) => format!("weder Lob noch Kritik in den {}", textstellen(k.abschnitte)),
        (p, n) => format!("Lob {} und Kritik {} {von}", in_(p), in_(n)),
    }
}

/// Wie sich das zweite Bild vom ersten unterscheidet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unterschied {
    Freundlicher,
    Kritischer,
    Keiner,
}

/// Vergleicht zwei Salden streng: ein Unterschied nur, wenn sich die 95-%-Intervalle nicht
/// überschneiden. `None`, wenn eine Seite nichts Bewertbares hat.
fn unterschied(erstes: &Kennzahlen, zweites: &Kennzahlen) -> Option<Unterschied> {
    let (_, u1, o1) = crate::tacho::werte(erstes)?;
    let (_, u2, o2) = crate::tacho::werte(zweites)?;
    Some(if u2 > o1 {
        Unterschied::Freundlicher
    } else if o2 < u1 {
        Unterschied::Kritischer
    } else {
        Unterschied::Keiner
    })
}

/// Der Satz zum Vergleich zweier Zeiten; `wann` steht am Anfang („Später“, „Ab dem Stichtag“).
fn unterschied_satz(wann: &str, u: Option<Unterschied>) -> String {
    match u {
        Some(Unterschied::Freundlicher) => format!("{wann} fällt das Bild deutlich freundlicher aus: Die Spannen überschneiden sich nicht."),
        Some(Unterschied::Kritischer) => format!("{wann} fällt das Bild deutlich kritischer aus: Die Spannen überschneiden sich nicht."),
        Some(Unterschied::Keiner) => "Ein deutlicher Unterschied zeigt sich nicht: Die Spannen überschneiden sich, es kann Zufall sein.".into(),
        None => "Für einen Vergleich fehlen auf einer Seite Textstellen, die sich einordnen ließen.".into(),
    }
}

/// Anführungszeichen, die paarweise stehen: öffnend, schließend und was innerhalb eines Zitats
/// daraus wird (halbe Anführungszeichen).
const ZEICHENPAARE: [(char, char, char, char); 5] = [('„', '“', '‚', '‘'), ('»', '«', '›', '‹'), ('«', '»', '‹', '›'), ('“', '”', '‚', '‘'), ('"', '"', '‚', '‘')];

/// Welche Anführungszeichen eines Ausschnitts kein Gegenstück haben (`true`) und welches Zeichen
/// zu welchem gehört. Ein Satz aus einem längeren Zitat beginnt oft mit „ ohne Ende oder endet
/// mit “ ohne Anfang.
fn zeichen_paaren(z: &[char]) -> (Vec<bool>, Vec<Option<usize>>) {
    let mut lose = vec![false; z.len()];
    let mut partner = vec![None; z.len()];
    // Offene Zeichen: Lage und erwartetes schließendes Zeichen.
    let mut offen: Vec<(usize, char)> = Vec::new();
    for (i, c) in z.iter().enumerate() {
        if offen.last().is_some_and(|(_, zu)| zu == c) {
            let (auf, _) = offen.pop().unwrap_or((i, *c));
            partner[auf] = Some(i);
            partner[i] = Some(auf);
        } else if let Some(paar) = ZEICHENPAARE.iter().find(|p| p.0 == *c) {
            offen.push((i, paar.1));
        } else if ZEICHENPAARE.iter().any(|p| p.1 == *c) {
            lose[i] = true;
        }
    }
    for (i, _) in offen {
        lose[i] = true;
    }
    (lose, partner)
}

/// Ein Ausschnitt als Zitat zum Einfassen in „…“: ohne Anführungszeichen ohne Gegenstück, ohne
/// ein Paar, das den ganzen Ausschnitt einfasst, und mit inneren Paaren als halbe
/// Anführungszeichen (‚…‘).
pub fn zitat_text(s: &str) -> String {
    let z: Vec<char> = s.trim().chars().collect();
    let (lose, partner) = zeichen_paaren(&z);
    let ganz = !z.is_empty() && partner[0] == Some(z.len() - 1);
    let mut aus = String::with_capacity(s.len());
    for (i, c) in z.iter().enumerate() {
        if lose[i] || (ganz && (i == 0 || i == z.len() - 1)) {
            continue;
        }
        match partner[i] {
            Some(j) if j > i => aus.push(ZEICHENPAARE.iter().find(|p| p.0 == *c).map_or(*c, |p| p.2)),
            Some(j) => aus.push(ZEICHENPAARE.iter().find(|p| p.0 == z[j]).map_or(*c, |p| p.3)),
            None => aus.push(*c),
        }
    }
    aus.trim().to_string()
}

/// Eine Stimme ohne lose Anführungszeichen am Rand und ohne ein Paar, das sie ganz einfasst
/// (die Karte ist schon als Zitat gestaltet). Die Belege wandern mit (UTF-16-Lagen).
fn stimme_text(text: &str, belege: &[Beleg]) -> (String, Vec<Beleg>) {
    let z: Vec<char> = text.trim_end().chars().collect();
    if z.is_empty() {
        return (String::new(), Vec::new());
    }
    let (lose, partner) = zeichen_paaren(&z);
    let letzte = z.len() - 1;
    let ganz = partner[0] == Some(letzte);
    let vorn = lose[0] || ganz;
    let hinten = letzte > 0 && (lose[letzte] || ganz);
    let neu: String = z[usize::from(vorn)..z.len() - usize::from(hinten)].iter().collect();
    // Alle Anführungszeichen sind eine UTF-16-Einheit breit.
    let versatz = usize::from(vorn);
    let laenge = neu.encode_utf16().count();
    let belege = belege
        .iter()
        .filter(|b| b.von >= versatz && b.bis >= b.von && b.bis - versatz <= laenge)
        .map(|b| Beleg { von: b.von - versatz, bis: b.bis - versatz, ..b.clone() })
        .collect();
    (neu, belege)
}

/// Lage eines Zeichens nach UTF-16-Lage (wie die Belege sie zählen).
fn zeichen_lage(z: &[char], ziel: usize) -> usize {
    let mut pos = 0;
    for (i, c) in z.iter().enumerate() {
        if pos >= ziel {
            return i;
        }
        pos += c.len_utf16();
    }
    z.len()
}

/// Ein Fenster um einen kurzen Beleg in einer langen Textstelle: der Beleg mit so viel Text
/// davor und danach, dass höchstens [`BELEG_MAX`] Zeichen bleiben, an Wortgrenzen geschnitten
/// und mit „…“, wo etwas fehlt.
fn fenster(text: &str, von: usize, bis: usize) -> String {
    let z: Vec<char> = text.chars().collect();
    let a = zeichen_lage(&z, von);
    let b = zeichen_lage(&z, bis).max(a);
    let rand = BELEG_MAX.saturating_sub(b - a + 4) / 2;
    let mut anfang = a.saturating_sub(rand);
    let mut ende = (b + rand).min(z.len());
    while anfang > 0 && anfang < a && !z[anfang - 1].is_whitespace() {
        anfang += 1;
    }
    while ende < z.len() && ende > b && !z[ende].is_whitespace() {
        ende -= 1;
    }
    let mitte = z[anfang..ende].iter().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let mitte = if ende < z.len() { mitte.trim_end_matches([',', ';', ':', '-', '–']).to_string() } else { mitte };
    format!("{}{mitte}{}", if anfang > 0 { "… " } else { "" }, if ende < z.len() { " …" } else { "" })
}

/// Ein Anteil in ganzen Punkten von 100, nach außen gerundet (untere Grenzen nach unten).
fn punkte(x: f64, nach_unten: bool) -> i64 {
    if nach_unten {
        (x * 100.0 + 1e-9).floor() as i64
    } else {
        (x * 100.0 - 1e-9).ceil() as i64
    }
}

/// Der Saldo in Worten: „Auf 100 Textstellen kommen 14 mehr mit Lob als mit Kritik.“
fn saldo_satz(saldo: f64) -> String {
    match (saldo * 100.0).round() as i64 {
        0 => "Lob und Kritik kommen etwa gleich oft vor.".into(),
        p if p > 0 => format!("Auf 100 Textstellen kommen {p} mehr mit Lob als mit Kritik."),
        p => format!("Auf 100 Textstellen kommen {} mehr mit Kritik als mit Lob.", -p),
    }
}

/// Das 95-%-Intervall des Saldos in Worten, nach außen gerundet.
fn saldo_spanne_satz(unten: f64, oben: f64) -> String {
    let (u, o) = (punkte(unten, true), punkte(oben, false));
    if u < 0 && o > 0 {
        format!("Die Spanne reicht von {} mehr mit Kritik bis {o} mehr mit Lob (95 %).", -u)
    } else if u >= 0 {
        format!("Die Spanne reicht von {u} bis {o} mehr mit Lob (95 %).")
    } else {
        format!("Die Spanne reicht von {} bis {} mehr mit Kritik (95 %).", -o, -u)
    }
}

/// Das Gesamtbild, aus dem die Antwort und „Kurz gesagt“ folgen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesamtbild {
    /// Nichts ließ sich einordnen.
    Offen,
    Lob,
    Kritik,
    /// Kein klares Lob, keine klare Kritik, aber viele Textstellen mit beidem.
    Beides,
    /// Kein klares Lob, keine klare Kritik.
    Kaum,
    /// Zu wenige wertende Textstellen für eine Richtung: (mehr Lob?, die andere Seite fehlt ganz?).
    Wenig {
        lob: Option<bool>,
        nur: bool,
    },
    Waage,
    EtwasLob,
    EtwasKritik,
}

fn gesamtbild(k: &Kennzahlen) -> Gesamtbild {
    let (pos, neg) = (anzahl(k, Klasse::Positiv), anzahl(k, Klasse::Negativ));
    match k.tendenz {
        Tendenz::Offen => Gesamtbild::Offen,
        Tendenz::Positiv => Gesamtbild::Lob,
        Tendenz::Negativ => Gesamtbild::Kritik,
        Tendenz::Ausgeglichen if pos + neg == 0 => {
            if anzahl(k, Klasse::Gemischt) > 0 && anzahl(k, Klasse::Gemischt) >= anzahl(k, Klasse::Neutral) {
                Gesamtbild::Beides
            } else {
                Gesamtbild::Kaum
            }
        }
        Tendenz::Ausgeglichen if pos + neg < WERTEND_MIN => Gesamtbild::Wenig { lob: (pos != neg).then_some(pos > neg), nur: pos == 0 || neg == 0 },
        Tendenz::Ausgeglichen if k.saldo.is_some_and(|s| s.abs() < WAAGE) => Gesamtbild::Waage,
        Tendenz::Ausgeglichen if pos > neg => Gesamtbild::EtwasLob,
        Tendenz::Ausgeglichen => Gesamtbild::EtwasKritik,
    }
}

/// Die Antwort in einem Satz und ihre Einordnung, nie stärker als die [`Tendenz`]. Die Antwort
/// spricht von „den Texten“: Sie gilt für die ausgewerteten Quellen, nicht darüber hinaus.
pub fn antwort(k: &Kennzahlen) -> (String, String) {
    let wertend = anzahl(k, Klasse::Positiv) + anzahl(k, Klasse::Negativ);
    let zu_wenige = || {
        format!(
            "Nur {} {} oder {}. Ab {WERTEND_MIN} sagt der Bericht, ob eine Seite überwiegt.",
            textstellen(wertend),
            if wertend == 1 { "lobt" } else { "loben" },
            if wertend == 1 { "kritisiert" } else { "kritisieren" }
        )
    };
    let (a, mut e): (&str, String) = match gesamtbild(k) {
        Gesamtbild::Offen => {
            return (
                "Keine Antwort möglich: Keine Textstelle ließ sich einordnen.".into(),
                "Die Texte enthalten nichts, was sich als Lob, Kritik oder neutral einordnen ließ.".into(),
            )
        }
        Gesamtbild::Lob => {
            ("In den Texten überwiegt das Lob.", "Der Vorsprung ist größer als die Unsicherheit der Zahlen: Die Spanne am Tacho liegt ganz auf der Seite des Lobs.".into())
        }
        Gesamtbild::Kritik => {
            ("In den Texten überwiegt die Kritik.", "Der Vorsprung ist größer als die Unsicherheit der Zahlen: Die Spanne am Tacho liegt ganz auf der Seite der Kritik.".into())
        }
        Gesamtbild::Beides => ("Lob und Kritik stehen meist in derselben Textstelle.", "Klares Lob oder klare Kritik allein kommt in den Texten nicht vor.".into()),
        Gesamtbild::Kaum => ("Die Texte werten kaum: Klares Lob und klare Kritik fehlen.", "Die Textstellen sind neutral oder enthalten Lob und Kritik zugleich.".into()),
        Gesamtbild::Wenig { lob: Some(true), nur: true } => ("Bisher nur Lob, aber zu wenige Textstellen für eine sichere Aussage.", zu_wenige()),
        Gesamtbild::Wenig { lob: Some(true), nur: false } => ("Bisher mehr Lob als Kritik, aber zu wenige Textstellen für eine sichere Aussage.", zu_wenige()),
        Gesamtbild::Wenig { lob: Some(false), nur: true } => ("Bisher nur Kritik, aber zu wenige Textstellen für eine sichere Aussage.", zu_wenige()),
        Gesamtbild::Wenig { lob: Some(false), nur: false } => ("Bisher mehr Kritik als Lob, aber zu wenige Textstellen für eine sichere Aussage.", zu_wenige()),
        Gesamtbild::Wenig { lob: None, .. } => ("Lob und Kritik halten sich bisher die Waage.", zu_wenige()),
        Gesamtbild::Waage => ("Lob und Kritik halten sich ungefähr die Waage.", "Keine Seite überwiegt deutlich.".into()),
        Gesamtbild::EtwasLob => (
            "Etwas mehr Lob als Kritik, aber kein deutlicher Unterschied.",
            "Der Unterschied ist kleiner als die Unsicherheit der Zahlen: Die Spanne am Tacho reicht über die Mitte. Das kann Zufall sein.".into(),
        ),
        Gesamtbild::EtwasKritik => (
            "Etwas mehr Kritik als Lob, aber kein deutlicher Unterschied.",
            "Der Unterschied ist kleiner als die Unsicherheit der Zahlen: Die Spanne am Tacho reicht über die Mitte. Das kann Zufall sein.".into(),
        ),
    };
    if anteil_von(k, Klasse::Neutral).unten > 0.5 {
        e.push_str(" Die meisten Textstellen sind neutral.");
    }
    (a.into(), e)
}

/// Was in „Kurz gesagt“ nach „… scheint es so zu sein, dass“ steht; `None`, wenn nichts
/// bewertbar ist.
fn lesart(k: &Kennzahlen) -> Option<&'static str> {
    Some(match gesamtbild(k) {
        Gesamtbild::Offen => return None,
        Gesamtbild::Lob => "das Lob überwiegt",
        Gesamtbild::Kritik => "die Kritik überwiegt",
        Gesamtbild::Beides => "Lob und Kritik meist in derselben Textstelle stehen",
        Gesamtbild::Kaum => "die Texte kaum werten",
        Gesamtbild::Wenig { lob: Some(true), nur: true } => "es bisher nur Lob gibt, für eine sichere Aussage aber zu wenige Textstellen werten",
        Gesamtbild::Wenig { lob: Some(true), nur: false } => "es bisher mehr Lob als Kritik gibt, für eine sichere Aussage aber zu wenige Textstellen werten",
        Gesamtbild::Wenig { lob: Some(false), nur: true } => "es bisher nur Kritik gibt, für eine sichere Aussage aber zu wenige Textstellen werten",
        Gesamtbild::Wenig { lob: Some(false), nur: false } => "es bisher mehr Kritik als Lob gibt, für eine sichere Aussage aber zu wenige Textstellen werten",
        Gesamtbild::Wenig { lob: None, .. } => "sich Lob und Kritik bisher die Waage halten",
        Gesamtbild::Waage => "sich Lob und Kritik ungefähr die Waage halten",
        Gesamtbild::EtwasLob => "es etwas mehr Lob als Kritik gibt, ohne dass der Unterschied deutlich wäre",
        Gesamtbild::EtwasKritik => "es etwas mehr Kritik als Lob gibt, ohne dass der Unterschied deutlich wäre",
    })
}

fn kachel(k: &Kennzahlen, klasse: Klasse) -> Kachel {
    let a: Anteil = anteil_von(k, klasse);
    let haeufigkeit = von_zehn(a.anzahl, k.bewertbar, a.anteil);
    // „Etwa 1 von 10 Textstellen lobt“, „Keine Textstelle lobt“, sonst Mehrzahl.
    let einzahl = haeufigkeit == "keine" || haeufigkeit.ends_with(" 1 von 10");
    let nomen = if haeufigkeit == "keine" { "Textstelle" } else { "Textstellen" };
    let verb = match (klasse, einzahl) {
        (Klasse::Positiv, false) => "loben",
        (Klasse::Positiv, true) => "lobt",
        (Klasse::Neutral, false) => "sind neutral",
        (Klasse::Neutral, true) => "ist neutral",
        (_, false) => "kritisieren",
        (_, true) => "kritisiert",
    };
    Kachel {
        klasse,
        bezeichnung: bezeichnung(klasse).into(),
        satz: format!("{} {nomen} {verb}.", gross(&haeufigkeit)),
        haeufigkeit,
        verb: format!("{nomen} {verb}"),
        spanne: spanne_von_zehn(a.unten, a.oben),
        gezaehlt: format!("{} von {} gezählt", a.anzahl, k.bewertbar),
        anzahl: a.anzahl,
        von: k.bewertbar,
        anteil: a.anteil,
        unten: a.unten,
        oben: a.oben,
    }
}

fn verteilung(k: &Kennzahlen) -> Vec<Anzahl> {
    crate::bericht::STAPEL
        .iter()
        .map(|&kl| Anzahl { klasse: kl, bezeichnung: bezeichnung(kl).into(), anzahl: if kl == Klasse::NichtBeurteilbar { k.nicht_beurteilbar } else { anzahl(k, kl) } })
        .collect()
}

/// Was „Auf einen Blick“ neben den Kennzahlen braucht: wie die Analyse zu ihren Zahlen kam.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Nebenlage {
    /// Textstellen, die nicht mitzählen, weil sich die beiden Modelle nicht einig waren.
    pub uneinig: usize,
    /// Strittige Textstellen, die von Hand entschieden sind und mitzählen.
    pub von_hand: usize,
    /// Strittige Textstellen, die mit Beispielen aus dem Training entschieden sind und mitzählen.
    pub mit_beispielen: usize,
}

impl Nebenlage {
    pub fn aus(a: &Analyse) -> Self {
        let z = crate::entscheidung::zaehlen(a);
        Nebenlage { uneinig: crate::sorgfalt::uneinige(a), von_hand: z.du, mit_beispielen: z.beispiele }
    }
}

fn blick(k: &Kennzahlen, lage: Nebenlage) -> Blick {
    let tacho = crate::tacho::werte(k).zip(crate::tacho::texte(k)).map(|((saldo, unten, oben), (wert, spanne))| Zeiger {
        saldo,
        unten,
        oben,
        wert,
        spanne,
        satz: saldo_satz(saldo),
        spanne_satz: saldo_spanne_satz(unten, oben),
        lesehilfe: "Der Zeiger im Tacho steht rechts, wenn Lob überwiegt, links, wenn Kritik überwiegt, und in der Mitte, wenn beides gleich oft vorkommt. Der Bogen außen zeigt die Spanne: Reicht er über die Mitte, ist offen, welche Seite überwiegt.".into(),
    });
    let kacheln = if k.bewertbar == 0 { Vec::new() } else { vec![kachel(k, Klasse::Positiv), kachel(k, Klasse::Neutral), kachel(k, Klasse::Negativ)] };
    let gemischt = anzahl(k, Klasse::Gemischt);
    let erzaehlt = if k.bewertbar == 0 {
        "Keine Textstelle ließ sich als Lob, Kritik oder neutral einordnen. Deshalb gibt es hier keine Zahlen.".to_string()
    } else {
        let mut teile =
            vec![format!("{} mit Lob", anzahl(k, Klasse::Positiv)), format!("{} mit Kritik", anzahl(k, Klasse::Negativ)), format!("{} neutral", anzahl(k, Klasse::Neutral))];
        if gemischt > 0 {
            teile.push(format!("{gemischt} mit beidem"));
        }
        let teile: Vec<String> = teile.into_iter().filter(|t| !t.starts_with("0 ")).collect();
        format!(
            "{} {} sich einordnen: {}. Die Kacheln rechnen das auf 10 Textstellen um, damit sich die Zahlen leicht vergleichen lassen; die Spanne darunter zeigt, wie stark jede Zahl schwanken kann.",
            textstellen(k.bewertbar),
            if k.bewertbar == 1 { "ließ" } else { "ließen" },
            aufzaehlung(&teile)
        )
    };
    let mut nebenbei = Vec::new();
    if gemischt > 0 {
        nebenbei.push(format!("{} {} Lob und Kritik zugleich (gemischt).", textstellen(gemischt), if gemischt == 1 { "enthält" } else { "enthalten" }));
    }
    let uneinig = lage.uneinig.min(k.nicht_beurteilbar);
    let sonst = k.nicht_beurteilbar - uneinig;
    let liess = |n: usize| if n == 1 { "ließ" } else { "ließen" };
    match (uneinig, sonst) {
        (0, 0) => {}
        (0, n) => nebenbei.push(format!(
            "{} {} sich nicht einordnen, etwa {}; {} nicht mit.",
            textstellen(n),
            liess(n),
            if n == 1 { "weil sie eine Frage ist" } else { "weil es Fragen sind" },
            if n == 1 { "sie zählt" } else { "sie zählen" }
        )),
        (u, 0) => nebenbei.push(format!("{} {} nicht mit, weil sich die beiden Modelle nicht einig waren (strittig).", textstellen(u), if u == 1 { "zählt" } else { "zählen" })),
        (u, n) => nebenbei.push(format!(
            "{} {} nicht mit: Bei {u} waren sich die beiden Modelle nicht einig (strittig), {n} {} sich nicht einordnen, etwa weil es Fragen sind.",
            textstellen(u + n),
            if u + n == 1 { "zählt" } else { "zählen" },
            liess(n)
        )),
    }
    let entschieden = lage.von_hand + lage.mit_beispielen;
    if entschieden > 0 {
        let wie: Vec<String> =
            [(lage.von_hand, "von Hand"), (lage.mit_beispielen, "mit Beispielen aus dem Training")].iter().filter(|x| x.0 > 0).map(|(n, wie)| format!("{n} {wie}")).collect();
        nebenbei.push(format!(
            "{} strittige {} nachträglich entschieden ({}) und {} mit.",
            entschieden,
            if entschieden == 1 { "Textstelle ist" } else { "Textstellen sind" },
            wie.join(", "),
            if entschieden == 1 { "zählt" } else { "zählen" }
        ));
    }
    if k.kleine_stichprobe && k.bewertbar > 0 {
        nebenbei
            .push(format!("Weniger als {} eingeordnete Textstellen: Die Zahlen können noch stark schwanken, die Spannen zeigen, wie stark.", crate::statistik::KLEINE_STICHPROBE));
    }
    Blick { ueberschrift: "Auf einen Blick".into(), erzaehlt, tacho, kacheln, verteilung: verteilung(k), nebenbei }
}

fn ausschnitt(text: &str, von: usize, bis: usize) -> String {
    let mut pos = 0usize;
    let mut aus = String::new();
    for c in text.chars() {
        if pos >= von && pos < bis {
            aus.push(c);
        }
        pos += c.len_utf16();
    }
    aus
}

/// Kürzt einen Beleg auf höchstens [`BELEG_MAX`] Zeichen an einer Wortgrenze.
fn kuerzen(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= BELEG_MAX {
        return s;
    }
    let mut aus: String = s.chars().take(BELEG_MAX - 2).collect();
    if let Some(i) = aus.rfind(' ') {
        aus.truncate(i);
    }
    aus.trim_end_matches([',', ';', ':', '-', '–']).to_string() + " …"
}

/// Kommt `wort` in `text` als ganzes Wort vor (ohne Groß- und Kleinschreibung)?
fn enthaelt_wort(text: &str, wort: &str) -> bool {
    let w = wort.to_lowercase();
    text.split(|c: char| !(c.is_alphanumeric() || c == '-')).any(|t| t.to_lowercase() == w)
}

/// Ein wörtlicher Beleg für einen Gegenstand in einer Richtung und die Textstelle dazu. Schon
/// für einen anderen Gegenstand `benutzt`e Textstellen kommen nur zum Zug, wenn es keine andere
/// gibt. Der Beleg hat keine Anführungszeichen am Rand ([`zitat_text`]).
fn beleg_fuer<'a>(a: &'a Analyse, g: &crate::modell::Gegenstand, richtung: Klasse, benutzt: &mut Vec<&'a Abschnitt>) -> Option<(String, &'a Abschnitt)> {
    // Gleicher Wortlaut zählt als dieselbe Textstelle (in Umfragen kehren Antworten wieder).
    let neu = |x: &Abschnitt, benutzt: &[&Abschnitt]| !benutzt.iter().any(|b| b.text.trim() == x.text.trim());
    let gewaehlt = if a.verfahren.gegenstaende_genannt {
        let kandidaten: Vec<(String, &Beleg, &Abschnitt)> = a
            .abschnitte
            .iter()
            .flat_map(|x| x.belege.iter().map(move |b| (b, x)))
            .filter(|(b, _)| b.richtung == richtung && b.gegenstand.as_deref().is_some_and(|n| heisst(g, n)))
            .map(|(b, x)| (ausschnitt(&x.text, b.von, b.bis).trim().to_string(), b, x))
            .filter(|(t, _, _)| !t.is_empty())
            .collect();
        // Lieber ein Beleg mit etwas Zusammenhang als ein einzelnes Wort, aber nicht zu lang, und
        // lieber eine Textstelle, die noch nicht als Beispiel dient.
        let knapp = |t: &str| !t.contains(char::is_whitespace) || t.chars().count() < 12;
        let passt = |t: &str| !knapp(t) && t.chars().count() <= BELEG_MAX;
        let wahl = kandidaten
            .iter()
            .position(|(t, _, x)| passt(t) && neu(x, benutzt))
            .or_else(|| kandidaten.iter().position(|(_, _, x)| neu(x, benutzt)))
            .or_else(|| kandidaten.iter().position(|(t, _, _)| passt(t)))
            .unwrap_or(0);
        kandidaten.into_iter().nth(wahl).map(|(t, b, x)| {
            // Ein einzelnes Wort („lobten“) sagt allein wenig: dann die ganze Textstelle, wenn sie
            // kurz ist, sonst ein Fenster um das Wort.
            let ganz = x.text.trim();
            if !knapp(&t) {
                (kuerzen(&t), x)
            } else if ganz.chars().count() <= BELEG_MAX {
                (ganz.to_string(), x)
            } else {
                (fenster(&x.text, b.von, b.bis), x)
            }
        })
    } else {
        let mut passende = a.abschnitte.iter().filter(|x| x.klasse == richtung && kommt_vor(&x.text, g));
        let erste = passende.clone().next();
        passende.find(|x| neu(x, benutzt)).or(erste).map(|x| (kuerzen(x.text.trim()), x))
    };
    if let Some((_, x)) = &gewaehlt {
        benutzt.push(x);
    }
    gewaehlt.map(|(t, x)| (zitat_text(&t), x))
}

/// „Am häufigsten gelobt wird „Lesesaal“ (dreimal). Es folgen „Personal“ (zweimal) und …“
fn themen_satz(liste: &[Thema], verb: &str) -> String {
    let Some(erstes) = liste.first() else {
        return format!("Kein Thema wird in den Texten ausdrücklich {verb}.");
    };
    let name = |t: &Thema| format!("„{}“", t.name);
    let vorn: Vec<&Thema> = liste.iter().take_while(|t| t.anzahl == erstes.anzahl).collect();
    // Gleich oft genannte teilen sich die Klammer: „B“ und „C“ (je zweimal).
    let mut rest: Vec<String> = Vec::new();
    for gruppe in liste[vorn.len()..].chunk_by(|x, y| x.anzahl == y.anzahl) {
        let namen: Vec<String> = gruppe.iter().map(name).collect();
        rest.push(format!("{} ({}{})", aufzaehlung(&namen), if gruppe.len() > 1 { "je " } else { "" }, mal(gruppe[0].anzahl)));
    }
    let folgen = liste.len() - vorn.len();
    let mut s = if erstes.anzahl == 1 {
        // Je eine Textstelle: „am häufigsten“ sagte zu viel.
        let namen = aufzaehlung(&vorn.iter().map(|t| name(t)).collect::<Vec<_>>());
        if vorn.len() == 1 {
            format!("{} wird {namen} (einmal).", gross(verb))
        } else {
            format!("{} werden {namen} (je einmal).", gross(verb))
        }
    } else if vorn.len() == 1 {
        format!("Am häufigsten {verb} wird {} ({}).", name(erstes), mal(erstes.anzahl))
    } else {
        format!("Am häufigsten {verb} werden {} (je {}).", aufzaehlung(&vorn.iter().map(|t| name(t)).collect::<Vec<_>>()), mal(erstes.anzahl))
    };
    if !rest.is_empty() {
        let _ = write!(s, " Es {} {}.", if folgen == 1 { "folgt" } else { "folgen" }, rest.join(", dann "));
    }
    s
}

/// Nennt `name` diesen Gegenstand, auch in einer anderen Wortform?
fn heisst(g: &crate::modell::Gegenstand, name: &str) -> bool {
    let klein = name.to_lowercase();
    std::iter::once(&g.name).chain(&g.formen).any(|f| f.to_lowercase() == klein)
}

/// Steht der Gegenstand als ganzes Wort im Text, auch in einer anderen Wortform?
fn kommt_vor(text: &str, g: &crate::modell::Gegenstand) -> bool {
    std::iter::once(&g.name).chain(&g.formen).any(|f| enthaelt_wort(text, f))
}

/// Lage der Textstellen, in denen ein Gegenstand gelobt (oder kritisiert) wird.
fn stellen_mit(a: &Analyse, gegenstand: &crate::modell::Gegenstand, richtung: Klasse) -> Vec<usize> {
    let passt = |x: &Abschnitt| {
        if a.verfahren.gegenstaende_genannt {
            x.belege.iter().any(|b| b.richtung == richtung && b.gegenstand.as_deref().is_some_and(|n| heisst(gegenstand, n)))
        } else {
            x.klasse == richtung && kommt_vor(&x.text, gegenstand)
        }
    };
    a.abschnitte.iter().enumerate().filter(|(_, x)| passt(x)).map(|(i, _)| i).collect()
}

fn themen(p: &Projekt, a: &Analyse, klasse: Klasse) -> Themen {
    let werte = |g: &crate::modell::Gegenstand| if klasse == Klasse::Positiv { (g.positiv, g.negativ) } else { (g.negativ, g.positiv) };
    let wert = |g: &crate::modell::Gegenstand| werte(g).0;
    let mut kandidaten: Vec<&crate::modell::Gegenstand> = a.gegenstaende.iter().filter(|g| wert(g) > 0).collect();
    // Bei gleicher Zahl zuerst, was seltener das Gegenteil bekommt: Es sagt mehr über die Richtung.
    kandidaten.sort_by(|x, y| {
        let gegen = |g| werte(g).1;
        wert(y).cmp(&wert(x)).then(gegen(x).cmp(&gegen(y))).then(y.nennungen.cmp(&x.nennungen)).then_with(|| x.name.to_lowercase().cmp(&y.name.to_lowercase()))
    });
    // Ein Thema, das nur in den Textstellen eines schon genannten vorkommt, bringt nichts Neues
    // („Elfmeter“ in „Der Schiedsrichter lag beim Elfmeter falsch.“).
    let mut liste: Vec<&crate::modell::Gegenstand> = Vec::new();
    let mut gezeigt: Vec<Vec<usize>> = Vec::new();
    for g in kandidaten {
        let stellen = stellen_mit(a, g, klasse);
        if !stellen.is_empty() && gezeigt.iter().any(|s| stellen.iter().all(|i| s.contains(i))) {
            continue;
        }
        gezeigt.push(stellen);
        liste.push(g);
        if liste.len() == THEMEN_MAX {
            break;
        }
    }
    let verb = if klasse == Klasse::Positiv { "gelobt" } else { "kritisiert" };
    let mut benutzt = Vec::new();
    let liste: Vec<Thema> = liste
        .into_iter()
        .map(|g| {
            let n = wert(g);
            let beleg = beleg_fuer(a, g, klasse, &mut benutzt);
            Thema {
                name: g.name.clone(),
                anzahl: n,
                anzahl_text: format!("{} {verb}", mal(n)),
                fundstelle: beleg.as_ref().and_then(|(_, x)| fundstelle(p, x)),
                beleg: beleg.map(|(t, _)| t),
            }
        })
        .collect();
    let mut lesehilfe = "Die Zahl sagt, in wie vielen Textstellen; darunter steht ein Beispiel im Wortlaut.".to_string();
    if !a.verfahren.gegenstaende_genannt {
        lesehilfe.push_str(" Themen sind hier angenähert: großgeschriebene Wörter, meist Nomen.");
    }
    Themen { ueberschrift: if klasse == Klasse::Positiv { "Was gut ankommt" } else { "Was kritisiert wird" }.into(), erzaehlt: themen_satz(&liste, verb), lesehilfe, klasse, liste }
}

/// Ist ein Thema umstritten? Beide Seiten kommen vor, die kleinere macht mindestens ein Drittel
/// aus, und es gibt mindestens drei wertende Textstellen.
fn umstritten(lob: usize, kritik: usize) -> bool {
    let (klein, gesamt) = (lob.min(kritik), lob + kritik);
    klein * 3 >= gesamt && gesamt >= 3
}

/// Themen, die Lob und Kritik zugleich bekommen: die mit dem meisten Widerspruch zuerst.
fn uneins(p: &Projekt, a: &Analyse) -> Option<Uneins> {
    let mut liste: Vec<&crate::modell::Gegenstand> = a.gegenstaende.iter().filter(|g| umstritten(g.positiv, g.negativ)).collect();
    if liste.is_empty() {
        return None;
    }
    liste.sort_by(|x, y| {
        y.positiv
            .min(y.negativ)
            .cmp(&x.positiv.min(x.negativ))
            .then((y.positiv + y.negativ).cmp(&(x.positiv + x.negativ)))
            .then_with(|| x.name.to_lowercase().cmp(&y.name.to_lowercase()))
    });
    liste.truncate(UNEINS_MAX);
    let mut benutzt = Vec::new();
    let liste: Vec<Streitpunkt> = liste
        .into_iter()
        .map(|g| {
            let mut zitat = |richtung| beleg_fuer(a, g, richtung, &mut benutzt).map(|(text, x)| Zitat { text, fundstelle: fundstelle(p, x) });
            Streitpunkt {
                name: g.name.clone(),
                lob: g.positiv,
                kritik: g.negativ,
                anzahl_text: format!("{} gelobt, {} kritisiert", mal(g.positiv), mal(g.negativ)),
                beleg_lob: zitat(Klasse::Positiv),
                beleg_kritik: zitat(Klasse::Negativ),
            }
        })
        .collect();
    let namen: Vec<String> = liste.iter().map(|s| format!("„{}“", s.name)).collect();
    let erzaehlt = match liste.as_slice() {
        [einer] => format!("Bei {} sind sich die Texte nicht einig: {}.", namen[0], einer.anzahl_text),
        _ => format!("Bei {} sind sich die Texte nicht einig: Diese Themen werden gelobt und auch kritisiert.", aufzaehlung(&namen)),
    };
    Some(Uneins { ueberschrift: "Wo die Texte uneins sind".into(), erzaehlt, lesehilfe: "Je Thema ein Beispiel für Lob und eines für Kritik, im Wortlaut.".into(), liste })
}

fn stimmen_waehlen(p: &Projekt, a: &Analyse) -> Stimmen {
    let pos = stimmen(a, Klasse::Positiv, STIMMEN_JE_RICHTUNG);
    let neg = stimmen(a, Klasse::Negativ, STIMMEN_JE_RICHTUNG);
    let mut liste = Vec::new();
    for i in 0..STIMMEN_JE_RICHTUNG {
        for x in [pos.get(i), neg.get(i)].into_iter().flatten() {
            let (text, belege) = stimme_text(&x.text, &x.belege);
            liste.push(Stimme { klasse: x.klasse, bezeichnung: bezeichnung(x.klasse).into(), text, belege, fundstelle: fundstelle(p, x) });
        }
    }
    Stimmen { ueberschrift: "Stimmen aus den Texten".into(), lesehilfe: "Wörtlich zitiert. Markiert ist, worauf die Einordnung beruht: grün Lob, rot Kritik.".into(), liste }
}

/// „12 Textstellen · 6 Lob · 4 Kritik“
fn zusammenfassung(k: &Kennzahlen) -> String {
    format!("{} · {} Lob · {} Kritik", textstellen(k.abschnitte), anzahl(k, Klasse::Positiv), anzahl(k, Klasse::Negativ))
}

/// „in einer“, „in 3“ (Quellen)
fn in_quellen(n: usize) -> String {
    if n == 1 {
        "in einer".into()
    } else {
        format!("in {n}")
    }
}

/// Wie sich die Quellen unterscheiden, in Worten; `None` bei weniger als zwei Quellen mit
/// eingeordneten Textstellen.
fn quellenvergleich(a: &Analyse) -> Option<String> {
    let alle: Vec<&crate::modell::QuellenKennzahlen> = a.je_quelle.iter().filter(|q| q.kennzahlen.bewertbar > 0).collect();
    if alle.len() < 2 {
        return None;
    }
    let n = alle.len();
    let richtung = |k: &Kennzahlen| (anzahl(k, Klasse::Positiv), anzahl(k, Klasse::Negativ));
    let lob = alle.iter().filter(|q| matches!(richtung(&q.kennzahlen), (p, n) if p > n)).count();
    let kritik = alle.iter().filter(|q| matches!(richtung(&q.kennzahlen), (p, n) if n > p)).count();
    let keins = alle.iter().filter(|q| richtung(&q.kennzahlen) == (0, 0)).count();
    let gleich = n - lob - kritik - keins;
    let teile: Vec<(usize, &str)> = [(lob, "mehr Lob als Kritik"), (kritik, "mehr Kritik als Lob"), (gleich, "gleich viel Lob und Kritik"), (keins, "weder Lob noch Kritik")]
        .into_iter()
        .filter(|t| t.0 > 0)
        .collect();
    let mut s = match teile.as_slice() {
        [(_, was)] if n == 2 => format!("In beiden Quellen gibt es {was}."),
        [(_, was)] => format!("In allen {n} Quellen gibt es {was}."),
        [(m, was), rest @ ..] => {
            let mut t = format!("{} von {n} Quellen gibt es {was}", gross(&in_quellen(*m)));
            for (i, (m, was)) in rest.iter().enumerate() {
                let _ = write!(t, "{} {} {was}", if i + 1 == rest.len() && rest.len() > 1 { " und" } else { "," }, in_quellen(*m));
            }
            t + "."
        }
        [] => String::new(),
    };
    // Die beiden Enden nach dem Saldo; sehr kurze Quellen nur, wenn es keine anderen gibt.
    let mut nach_saldo: Vec<&&crate::modell::QuellenKennzahlen> = alle.iter().filter(|q| q.kennzahlen.bewertbar >= QUELLE_MIN).collect();
    let ausgelassen = nach_saldo.len() >= 2 && nach_saldo.len() < n;
    if nach_saldo.len() < 2 {
        nach_saldo = alle.iter().collect();
    }
    nach_saldo.sort_by(|x, y| y.kennzahlen.saldo.partial_cmp(&x.kennzahlen.saldo).unwrap_or(std::cmp::Ordering::Equal));
    if let (Some(oben), Some(unten)) = (nach_saldo.first(), nach_saldo.last()) {
        if oben.kennzahlen.saldo != unten.kennzahlen.saldo {
            // „Freundlich“ und „kritisch“ nur, wo Lob oder Kritik wirklich überwiegt.
            let freundlich = if oben.kennzahlen.saldo > Some(0.0) { "freundlichsten" } else { "mildesten" };
            let kritisch = if unten.kennzahlen.saldo < Some(0.0) { "kritischsten" } else { "zurückhaltendsten" };
            let _ = write!(s, " Am {freundlich} fällt „{}“ aus ({}), am {kritisch} „{}“ ({}).", oben.titel, bild(&oben.kennzahlen), unten.titel, bild(&unten.kennzahlen));
            if ausgelassen {
                let _ = write!(s, " Quellen mit weniger als {QUELLE_MIN} eingeordneten Textstellen bleiben bei diesem Vergleich außen vor.");
            }
            s.push_str(match unterschied(&unten.kennzahlen, &oben.kennzahlen) {
                Some(Unterschied::Freundlicher) => " Der Unterschied zwischen beiden ist deutlich: Ihre Spannen überschneiden sich nicht.",
                _ => " Deutlich ist der Unterschied nicht: Die Spannen überschneiden sich, er kann Zufall sein.",
            });
            if n >= VIELE_QUELLEN {
                let _ = write!(s, " Bei {n} Quellen liegen die beiden Enden schon durch Zufall weiter auseinander als bei zweien.");
            }
        }
    }
    let gesamt: usize = a.je_quelle.iter().map(|q| q.kennzahlen.abschnitte).sum();
    if let Some(q) = a.je_quelle.iter().find(|q| q.kennzahlen.abschnitte * 2 > gesamt) {
        let _ = write!(s, " „{}“ liefert mehr als die Hälfte aller Textstellen und prägt das Gesamtbild entsprechend stark.", q.titel);
    }
    Some(s)
}

fn entwicklung(a: &Analyse) -> Entwicklung {
    let je = nach_quelle(a);
    let eine = a.je_quelle.len() == 1;
    // Eine einzelne Tabelle ist kein Text mit Anfang und Ende, sondern eine Folge von Zeilen.
    let tabelle = eine && !a.abschnitte.is_empty() && a.abschnitte.iter().all(|x| x.zeile.is_some());
    let mut lesehilfe = String::from(if tabelle {
        "Der Streifen ist die Tabelle von der ersten Zeile (links) bis zur letzten (rechts). Jedes Feld ist eine Textstelle: grün Lob, rot Kritik, grau neutral, violett gemischt."
    } else if eine {
        "Der Streifen ist die Quelle von ihrem Anfang (links) bis zum Ende (rechts). Jedes Feld ist eine Textstelle: grün Lob, rot Kritik, grau neutral, violett gemischt."
    } else {
        "Jeder Streifen ist eine Quelle von ihrem Anfang (links) bis zum Ende (rechts). Jedes Feld ist eine Textstelle: grün Lob, rot Kritik, grau neutral, violett gemischt."
    });
    if a.kennzahlen.nicht_beurteilbar > 0 {
        lesehilfe.push_str(" Hellgrau: nicht einordenbar.");
    }
    if je.values().any(|t| t.len() > VERLAUF_FELDER) {
        let _ = write!(lesehilfe, " Bei mehr als {VERLAUF_FELDER} Textstellen fasst ein Feld mehrere aufeinanderfolgende zusammen und zeigt ihre Anteile übereinander.");
    }
    let quellen = a.je_quelle.iter().map(|q| Verlaufszeile { quelle_id: q.quelle_id.clone(), titel: q.titel.clone(), zusammenfassung: zusammenfassung(&q.kennzahlen) }).collect();
    let gruppen = a.gruppen.as_ref().map(|g| Teil {
        ueberschrift: gruppen_titel(g),
        lesehilfe: format!("Jede Zeile ist eine Gruppe, der Balken zeigt ihre Mischung aus Lob, Neutralem, Gemischtem und Kritik, die Zahl die Beiträge. Unterschiede sind nur deutlich, wo sich die Spannen nicht überschneiden (Tabelle bei den genauen Zahlen). Blass: weniger als {WENIG} eingeordnete Textstellen."),
    });
    Entwicklung {
        ueberschrift: if tabelle {
            "Von der ersten bis zur letzten Zeile"
        } else if eine {
            "Vom Anfang bis zum Ende des Textes"
        } else {
            "Quelle für Quelle"
        }
        .into(),
        erzaehlt: quellenvergleich(a),
        lesehilfe,
        quellen,
        gruppen,
    }
}

fn vergleichszeile(name: String, k: &Kennzahlen) -> Vergleichszeile {
    Vergleichszeile { name, zusammenfassung: zusammenfassung(k), verteilung: verteilung(k), blass: k.bewertbar < WENIG }
}

/// Aus welcher Zeit jede Quelle stammt: die Daten ihrer Textstellen als Spanne.
fn spannen_je_quelle(a: &Analyse) -> HashMap<&str, Spanne> {
    let mut je: HashMap<&str, Vec<Datum>> = HashMap::new();
    for x in &a.abschnitte {
        if let Some(d) = x.datum.as_deref().and_then(Datum::aus_iso) {
            je.entry(x.quelle_id.as_str()).or_default().push(d);
        }
    }
    je.into_iter().filter_map(|(id, daten)| Some((id, Spanne::aus(daten)?))).collect()
}

/// Eine Spanne ausgeschrieben: „14. Mai 2026“, „1863“, „3.–20. Mai 2026“.
fn spanne_lang(s: &Spanne) -> String {
    if s.ein_zeitpunkt() {
        s.von.lang()
    } else {
        s.kurz()
    }
}

fn zeitteil(p: &Projekt, a: &Analyse) -> Option<Zeitteil> {
    let zeitraum = crate::zeit::zeitraum(p, a)?;
    let spannen = spannen_je_quelle(a);
    let mut strahl: Vec<(Spanne, Strahlpunkt)> = p
        .quellen
        .iter()
        .filter_map(|q| {
            let s = spannen.get(q.id.as_str())?;
            let platz = |d: &Datum| a.zeitraum.as_ref().and_then(|z| crate::zeit::platz(z, d)).unwrap_or(0);
            let textstellen = a.abschnitte.iter().filter(|x| x.quelle_id == q.id && x.datum.is_some()).count();
            Some((*s, Strahlpunkt { titel: q.titel.clone(), datum: spanne_lang(s), textstellen, platz_von: platz(&s.von), platz_bis: platz(&s.bis) }))
        })
        .collect();
    strahl.sort_by(|x, y| x.0.von.erster().cmp(&y.0.von.erster()).then(x.0.bis.letzter().cmp(&y.0.bis.letzter())));
    let strahl: Vec<Strahlpunkt> = strahl.into_iter().map(|x| x.1).collect();

    let mut s = match &zeitraum.dauer {
        Some(dauer) if strahl.len() > 1 => {
            format!("Die Quellen stammen {}. Zwischen der frühesten und der spätesten {} {dauer}.", zeitraum.im_satz, if dauer.starts_with("1 ") { "liegt" } else { "liegen" })
        }
        Some(dauer) => format!("Die Texte stammen {}, über {dauer} hinweg.", zeitraum.im_satz),
        None if strahl.len() > 1 => format!("Alle datierten Quellen stammen {}.", zeitraum.im_satz),
        None => format!("Die Quelle stammt {}.", zeitraum.im_satz),
    };
    if zeitraum.quellen_ohne > 0 {
        let n = zeitraum.quellen_mit + zeitraum.quellen_ohne;
        let _ = write!(
            s,
            " {} von {n} Quellen {} kein Datum und {} in diesem Teil.",
            if zeitraum.quellen_ohne == 1 { "Eine".to_string() } else { zeitraum.quellen_ohne.to_string() },
            if zeitraum.quellen_ohne == 1 { "hat" } else { "haben" },
            if zeitraum.quellen_ohne == 1 { "fehlt" } else { "fehlen" }
        );
    }
    let mut vergleiche = Vec::new();
    if let (Some(erster), Some(letzter)) = (zeitraum.abschnitte.first(), zeitraum.abschnitte.last()) {
        // Bei vielen Zeitabschnitten nur Anfang und Ende; alle stehen im Vergleich darunter.
        let namen = if zeitraum.abschnitte.len() <= 4 {
            aufzaehlung(&zeitraum.abschnitte.iter().map(|z| z.kurz.clone()).collect::<Vec<_>>())
        } else {
            format!("von {} bis {}", erster.kurz, letzter.kurz)
        };
        let _ = write!(
            s,
            " Sie fallen in {} Zeitabschnitte: {}; dazwischen liegen lange Strecken ohne Quellen. In den frühesten Texten ({}) gibt es {}, in den spätesten ({}) {}. {}",
            zeitraum.abschnitte.len(),
            namen,
            erster.kurz,
            bild(&erster.kennzahlen),
            letzter.kurz,
            bild(&letzter.kennzahlen),
            unterschied_satz("Später", unterschied(&erster.kennzahlen, &letzter.kennzahlen))
        );
        vergleiche.push(Zeitvergleich {
            ueberschrift: "Die Zeitabschnitte im Vergleich".into(),
            zeilen: zeitraum.abschnitte.iter().map(|z| vergleichszeile(z.kurz.clone(), &z.kennzahlen)).collect(),
        });
    }
    if let Some(t) = &zeitraum.stichtag {
        let _ = write!(
            s,
            " Vor dem Stichtag „{}“ ({}) gibt es {}, ab dann {}. {}",
            t.name,
            t.datum,
            bild(&t.davor),
            bild(&t.ab),
            unterschied_satz("Ab dem Stichtag", unterschied(&t.davor, &t.ab))
        );
        if t.unklar > 0 {
            let _ = write!(s, " {} {} sich keiner Seite zuordnen, weil ihr Datum zu grob ist.", textstellen(t.unklar), if t.unklar == 1 { "lässt" } else { "lassen" });
        }
        vergleiche.insert(
            0,
            Zeitvergleich {
                ueberschrift: format!("Vor und ab „{}“ ({})", t.name, t.datum),
                zeilen: vec![vergleichszeile("Davor".into(), &t.davor), vergleichszeile("Ab dann".into(), &t.ab)],
            },
        );
    }
    let lesehilfe = a.zeitraum.as_ref().map(|z| {
        let mut l = format!(
            "Je {}: Grün nach oben ist der Anteil Lob, Rot nach unten der Anteil Kritik; die feinen Striche zeigen die Spanne. Blass: weniger als {WENIG} eingeordnete Textstellen. Die Punkte darunter sind die Quellen.",
            z.einheit.name()
        );
        if z.punkte.iter().any(|p| p.luecke_davor.is_some()) {
            l.push_str(" Wo die Achse unterbrochen ist, liegt eine lange Strecke ohne Quellen.");
        }
        if zeitraum.stichtag.is_some() {
            l.push_str(" Die gestrichelte Linie ist der Stichtag.");
        }
        l
    });
    let mut anmerkung =
        String::from("Das Datum sagt, wann ein Text entstanden oder erschienen ist, nicht, über welche Zeit er spricht: Ein Text von heute über früher zählt zu heute.");
    match zeitraum.von_hand {
        0 => {}
        n if n == zeitraum.quellen_mit => anmerkung.push_str(if n == 1 { " Das Datum ist von Hand angegeben." } else { " Alle Daten sind von Hand angegeben." }),
        n => {
            let _ = write!(anmerkung, " Bei {} ist das Datum von Hand angegeben.", n_quellen(n));
        }
    }
    Some(Zeitteil { ueberschrift: "Aus welcher Zeit die Quellen stammen".into(), erzaehlt: s, anmerkung, lesehilfe, zeitraum, strahl, vergleiche })
}

/// „Gelobt wird vor allem „Lesesaal“.“ mit einem Beispiel im Wortlaut; `None` ohne Themen.
fn themen_kurz(t: &Themen, verb: &str, beispiel: &str) -> Option<String> {
    let erstes = t.liste.first()?;
    // „Vor allem“ nur, wenn die genannten wirklich häufiger sind als die übrigen: zwei Themen, wenn
    // sich beide vom dritten abheben, sonst eines, wenn es allein vorn liegt.
    let anzahl = |i: usize| t.liste.get(i).map_or(0, |x| x.anzahl);
    let (vorn, wie) = match t.liste.len() {
        1 => (1, if erstes.anzahl > 1 { " vor allem" } else { "" }),
        2 if anzahl(0) == anzahl(1) => (2, ""),
        2 => (1, " vor allem"),
        _ if anzahl(1) > anzahl(2) => (2, " vor allem"),
        _ if anzahl(0) > anzahl(1) => (1, " vor allem"),
        _ => (2, " unter anderem"),
    };
    let namen = aufzaehlung(&t.liste.iter().take(vorn).map(|x| format!("„{}“", x.name)).collect::<Vec<_>>());
    let mut s = format!("{} {}{wie} {namen}.", gross(verb), if vorn == 1 { "wird" } else { "werden" });
    if let Some(b) = &erstes.beleg {
        let _ = write!(s, " {beispiel}: „{b}“");
        if let Some(f) = &erstes.fundstelle {
            let _ = write!(s, " ({f})");
        }
        // Endet das Zitat selbst als Satz, braucht es keinen zweiten Punkt.
        if erstes.fundstelle.is_some() || !b.ends_with(['.', '!', '?', '…']) {
            s.push('.');
        }
    }
    Some(s)
}

/// „Kurz gesagt“: das Bild der Quellen als kurzer Text, mit Vorbehalt am Anfang und am Ende.
fn kurz_gesagt(p: &Projekt, k: &Kennzahlen, lob: &Themen, kritik: &Themen, uneins: Option<&Uneins>, zeit: Option<&Zeitteil>) -> Lesetext {
    let grundlage = if p.quellen.len() == 1 { "der analysierten Quelle".to_string() } else { format!("der {} analysierten Quellen", p.quellen.len()) };
    let mut absaetze = Vec::new();
    let Some(lesart) = lesart(k) else {
        return Lesetext {
            ueberschrift: "Kurz gesagt".into(),
            absaetze: vec![format!("Auf Grundlage {grundlage} lässt sich nichts sagen: Keine Textstelle ließ sich als Lob, Kritik oder neutral einordnen.")],
        };
    };
    // Stammen alle Texte aus einer bekannten Zeit, gehört sie gleich in den ersten Satz.
    let ganz_datiert = zeit.filter(|z| z.zeitraum.ohne_datum == 0 && z.zeitraum.quellen_ohne == 0);
    let aus_der_zeit = ganz_datiert.map(|z| format!(" {}", z.zeitraum.im_satz)).unwrap_or_default();
    let mut s = format!("Auf Grundlage {grundlage}{aus_der_zeit} scheint es so zu sein, dass {lesart}.");
    let (l, r) = (kachel(k, Klasse::Positiv), kachel(k, Klasse::Negativ));
    if l.anzahl + r.anzahl > 0 {
        let verb = r.verb.split_once(' ').map_or(r.verb.as_str(), |x| x.1);
        let _ = write!(s, " {}, {} {verb}.", l.satz.trim_end_matches('.'), r.haeufigkeit);
    }
    absaetze.push(s);
    absaetze.extend(themen_kurz(lob, "gelobt", "Ein Beispiel"));
    absaetze.extend(themen_kurz(kritik, "kritisiert", "So klingt das"));
    let mut s = String::new();
    if let Some(u) = uneins.and_then(|u| u.liste.first()) {
        let _ = write!(s, "Bei „{}“ gehen die Texte auseinander: {}.", u.name, u.anzahl_text);
    }
    if let Some(z) = zeit {
        if ganz_datiert.is_none() {
            let _ = write!(s, "{}Soweit sie ein Datum haben, stammen die Texte {}.", if s.is_empty() { "" } else { " " }, z.zeitraum.im_satz);
        }
        // Ein Wandel steht hier nur, wenn er deutlich ist.
        let wandel = |wann: &str, als: &str, u: Option<Unterschied>| match u {
            Some(Unterschied::Freundlicher) => Some(format!(" {wann} fällt das Bild deutlich freundlicher aus als {als}.")),
            Some(Unterschied::Kritischer) => Some(format!(" {wann} fällt das Bild deutlich kritischer aus als {als}.")),
            _ => None,
        };
        if let Some(t) = &z.zeitraum.stichtag {
            s.extend(wandel(&format!("Ab dem Stichtag „{}“", t.name), "davor", unterschied(&t.davor, &t.ab)));
        } else if let [erster, .., letzter] = z.zeitraum.abschnitte.as_slice() {
            s.extend(wandel(
                &format!("In den spätesten Texten ({})", letzter.kurz),
                &format!("in den frühesten ({})", erster.kurz),
                unterschied(&erster.kennzahlen, &letzter.kennzahlen),
            ));
        }
    }
    if !s.is_empty() {
        absaetze.push(s.trim_start().to_string());
    }
    absaetze.push("Das ist eine Lesart dieser Texte, kein Beweis. Andere Quellen könnten ein anderes Bild ergeben, und nicht jede Textstelle ist richtig eingeordnet.".into());
    Lesetext { ueberschrift: "Kurz gesagt".into(), absaetze }
}

/// Was die Messung des Verfahrens sagt, in einfachen Worten.
fn messung_in_worten(a: &Analyse) -> String {
    let Some(m) = &a.verfahren.referenz else {
        return "Wie oft dieses Verfahren richtig liegt, ist nicht gemessen. Die Zahlen geben nur einen ersten Eindruck.".into();
    };
    let g = &m.guete;
    let mut s = format!("Gemessen ist das an {} Texten ({}), die Menschen vorher eingeordnet hatten. ", m.gesamt(), m.textsorte);
    if m.ohne_strittige && g.anzahl < m.gesamt() {
        let _ = write!(s, "Bei {} davon legte sich das Verfahren fest; ", g.anzahl);
        let _ = write!(s, "{} dieser Urteile stimmten mit den Menschen überein", etwa_von_zehn(g.genauigkeit));
    } else {
        let _ = write!(s, "{} Urteile stimmten mit den Menschen überein", gross(&etwa_von_zehn(g.genauigkeit)));
    }
    let _ = write!(s, " ({}).", spanne_von_zehn(g.genauigkeit_unten, g.genauigkeit_oben));
    if let Some((kritik, lob)) = crate::referenz::neutral_verlesen(m) {
        let _ = write!(s, " Neutrale Texte hielt es zu {} für Kritik und zu {} für Lob.", crate::statistik::prozent(kritik), crate::statistik::prozent(lob));
    }
    s.push_str(" Bei anderen Texten kann es besser oder schlechter liegen.");
    s
}

fn sicherheit(p: &Projekt, a: &Analyse) -> Sicherheit {
    let k = &a.kennzahlen;
    let mut umfang =
        format!("Das Ergebnis beruht auf {}.", if k.bewertbar == 1 { "1 eingeordneten Textstelle".into() } else { format!("{} eingeordneten Textstellen", k.bewertbar) });
    umfang.push_str(if k.kleine_stichprobe { " Das ist wenig: Schon einzelne Textstellen verschieben das Bild." } else { " Je mehr es sind, desto enger werden die Spannen." });
    umfang.push_str(" Die Spannen zeigen, wie stark die Zahlen durch Zufall schwanken können. Sie sind eher zu schmal, weil Sätze desselben Textes zusammenhängen.");
    Sicherheit {
        ueberschrift: "Wie sicher ist das?".into(),
        punkte: vec![
            Schritt {
                titel: "Eine Lesart, kein Beweis".into(),
                text: format!(
                    "Der Bericht fasst zusammen, wie in {} geschrieben wird. Er prüft nicht, ob das Geschriebene stimmt, und sagt nicht, was andere denken. Andere Quellen könnten ein anderes Bild ergeben.",
                    if p.quellen.len() == 1 { "dieser Quelle".into() } else { format!("diesen {} Quellen", p.quellen.len()) }
                ),
            },
            Schritt {
                titel: "Texte, nicht Menschen".into(),
                text: "Eingeordnet wird, was in den Texten steht. Über die Menschen, die schreiben oder über die geschrieben wird, über ihre Gefühle und Absichten sagt der Bericht nichts.".into(),
            },
            Schritt { titel: "Das Verfahren kann irren".into(), text: messung_in_worten(a) },
            Schritt { titel: "Wie viel Text dahintersteht".into(), text: umfang },
        ],
        schluss: "Der Bericht beansprucht keine absolute Richtigkeit. Genaue Zahlen und die Methode stehen weiter unten.".into(),
    }
}

fn erklaerung(p: &Projekt, a: &Analyse) -> Erklaerung {
    let v = &a.verfahren;
    const BELEGT: &str = "Jede Wertung muss mit Worten aus dem Text belegt sein; erfundene Belege werden verworfen. Die Texte verlassen dabei den Rechner nicht.";
    let einordnen = if v.kennung.starts_with("sorgfalt:") {
        format!("Zwei KI-Sprachmodelle lesen jede Textstelle unabhängig voneinander: Lob, Kritik, beides oder neutral? Sind sie sich nicht einig, denken sie länger nach. Bleiben sie uneins, gilt die Stelle als strittig und zählt nicht mit. {BELEGT}")
    } else if v.kennung.starts_with("sprachmodell:") {
        format!("Ein KI-Sprachmodell liest jede Textstelle für sich: Lob, Kritik, beides oder neutral? {BELEGT}")
    } else {
        "Ein Verfahren mit festen Regeln ordnet jede Textstelle ein: Lob, Kritik, beides oder neutral, und zeigt die Wörter, auf denen die Einordnung beruht.".into()
    };
    Erklaerung {
        ueberschrift: "Kurz erklärt: Was ist eine Sentimentanalyse?".into(),
        einleitung: "Eine Sentimentanalyse liest Texte wie jemand mit zwei Textmarkern: grün für Lob, rot für Kritik. Am Ende wird gezählt. Das Besondere: Jede Markierung lässt sich nachprüfen.".into(),
        schritte: vec![
            Schritt {
                titel: "Zerlegen".into(),
                text: format!("Jede Quelle wird in kurze Textstellen geteilt, meist einzelne Sätze. Hier sind es {} aus {}.", textstellen(a.kennzahlen.abschnitte), n_quellen(p.quellen.len())),
            },
            Schritt { titel: "Einordnen".into(), text: einordnen },
            Schritt {
                titel: "Auszählen".into(),
                text: "Zum Schluss wird gezählt. Weil schon wenige Textstellen mehr oder weniger das Bild verschieben können, steht bei jeder Zahl eine Spanne: In etwa 95 von 100 solchen Auszählungen enthält sie den wahren Wert.".into(),
            },
        ],
    }
}

/// Das Symbol einer Quelle aus Format und Art.
pub fn symbol(q: &Quelle) -> Symbol {
    if q.tabelle.is_some() {
        return Symbol::Tabelle;
    }
    match q.format.as_deref() {
        Some("csv" | "xlsx" | "xls" | "ods") => Symbol::Tabelle,
        Some("png" | "jpg" | "webp" | "tif" | "gif" | "bmp") => Symbol::Bild,
        Some("mp3" | "wav" | "m4a" | "aac" | "ogg" | "flac" | "aif") => Symbol::Audio,
        Some("mp4" | "mov" | "mkv" | "webm") => Symbol::Video,
        Some("html") if q.art == QuellenArt::Adresse => Symbol::Webseite,
        Some(_) => Symbol::Dokument,
        None => match q.art {
            QuellenArt::Adresse => Symbol::Webseite,
            QuellenArt::Datei => Symbol::Dokument,
            QuellenArt::Eingabe => Symbol::Text,
        },
    }
}

fn karte(q: &Quelle, nummer: Option<usize>, a: &Analyse, spanne: Option<&Spanne>) -> QuellenKarte {
    let art = match (q.format.as_deref(), q.art) {
        (Some(f), art) => format_name(f, art).to_string(),
        (None, QuellenArt::Adresse) => "Webseite".into(),
        (None, QuellenArt::Datei) => "Datei".into(),
        (None, QuellenArt::Eingabe) => "Eingefügter Text".into(),
    };
    // „Stadtführer.txt“ unter „Stadtführer“ sagt nichts Neues; der volle Name steht bei den Prüfsummen.
    let herkunft = q.herkunft.clone().filter(|h| *h != q.titel && h.rsplit_once('.').is_none_or(|(stamm, _)| stamm != q.titel));
    let adresse = herkunft.clone().filter(|h| q.art == QuellenArt::Adresse && (h.starts_with("http://") || h.starts_with("https://")));
    let mut angaben: Vec<String> = Vec::new();
    if q.art == QuellenArt::Adresse {
        angaben.push(abgerufen(q));
    }
    if q.tabelle.is_some() {
        angaben.push(if q.zeilen.len() == 1 { "1 Zeile".into() } else { format!("{} Zeilen", q.zeilen.len()) });
    }
    match q.erkennung.as_ref().map(|e| e.art) {
        Some(Erkennungsart::Texterkennung) => angaben.push("Text per Texterkennung gelesen".into()),
        Some(Erkennungsart::Abschrift) => angaben.push("Aufnahme abgeschrieben".into()),
        None => {}
    }
    let k = a.je_quelle.iter().find(|x| x.quelle_id == q.id).map(|x| x.kennzahlen.clone()).unwrap_or_else(|| crate::statistik::kennzahlen([]));
    QuellenKarte {
        id: q.id.clone(),
        nummer,
        symbol: symbol(q),
        art,
        titel: q.titel.clone(),
        herkunft,
        adresse,
        datum: spanne.map(spanne_lang),
        datum_art: spanne.map(|_| {
            if q.zeilen.iter().any(|z| z.datum.is_some()) {
                "Datum der Zeilen".into()
            } else if q.datum_von_hand {
                "von Hand datiert".into()
            } else {
                "veröffentlicht".into()
            }
        }),
        angaben,
        textstellen: k.abschnitte,
        zusammenfassung: zusammenfassung(&k),
        verteilung: verteilung(&k),
        hinweise: q.hinweise.clone(),
    }
}

fn quellenteil(p: &Projekt, a: &Analyse) -> Quellenteil {
    let mut lesehilfe =
        if p.quellen.len() == 1 { "Auf dieser Quelle beruht der Bericht.".to_string() } else { format!("Auf diesen {} Quellen beruht der Bericht.", p.quellen.len()) };
    if aus_dem_netz(p) {
        lesehilfe.push_str(" Seiten aus dem Netz wurden nur übernommen, wenn sie Textanalyse nicht untersagen (§ 44b UrhG).");
    }
    let spannen = spannen_je_quelle(a);
    let mehrere = p.quellen.len() > 1;
    Quellenteil {
        ueberschrift: "Quellen".into(),
        lesehilfe,
        karten: p.quellen.iter().enumerate().map(|(i, q)| karte(q, mehrere.then_some(i + 1), a, spannen.get(q.id.as_str()))).collect(),
    }
}

fn wolkenteil(a: &Analyse) -> Option<Teil> {
    let z = crate::wortwolke::zaehlen(a);
    if z.woerter.is_empty() {
        return None;
    }
    Some(if crate::wortwolke::legende(&z).is_empty() {
        Teil {
            ueberschrift: "Worüber am meisten geschrieben wird".into(),
            lesehilfe: "Je größer ein Wort, desto mehr Textstellen nennen es. Füllwörter und Allerweltswörter wie „Uhr“ oder „einfach“ sind weggelassen.".into(),
        }
    } else {
        Teil {
            ueberschrift: "Worüber und wie geschrieben wird".into(),
            lesehilfe: "Je größer ein Wort, desto mehr Textstellen nennen es. Ohne Farbe: worüber geschrieben wird. Farbig und kursiv: wie darüber geschrieben wird, mit welchen Wörtern gelobt oder kritisiert wird.".into(),
        }
    })
}

/// „Worum es geht“ aus der Zusammenfassung, wenn sie zu den Quellen dieser Analyse gehört.
pub(crate) fn worum(p: &Projekt, pruefsummen: &[(String, String)]) -> Option<Worum> {
    let z = p.zusammenfassung_zu(pruefsummen)?;
    let mehrere = p.quellen.len() > 1;
    let verweis = |id: &str| p.quellen.iter().position(|q| q.id == id).map(|i| Verweis { nummer: i + 1, titel: p.quellen[i].titel.clone() });
    let absatz = |titel: Option<&str>, saetze: &[Satz]| {
        let mut quellen: Vec<Verweis> = if mehrere { quellen_von(saetze).into_iter().filter_map(verweis).collect() } else { Vec::new() };
        quellen.sort_by_key(|v| v.nummer);
        Quellenabsatz { titel: titel.filter(|t| !t.is_empty()).map(String::from), text: crate::zusammenfassung::absatz(saetze), quellen }
    };
    let je_quelle: Vec<Quellenabsatz> = z
        .quellen
        .iter()
        .filter(|_| mehrere)
        .filter_map(|k| verweis(&k.quelle_id).map(|v| Quellenabsatz { titel: Some(v.titel.clone()), text: k.text.clone(), quellen: vec![v] }))
        .collect();
    let mut hinweis = if mehrere {
        format!(
            "Von einer KI auf dem eigenen Rechner aus den {} Quellen geschrieben und Satz für Satz mit ihnen abgeglichen. Ob die Quellen recht haben, prüft der Bericht nicht.",
            p.quellen.len()
        )
    } else {
        "Von einer KI auf dem eigenen Rechner aus der Quelle geschrieben und Satz für Satz mit ihr abgeglichen. Ob die Quelle recht hat, prüft der Bericht nicht.".into()
    };
    if z.auszug {
        hinweis.push_str(" Gelesen wurde ein gleichmäßig verteilter Teil der Texte, nicht alles.");
    }
    if mehrere {
        hinweis.push_str(" Die kleinen Zahlen nennen die Quellen.");
    }
    Some(Worum {
        ueberzeile: "Worum es geht".into(),
        ueberschrift: Some(z.ueberschrift.clone()).filter(|t| !t.is_empty()),
        einstieg: absatz(None, &z.einstieg),
        eckdaten: z.eckdaten.iter().map(|e| Fakt { wert: e.wert.clone(), bezeichnung: e.was.clone() }).collect(),
        kapitel: z.kapitel.iter().map(|k| absatz(Some(&k.titel), &k.saetze)).collect(),
        je_quelle,
        hinweis,
    })
}

/// Der Vorbehalt zu einem nicht belastbaren Verfahren in einem Satz.
fn vorschau_kurz(a: &Analyse) -> Option<String> {
    crate::bericht::kennzeichen(&a.verfahren)?;
    Some(match &a.verfahren.referenz {
        Some(m) => format!("In einer Messung stimmten {} Urteilen mit denen von Menschen überein.", etwa_von_zehn(m.guete.genauigkeit)),
        None => "Wie oft dieses Verfahren richtig liegt, ist nicht gemessen.".into(),
    })
}

/// Die Erzählung zu einer Analyse.
pub fn erzaehlen(p: &Projekt, a: &Analyse) -> Erzaehlung {
    let k = &a.kennzahlen;
    let zeit = zeitteil(p, a);
    let (antwort, einordnung) = antwort(k);
    let mut grundlage = format!("Ausgewertet: {} aus {}.", textstellen(k.abschnitte), n_quellen(p.quellen.len()));
    let fakt = |wert: String, bezeichnung: &str| Fakt { wert, bezeichnung: bezeichnung.into() };
    let mut fakten = vec![
        fakt(k.abschnitte.to_string(), if k.abschnitte == 1 { "Textstelle" } else { "Textstellen" }),
        fakt(p.quellen.len().to_string(), if p.quellen.len() == 1 { "Quelle" } else { "Quellen" }),
    ];
    if let Some(z) = &zeit {
        let _ = write!(grundlage, " Zeitraum der Quellen: {}.", z.zeitraum.kurz.trim_end_matches('.'));
        fakten.push(fakt(z.zeitraum.kurz.clone(), "Zeitraum der Quellen"));
    }
    let kopf = Kopf {
        ueberzeile: format!("Sentimentanalyse · erstellt am {}", a.erstellt.with_timezone(&chrono::Local).format("%d.%m.%Y")),
        titel: p.ueberschrift().to_string(),
        ist_frage: p.frage.is_some(),
        antwort,
        einordnung,
        grundlage,
        fakten,
        vorbehalt: if p.quellen.len() == 1 { "Eine Lesart dieser Quelle, kein Beweis." } else { "Eine Lesart dieser Quellen, kein Beweis." }.into(),
        vorschau: vorschau(p, a),
        vorschau_kurz: vorschau_kurz(a),
        kennzeichen: crate::bericht::kennzeichen(&a.verfahren).map(String::from),
        tendenz: k.tendenz,
    };
    let (lob, kritik, uneins) = (themen(p, a, Klasse::Positiv), themen(p, a, Klasse::Negativ), uneins(p, a));
    let worum = worum(p, &a.pruefsummen);
    Erzaehlung {
        kopf,
        stimmung: worum.is_some().then(|| "Und wie wird darüber geschrieben?".into()),
        worum,
        kurz: kurz_gesagt(p, k, &lob, &kritik, uneins.as_ref(), zeit.as_ref()),
        blick: blick(k, Nebenlage::aus(a)),
        lob,
        kritik,
        uneins,
        stimmen: stimmen_waehlen(p, a),
        wortwolke: wolkenteil(a),
        entwicklung: entwicklung(a),
        zeit,
        sicherheit: sicherheit(p, a),
        erklaerung: erklaerung(p, a),
        quellen: quellenteil(p, a),
        weitere: Teil { ueberschrift: "Einzelheiten".into(), lesehilfe: "Für alle, die es genauer wissen oder nachprüfen wollen.".into() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::statistik::{kennzahlen, wilson};
    use crate::{analysieren, DemoWortliste};

    /// Kennzahlen aus Anzahlen: positiv, neutral, negativ, gemischt, nicht beurteilbar.
    fn zahlen(pos: usize, neu: usize, neg: usize, gem: usize, nb: usize) -> Kennzahlen {
        let mut k = Vec::new();
        for (n, kl) in [(pos, Klasse::Positiv), (neu, Klasse::Neutral), (neg, Klasse::Negativ), (gem, Klasse::Gemischt), (nb, Klasse::NichtBeurteilbar)] {
            k.extend(std::iter::repeat_n(kl, n));
        }
        kennzahlen(k)
    }

    #[test]
    fn natuerliche_haeufigkeiten_ehrlich_gerundet() {
        assert_eq!(von_zehn(17, 37, 17.0 / 37.0), "etwa 5 von 10");
        assert_eq!(von_zehn(0, 37, 0.0), "keine");
        assert_eq!(von_zehn(37, 37, 1.0), "alle");
        assert_eq!(von_zehn(1, 37, 1.0 / 37.0), "weniger als 1 von 10");
        assert_eq!(von_zehn(36, 37, 36.0 / 37.0), "mehr als 9 von 10");
        assert_eq!(etwa_von_zehn(0.25), "etwa 3 von 10", "kaufmännisch gerundet");
        // Intervallgrenzen nach außen: 17 von 37 liegt bei 31 % bis 62 %.
        let (u, o) = wilson(17, 37);
        assert_eq!(spanne_von_zehn(u, o), "3 bis 7 von 10");
        let (u, o) = wilson(6, 37);
        assert_eq!(spanne_von_zehn(u, o), "höchstens 4 von 10");
        let (u, o) = wilson(36, 37);
        assert_eq!(spanne_von_zehn(u, o), "mindestens 8 von 10");
        // Grenzen wie 0,3 dürfen durch Rundungsfehler nicht nach außen kippen.
        assert_eq!(spanne_von_zehn(0.1 + 0.2, 0.7), "3 bis 7 von 10");
        assert_eq!(spanne_von_zehn(0.0, 1.0), "0 bis 10 von 10");
        assert_eq!(spanne_von_zehn(0.3, 0.3), "etwa 3 von 10");
        assert_eq!(spanne_von_zehn(0.3, 0.4), "3 bis 4 von 10", "genaue Zehntel bleiben");
    }

    #[test]
    fn antwort_nie_staerker_als_die_tendenz() {
        let k = zahlen(30, 5, 5, 0, 0);
        assert_eq!(k.tendenz, Tendenz::Positiv);
        assert_eq!(antwort(&k).0, "In den Texten überwiegt das Lob.");
        let k = zahlen(5, 5, 30, 0, 0);
        assert_eq!(k.tendenz, Tendenz::Negativ);
        assert_eq!(antwort(&k).0, "In den Texten überwiegt die Kritik.");
        // 17 zu 12 bei 37: kein deutlicher Unterschied.
        let k = zahlen(17, 6, 12, 2, 0);
        assert_eq!(k.tendenz, Tendenz::Ausgeglichen);
        let (a, e) = antwort(&k);
        assert_eq!(a, "Etwas mehr Lob als Kritik, aber kein deutlicher Unterschied.");
        assert!(e.contains("Das kann Zufall sein"));
        assert_eq!(antwort(&zahlen(10, 2, 10, 0, 0)).0, "Lob und Kritik halten sich ungefähr die Waage.");
        assert_eq!(antwort(&zahlen(5, 2, 9, 0, 0)).0, "Etwas mehr Kritik als Lob, aber kein deutlicher Unterschied.");
        assert!(antwort(&zahlen(0, 8, 0, 1, 0)).0.starts_with("Die Texte werten kaum"));
        assert!(antwort(&zahlen(0, 1, 0, 8, 0)).0.starts_with("Lob und Kritik stehen meist"));
        assert!(antwort(&zahlen(0, 0, 0, 0, 3)).0.starts_with("Keine Antwort möglich"));
        assert!(antwort(&zahlen(2, 30, 1, 0, 0)).1.ends_with("Die meisten Textstellen sind neutral."));
    }

    /// Unter [`WERTEND_MIN`] wertenden Textstellen nennt die Antwort nie eine Seite als Sieger.
    #[test]
    fn antwort_bei_wenigen_wertenden() {
        let (a, e) = antwort(&zahlen(9, 0, 0, 0, 0));
        assert_eq!(a, "Bisher nur Lob, aber zu wenige Textstellen für eine sichere Aussage.");
        assert!(e.starts_with("Nur 9 Textstellen loben oder kritisieren."), "{e}");
        assert!(antwort(&zahlen(0, 3, 1, 0, 0)).1.starts_with("Nur 1 Textstelle lobt oder kritisiert."));
        assert!(antwort(&zahlen(2, 0, 5, 0, 0)).0.starts_with("Bisher mehr Kritik als Lob"));
        assert_eq!(antwort(&zahlen(2, 0, 2, 0, 0)).0, "Lob und Kritik halten sich bisher die Waage.");
    }

    #[test]
    fn kacheln_mit_spanne_und_nebenbei() {
        let lage = Nebenlage { uneinig: 1, ..Default::default() };
        let b = blick(&zahlen(17, 6, 12, 2, 3), lage);
        assert_eq!(b.kacheln.len(), 3);
        let lob = &b.kacheln[0];
        assert_eq!((lob.haeufigkeit.as_str(), lob.spanne.as_str(), lob.gezaehlt.as_str()), ("etwa 5 von 10", "3 bis 7 von 10", "17 von 37 gezählt"));
        assert_eq!(lob.satz, "Etwa 5 von 10 Textstellen loben.");
        assert!(lob.unten <= lob.anteil && lob.anteil <= lob.oben);
        assert_eq!(b.kacheln[2].verb, "Textstellen kritisieren");
        assert!(b.erzaehlt.starts_with("37 Textstellen ließen sich einordnen: 17 mit Lob, 12 mit Kritik, 6 neutral und 2 mit beidem."), "{}", b.erzaehlt);
        assert_eq!(b.nebenbei[0], "2 Textstellen enthalten Lob und Kritik zugleich (gemischt).");
        assert_eq!(
            b.nebenbei[1],
            "3 Textstellen zählen nicht mit: Bei 1 waren sich die beiden Modelle nicht einig (strittig), 2 ließen sich nicht einordnen, etwa weil es Fragen sind."
        );
        assert_eq!(b.verteilung.iter().map(|x| x.anzahl).collect::<Vec<_>>(), vec![17, 6, 2, 12, 3]);
        let z = b.tacho.unwrap();
        assert!(z.unten <= z.saldo && z.saldo <= z.oben && z.spanne.contains(" bis "));
        assert_eq!(z.satz, "Auf 100 Textstellen kommen 14 mehr mit Lob als mit Kritik.");
        assert!(z.spanne_satz.starts_with("Die Spanne reicht von ") && z.spanne_satz.contains("mehr mit Kritik bis"), "{}", z.spanne_satz);
        let ohne = Nebenlage::default();
        assert_eq!(blick(&zahlen(40, 5, 5, 0, 0), ohne).kacheln[1].satz, "Etwa 1 von 10 Textstellen ist neutral.");
        assert_eq!(blick(&zahlen(40, 1, 0, 0, 0), ohne).kacheln[1].satz, "Weniger als 1 von 10 Textstellen ist neutral.");
        assert_eq!(blick(&zahlen(40, 1, 0, 0, 0), ohne).kacheln[2].satz, "Keine Textstelle kritisiert.");
        assert!(blick(&zahlen(0, 0, 0, 0, 2), ohne).kacheln.is_empty(), "ohne Bewertbares keine Zahlen");
        let hand = blick(&zahlen(12, 0, 0, 0, 0), Nebenlage { von_hand: 1, mit_beispielen: 2, uneinig: 0 });
        assert_eq!(hand.nebenbei[0], "3 strittige Textstellen sind nachträglich entschieden (1 von Hand, 2 mit Beispielen aus dem Training) und zählen mit.");
    }

    #[test]
    fn saldo_in_worten() {
        assert_eq!(saldo_satz(-0.2), "Auf 100 Textstellen kommen 20 mehr mit Kritik als mit Lob.");
        assert_eq!(saldo_satz(0.001), "Lob und Kritik kommen etwa gleich oft vor.");
        assert_eq!(saldo_spanne_satz(-0.081, 0.349), "Die Spanne reicht von 9 mehr mit Kritik bis 35 mehr mit Lob (95 %).");
        assert_eq!(saldo_spanne_satz(0.1, 0.3), "Die Spanne reicht von 10 bis 30 mehr mit Lob (95 %).");
        assert_eq!(saldo_spanne_satz(-0.3, 0.0), "Die Spanne reicht von 0 bis 30 mehr mit Kritik (95 %).");
    }

    #[test]
    fn zitate_ohne_doppelte_anfuehrungszeichen() {
        assert_eq!(zitat_text("„Der Saal ist hell.“"), "Der Saal ist hell.");
        assert_eq!(zitat_text("„Der Saal ist hell, sagt sie."), "Der Saal ist hell, sagt sie.");
        assert_eq!(zitat_text("Er nannte es „großartig“ und ging."), "Er nannte es ‚großartig‘ und ging.");
        assert_eq!(zitat_text("Er sagte: »Nie wieder!«"), "Er sagte: ›Nie wieder!‹");
        assert_eq!(zitat_text("\"Gut\" und \"besser\""), "‚Gut‘ und ‚besser‘");
        assert_eq!(zitat_text(""), "");
        // Die Belege wandern mit, wenn vorn ein Zeichen wegfällt.
        let b = Beleg { von: 1, bis: 4, wort: "Gut".into(), richtung: Klasse::Positiv, verneint: false, gegenstand: None };
        let (t, belege) = stimme_text("„Gut gemacht. ", &[b]);
        assert_eq!((t.as_str(), belege[0].von, belege[0].bis), ("Gut gemacht.", 0, 3));
    }

    #[test]
    fn fenster_um_kurze_belege() {
        let text = format!("{}lobten{}", "vorher ".repeat(40), " nachher".repeat(40));
        let von = "vorher ".len() * 40;
        let f = fenster(&text, von, von + 6);
        assert!(f.starts_with("… vorher") && f.ends_with("nachher …") && f.contains(" lobten "), "{f}");
        assert!(f.chars().count() <= BELEG_MAX, "{}", f.chars().count());
        assert_eq!(fenster("Kurz lobten sie.", 5, 11), "Kurz lobten sie.");
    }

    #[test]
    fn erzaehlung_eines_projekts() {
        let mut p = Projekt::neu("Café").unwrap();
        p.quelle_hinzufuegen(
            QuellenArt::Adresse,
            "Rundschau",
            "Der Kuchen war hervorragend und lecker. Der Kaffee war leider kalt. Wir kamen um zehn an.",
            Some("https://example.org/rundschau".into()),
        )
        .unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Notiz", "Der Service war freundlich.", None).unwrap();
        let a = analysieren(&p, &DemoWortliste);
        let e = erzaehlen(&p, &a);
        assert_eq!(e.kopf.titel, "Café");
        assert!(!e.kopf.ist_frage);
        assert!(e.kopf.ueberzeile.starts_with("Sentimentanalyse · erstellt am "));
        assert!(e.kopf.vorschau.is_some(), "die Demo-Wortliste ist nicht belastbar");
        assert_eq!(e.kopf.grundlage, "Ausgewertet: 4 Textstellen aus 2 Quellen.");
        assert_eq!(e.kopf.fakten.len(), 2, "ohne Datum kein Zeitraum");
        assert!(e.zeit.is_none() && e.uneins.is_none());
        assert_eq!(e.stimmen.liste.first().map(|s| s.klasse), Some(Klasse::Positiv));
        assert!(e.stimmen.liste.iter().all(|s| !s.belege.is_empty()), "Stimmen nur mit Beleg");
        assert_eq!(e.entwicklung.quellen.len(), 2);
        assert!(e.entwicklung.gruppen.is_none());
        let vergleich = e.entwicklung.erzaehlt.as_deref().unwrap();
        assert!(vergleich.starts_with("In einer von 2 Quellen gibt es mehr Lob als Kritik, in einer gleich viel Lob und Kritik."), "{vergleich}");
        assert!(vergleich.contains("„Rundschau“ liefert mehr als die Hälfte"));
        assert_eq!(e.erklaerung.schritte.len(), 3);
        assert!(e.erklaerung.schritte[0].text.contains("4 Textstellen aus 2 Quellen"));
        let karte = &e.quellen.karten[0];
        assert_eq!((karte.symbol, karte.art.as_str()), (Symbol::Webseite, "Webseite"));
        assert_eq!(karte.adresse.as_deref(), Some("https://example.org/rundschau"));
        assert!(karte.angaben.iter().any(|x| x.starts_with("abgerufen am ")));
        assert_eq!(karte.zusammenfassung, "3 Textstellen · 1 Lob · 1 Kritik");
        assert_eq!(e.quellen.karten[1].symbol, Symbol::Text);
        assert!(e.quellen.lesehilfe.contains("§ 44b UrhG"));

        // „Kurz gesagt“: Vorbehalt vorn und hinten, Beispiele im Wortlaut.
        assert!(e.kurz.absaetze[0].starts_with("Auf Grundlage der 2 analysierten Quellen scheint es so zu sein, dass "), "{:?}", e.kurz.absaetze);
        assert!(e.kurz.absaetze.last().unwrap().contains("kein Beweis"));
        assert!(e.kurz.absaetze.iter().any(|x| x.contains("Der Kuchen war hervorragend und lecker.")), "{:?}", e.kurz.absaetze);
        assert_eq!(e.sicherheit.punkte.len(), 4);
        assert!(e.sicherheit.punkte[2].text.contains("nicht gemessen"));
        assert!(e.sicherheit.schluss.contains("keine absolute Richtigkeit"));

        p.frage_setzen("Wie gefällt das Café?").unwrap();
        let e = erzaehlen(&p, &a);
        assert_eq!(e.kopf.titel, "Wie gefällt das Café?");
        assert!(e.kopf.ist_frage);

        // Für die App: Feldnamen in camelCase.
        let json = serde_json::to_value(&e).unwrap();
        assert!(json["kopf"]["istFrage"].as_bool().unwrap());
        assert!(json["blick"]["kacheln"][0]["haeufigkeit"].is_string());
        assert!(json["quellen"]["karten"][0]["zusammenfassung"].is_string());
        assert!(json["entwicklung"]["quellen"][0]["quelleId"].is_string());
        assert_eq!(json["quellen"]["karten"][0]["symbol"], "webseite");
    }

    /// Wie bei einer historischen Person: Texte von 1863 und von heute in einer Analyse.
    #[test]
    fn zeitteil_mit_zeitabschnitten_und_stichtag() {
        let mut p = Projekt::neu("Rede").unwrap();
        let gut = "Die Rede war hervorragend. ".repeat(12);
        let schlecht = "Die Rede war schlecht. ".repeat(12);
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Zeitung", &schlecht, None).unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Lehrbuch", &gut, None).unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Notiz", "Die Rede war kurz.", None).unwrap();
        let ids: Vec<String> = p.quellen.iter().map(|q| q.id.clone()).collect();
        p.datum_setzen(&ids[0], "1863").unwrap();
        p.datum_setzen(&ids[1], "2024").unwrap();
        let a = analysieren(&p, &DemoWortliste);
        let e = erzaehlen(&p, &a);
        let z = e.zeit.as_ref().unwrap();
        assert!(z.erzaehlt.starts_with("Die Quellen stammen aus den Jahren 1863 bis 2024. Zwischen der frühesten und der spätesten liegen 161 Jahre."), "{}", z.erzaehlt);
        assert!(z.erzaehlt.contains("Eine von 3 Quellen hat kein Datum und fehlt in diesem Teil."), "{}", z.erzaehlt);
        assert!(z.erzaehlt.contains("2 Zeitabschnitte: 1863 und 2024"), "{}", z.erzaehlt);
        assert!(z.erzaehlt.contains("Später fällt das Bild deutlich freundlicher aus"), "{}", z.erzaehlt);
        assert_eq!(
            z.strahl.iter().map(|s| (s.titel.as_str(), s.datum.as_str(), s.platz_von, s.textstellen)).collect::<Vec<_>>(),
            vec![("Zeitung", "1863", 0, 12), ("Lehrbuch", "2024", 1, 12)]
        );
        assert_eq!(z.vergleiche[0].zeilen.len(), 2);
        assert_eq!(e.kopf.fakten[2].wert, "1863–2024");
        assert!(
            e.kurz.absaetze.iter().any(|x| x.starts_with("In den spätesten Texten (2024) fällt das Bild deutlich freundlicher aus als in den frühesten (1863).")
                || x.contains(" In den spätesten Texten (2024) fällt")),
            "{:?}",
            e.kurz.absaetze
        );
        assert_eq!(e.quellen.karten[0].datum.as_deref(), Some("1863"));
        assert_eq!(e.quellen.karten[0].datum_art.as_deref(), Some("von Hand datiert"));
        assert!(z.anmerkung.ends_with("Alle Daten sind von Hand angegeben."), "{}", z.anmerkung);

        p.stichtag_setzen("Gedenkjahr", "1963").unwrap();
        let e = erzaehlen(&p, &a);
        let z = e.zeit.unwrap();
        assert!(
            z.erzaehlt.contains("Vor dem Stichtag „Gedenkjahr“ (1963) gibt es Lob in keiner und Kritik in 12 von 12 Textstellen, ab dann Lob in 12 und Kritik in keiner"),
            "{}",
            z.erzaehlt
        );
        assert_eq!(z.vergleiche[0].ueberschrift, "Vor und ab „Gedenkjahr“ (1963)");
        assert!(z.lesehilfe.unwrap().contains("gestrichelte Linie"));
    }

    #[test]
    fn themen_mit_woertlichem_beleg() {
        let mut p = Projekt::neu("Bibliothek").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Stimmen", "Der Lesesaal ist hervorragend und hell. Die Automaten sind schlecht.", None).unwrap();
        let mut a = analysieren(&p, &DemoWortliste);
        // Ohne genannte Gegenstände: angenähert über großgeschriebene Wörter.
        let e = erzaehlen(&p, &a);
        assert!(e.lob.lesehilfe.contains("angenähert"));
        assert!(e.lob.liste.iter().all(|t| t.beleg.as_deref().is_none_or(|b| b.contains(&t.name))));

        // Wie beim Sprachmodell: jede Wertung mit Gegenstand.
        a.verfahren.gegenstaende_genannt = true;
        for x in &mut a.abschnitte {
            for b in &mut x.belege {
                b.gegenstand = Some(if b.richtung == Klasse::Positiv { "Lesesaal" } else { "Automaten" }.into());
            }
        }
        let gegenstand = |name: &str, positiv, negativ| crate::modell::Gegenstand {
            name: name.into(),
            formen: vec![],
            nennungen: positiv + negativ,
            positiv,
            neutral: 0,
            negativ,
            gemischt: 0,
            saldo: 0.0,
        };
        a.gegenstaende = vec![gegenstand("Lesesaal", 1, 0), gegenstand("Automaten", 0, 1)];
        let e = erzaehlen(&p, &a);
        assert!(!e.lob.lesehilfe.contains("angenähert"));
        assert_eq!(e.lob.liste.len(), 1);
        let t = &e.lob.liste[0];
        assert_eq!((t.name.as_str(), t.anzahl_text.as_str()), ("Lesesaal", "einmal gelobt"));
        assert_eq!(e.lob.erzaehlt, "Gelobt wird „Lesesaal“ (einmal).");
        // Ein einzelnes Wort als Beleg wird zum ganzen, kurzen Abschnitt.
        assert_eq!(t.beleg.as_deref(), Some("Der Lesesaal ist hervorragend und hell."));
        assert_eq!(e.kritik.liste[0].name, "Automaten");
        assert_eq!(e.kritik.liste[0].beleg.as_deref(), Some("Die Automaten sind schlecht."));
        assert!(e.uneins.is_none());

        // Ein Thema, das nur in den Textstellen eines anderen vorkommt, steht nicht noch einmal da.
        a.gegenstaende = vec![gegenstand("Automaten", 0, 1), gegenstand("Kaffeeautomat", 0, 1)];
        let belege = a.abschnitte[1].belege.clone();
        a.abschnitte[1].belege.extend(belege.into_iter().map(|b| Beleg { gegenstand: Some("Kaffeeautomat".into()), ..b }));
        assert_eq!(erzaehlen(&p, &a).kritik.liste.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["Automaten"]);

        // Dasselbe Thema gelobt und kritisiert: „Wo die Texte uneins sind“.
        a.gegenstaende = vec![gegenstand("Lesesaal", 2, 3), gegenstand("Automaten", 2, 1), gegenstand("Theke", 1, 4), gegenstand("Café", 5, 0)];
        let u = erzaehlen(&p, &a).uneins.unwrap();
        assert_eq!(u.liste.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["Lesesaal", "Automaten"]);
        assert_eq!(u.liste[0].anzahl_text, "zweimal gelobt, dreimal kritisiert");
    }

    #[test]
    fn themen_in_worten() {
        let t = |name: &str, anzahl| Thema { name: name.into(), anzahl, anzahl_text: String::new(), beleg: None, fundstelle: None };
        assert_eq!(themen_satz(&[t("A", 3), t("B", 3), t("C", 1)], "gelobt"), "Am häufigsten gelobt werden „A“ und „B“ (je dreimal). Es folgt „C“ (einmal).");
        assert_eq!(themen_satz(&[t("A", 3), t("B", 2), t("C", 1)], "kritisiert"), "Am häufigsten kritisiert wird „A“ (dreimal). Es folgen „B“ (zweimal), dann „C“ (einmal).");
        assert_eq!(themen_satz(&[], "gelobt"), "Kein Thema wird in den Texten ausdrücklich gelobt.");
        let kurz = |x: &[(&str, usize)]| {
            let liste = x.iter().map(|(n, z)| t(n, *z)).collect();
            let themen = Themen { ueberschrift: String::new(), erzaehlt: String::new(), lesehilfe: String::new(), klasse: Klasse::Positiv, liste };
            themen_kurz(&themen, "gelobt", "Ein Beispiel").unwrap()
        };
        assert_eq!(kurz(&[("A", 3), ("B", 2), ("C", 1)]), "Gelobt werden vor allem „A“ und „B“.");
        assert_eq!(kurz(&[("A", 1), ("B", 1), ("C", 1)]), "Gelobt werden unter anderem „A“ und „B“.");
        // Nur eines hebt sich ab: Dann steht es allein.
        assert_eq!(kurz(&[("A", 4), ("B", 1), ("C", 1)]), "Gelobt wird vor allem „A“.");
        assert_eq!(kurz(&[("A", 4), ("B", 1)]), "Gelobt wird vor allem „A“.");
        assert_eq!(kurz(&[("A", 2), ("B", 2)]), "Gelobt werden „A“ und „B“.");
        assert_eq!(kurz(&[("A", 1)]), "Gelobt wird „A“.");
    }

    #[test]
    fn symbole_nach_format() {
        let mut p = Projekt::neu("x").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Datei, "a", "Text.", Some("a.pdf".into())).unwrap();
        for (format, symbol_) in [("pdf", Symbol::Dokument), ("mp3", Symbol::Audio), ("png", Symbol::Bild), ("csv", Symbol::Tabelle)] {
            p.quellen[0].format = Some(format.into());
            assert_eq!(symbol(&p.quellen[0]), symbol_);
        }
        assert!(kuerzen(&"wort ".repeat(60)).chars().count() <= BELEG_MAX);
        assert!(kuerzen(&"wort ".repeat(60)).ends_with("wort …"));
    }
}

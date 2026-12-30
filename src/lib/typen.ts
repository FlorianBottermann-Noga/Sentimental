// Spiegel der Rust-Datentypen aus `kern/src/modell.rs` (camelCase wie serialisiert).

export type Klasse = "positiv" | "neutral" | "negativ" | "gemischt" | "nicht_beurteilbar";
export type Tendenz = "positiv" | "negativ" | "ausgeglichen" | "offen";
export type QuellenArt = "eingabe" | "datei" | "adresse";

export interface Quelle {
  id: string;
  art: QuellenArt;
  titel: string;
  text: string;
  herkunft: string | null;
  sha256: string;
  zeichen: number;
  hinzugefuegt: string;
  /** Format der Datei oder Seite: pdf, docx, odt, html, txt, md. */
  format: string | null;
  /** Von wann der Text stammt: `JJJJ-MM-TT`, `JJJJ-MM` oder `JJJJ`. */
  datum: string | null;
  /** Das Datum wurde von Hand angegeben, nicht aus der Quelle gelesen. */
  datumVonHand?: boolean;
  hinweise: string[];
  original: string | null;
  /** Bei Tabellen: die gewählten Spalten. */
  tabelle?: TabellenInfo;
  /** Bei Tabellen: wo im Text jede Zeile beginnt. */
  zeilen?: Zeile[];
  /** Bei Abschriften: wo im Text welche Stelle der Aufnahme beginnt. */
  zeitmarken?: Zeitmarke[];
  /** Wie der Text gewonnen wurde, wenn er nicht in der Datei stand. */
  erkennung?: { art: "texterkennung" | "abschrift"; verfahren: string };
}

export interface Zeitmarke {
  von: number;
  sekunde: number;
}

export interface TabellenInfo {
  blatt: string | null;
  textspalte: string;
  datumsspalte: string | null;
  gruppenspalte: string | null;
}

export interface Zeile {
  nr: number;
  von: number;
  datum?: string;
  gruppe?: string;
}

export interface VerfahrenInfo {
  kennung: string;
  name: string;
  fassung: string;
  beschreibung: string;
  belastbar: boolean;
  /** Gemessen und nahe am Ziel, aber darunter: Ergebnisse nur für vorläufige Schlüsse. */
  vorlaeufig?: boolean;
  hinweis: string;
  /** Nennt das Verfahren den Gegenstand jeder Wertung (Sprachmodell)? */
  gegenstaendeGenannt?: boolean;
  /** Hauptmessung an einem Datensatz mit bekannter Bewertung; entscheidet, ob das Verfahren belastbar ist. */
  referenz?: Referenzmessung;
  /** Weitere Messungen zum Vergleich. */
  weitereReferenzen?: Referenzmessung[];
}

export interface KlassenGuete {
  klasse: Klasse;
  anzahl: number;
  gesagt: number;
  praezision: number;
  trefferquote: number;
  f1: number;
}

/** Güte an Texten mit bekannter Bewertung. */
export interface Guete {
  anzahl: number;
  makroF1: number;
  makroF1Unten: number;
  makroF1Oben: number;
  genauigkeit: number;
  genauigkeitUnten: number;
  genauigkeitOben: number;
  jeKlasse: KlassenGuete[];
}

/** Messung des Sprachmodells an einem frei lizenzierten Datensatz (bei der Entwicklung gemessen). */
export interface Referenzmessung {
  verfahren: string;
  datensatz: string;
  textsorte: string;
  urheber: string;
  lizenz: string;
  adresse: string;
  dateien: { name: string; sha256: string }[];
  auswahl: string;
  einordnung?: string;
  gemessenAm: string;
  verwechslung: { klasse: Klasse; gesagt: Partial<Record<Klasse, number>> }[];
  guete: Guete;
  /** Strittige Texte bleiben offen; die Güte gilt nur für die entschiedenen. */
  ohneStrittige?: boolean;
}

export interface Beleg {
  von: number;
  bis: number;
  wort: string;
  richtung: Klasse;
  verneint: boolean;
  /** Worüber geurteilt wird, wenn das Verfahren es nennt. */
  gegenstand?: string;
}

export interface Abschnitt {
  quelleId: string;
  nr: number;
  text: string;
  klasse: Klasse;
  belege: Beleg[];
  hinweise: string[];
  /** Bei Tabellen: Nummer der Zeile. */
  zeile?: number;
  /** Aus der Tabelle oder dem Datum der Quelle, so genau wie dort. */
  datum?: string;
  gruppe?: string;
  /** Bei Abschriften: Sekunde in der Aufnahme, an der der Abschnitt ungefähr beginnt. */
  zeit?: number;
  /** Eine strittige Stelle, die du oder deine Beispiele entschieden haben (`kern/src/entscheidung.rs`). */
  entscheid?: Entscheid;
}

/** Wer eine strittige Stelle entschieden hat. */
export type EntschiedenVon = "du" | "beispiele";

export interface Urteil {
  klasse: Klasse;
  belege: Beleg[];
  hinweise: string[];
}

export interface Entscheid {
  von: EntschiedenVon;
  /** Was das gemessene Verfahren gesagt hat (strittig). */
  verfahren: Urteil;
  /** Was die Modelle mit deinen Beispielen sagten. */
  beispiele?: Urteil;
}

export interface Anteil {
  klasse: Klasse;
  anzahl: number;
  anteil: number;
  unten: number;
  oben: number;
}

export interface Kennzahlen {
  abschnitte: number;
  bewertbar: number;
  nichtBeurteilbar: number;
  anteile: Anteil[];
  saldo: number | null;
  kleineStichprobe: boolean;
  tendenz: Tendenz;
}

export interface QuellenKennzahlen {
  quelleId: string;
  titel: string;
  kennzahlen: Kennzahlen;
}

export interface Gegenstand {
  name: string;
  nennungen: number;
  positiv: number;
  neutral: number;
  negativ: number;
  gemischt: number;
  saldo: number;
  /** Alle zusammengefassten Wortformen, wenn es mehrere sind. */
  formen?: string[];
}

export interface Analyse {
  erstellt: string;
  verfahren: VerfahrenInfo;
  pruefsummen: [string, string][];
  abschnitte: Abschnitt[];
  kennzahlen: Kennzahlen;
  jeQuelle: QuellenKennzahlen[];
  gegenstaende: Gegenstand[];
  zeitraum: Zeitreihe | null;
  gruppen: Gruppen | null;
  /** Stand der Beispiele beim letzten Nachrechnen. */
  beispiele?: string;
}

export type Zeiteinheit = "tag" | "woche" | "monat" | "jahr" | "jahrzehnt" | "jahrhundert";

export interface Zeitpunkt {
  von: string;
  bezeichnung: string;
  kennzahlen: Kennzahlen;
  /** So viele leere Zeiträume sind davor ausgelassen. */
  lueckeDavor?: number;
}

export interface Zeitreihe {
  einheit: Zeiteinheit;
  punkte: Zeitpunkt[];
  ohneDatum: number;
}

export interface GruppenKennzahlen {
  gruppe: string;
  beitraege: number;
  kennzahlen: Kennzahlen;
}

export interface Gruppen {
  spalte: string | null;
  jeGruppe: GruppenKennzahlen[];
  zusammengefasst: number;
  ohneGruppe: number;
}

export interface Projekt {
  format: number;
  id: string;
  name: string;
  /** Die Frage, die die Analyse beantworten soll (freiwillig). */
  frage?: string | null;
  angelegt: string;
  geaendert: string;
  quellen: Quelle[];
  analyse: Analyse | null;
  /** Ein Ereignis, das die Zeit in davor und danach teilt. */
  stichtag?: { name: string; datum: string } | null;
  /** „Worum es geht“; den Text setzt der Kern in den Bericht. */
  zusammenfassung?: { ueberschrift: string } | null;
}

// Prüfung von Hand (`kern/src/pruefung.rs`).

export interface Abweichung {
  hand: Klasse;
  verfahren: Klasse;
  anzahl: number;
}

export interface Uebereinstimmung {
  geprueft: number;
  gleich: number;
  anteil: number;
  unten: number;
  oben: number;
  kleineStichprobe: boolean;
  abweichungen: Abweichung[];
}

export interface PruefStand {
  uebereinstimmung: Uebereinstimmung | null;
  /** „80 %, 95-%-Intervall 49–94 %“ */
  satz: string | null;
}

// Sprachmodell (`src-tauri/src/sprachmodell.rs`).

/** Ein Modell aus dem Katalog der App (`kern/src/sprachmodell.rs`). */
export interface Katalogmodell {
  kennung: string;
  name: string;
  familie: string;
  hersteller: string;
  groesse: "kompakt" | "gross";
  beschreibung: string;
  repo: string;
  fassung: string;
  datei: string;
  sha256: string;
  bytes: number;
  lizenz: string;
  arbeitsspeicherGb: number;
  /** Gemessene Sekunden je Abschnitt (4 Rechenkerne, ohne Grafikkarte); 0: nicht gemessen. */
  sekundenJeAbschnitt: number;
}

export type Stufe = "belastbar" | "vorlaeufig" | "vorschau";

/** Güte eines Verfahrens aus seiner Referenzmessung. */
export interface Kurzguete {
  /** Übereinstimmung mit den Fachleuten an den entschiedenen Texten, mit 95-%-Intervall. */
  trefferquote: number;
  unten: number;
  oben: number;
  /** Anteil der Texte mit Urteil (1 bei Verfahren, die immer urteilen). */
  abdeckung: number;
  stufe: Stufe;
  /** Entschiedene und gemessene Texte. */
  anzahl: number;
  gesamt: number;
  datensatz: string;
  /** Gesetzt, wenn das Verfahren Lob, Kritik oder Sachliches oft nicht erkennt. */
  schwaeche: string | null;
}

/** Ein geladenes Modell. */
export interface GeladenesModell {
  kennung: string;
  name: string;
  herkunft: "katalog" | "eigen";
  datei: string;
  sha256: string;
  bytes: number;
  fassung: string | null;
  seit: string;
  aktiv: boolean;
  /** Gesetzt bei einem Teil des Sorgfaltsmodus (nur zusammen mit dem zweiten nutzbar). */
  katalog: Katalogmodell | null;
  /** Ein Modell, das frühere Fassungen der App angeboten haben (nutzbar wie ein eigenes). */
  frueher: boolean;
  /** Güte, wenn es allein arbeitet; `null`: nicht gemessen oder Teil des Sorgfaltsmodus. */
  guete: Kurzguete | null;
  /** Neuere Fassung als die mit der App ausgelieferte (nicht gemessen). */
  aktualisiert: boolean;
}

/** Der Sorgfaltsmodus: zwei Modelle, die sich gegenseitig prüfen. */
export interface SorgfaltStand {
  kennung: string;
  /** Beide Modelle sind geladen. */
  bereit: boolean;
  aktiv: boolean;
  /** Kennungen der Modelle, die noch fehlen. */
  fehlt: string[];
  /** Noch zu ladende Bytes, davon schon angehaltene Downloads. */
  bytes: number;
  teil: number;
  bytesGesamt: number;
  /** `null`: nicht gemessen (etwa nach der Aktualisierung eines Modells). */
  guete: Kurzguete | null;
  sekundenJeAbschnitt: number;
  arbeitsspeicherGb: number;
}

/** Stand der Sprachmodelle der App. */
export interface ModellStand {
  /** Die Modelle des Sorgfaltsmodus. */
  katalog: { modell: Katalogmodell; adresse: string; guete: Kurzguete | null; geladen: boolean; teil: number }[];
  geladen: GeladenesModell[];
  /** Kennung des aktiven Verfahrens (`sorgfalt.kennung` oder ein einzelnes Modell). */
  aktiv: string | null;
  sorgfalt: SorgfaltStand;
  /** Läuft gerade ein Download, eine Aktualisierung oder das Einbinden? */
  arbeit: { kennung: string; art: "laden" | "aktualisieren" | "einbinden" } | null;
  /** Gesetzt, wenn dieser Prozessor das Sprachmodell nicht ausführen kann. */
  prozessor: string | null;
  /** Liegt der Modellprozess bei der App? */
  programm: boolean;
}

export interface Abschriftmodell {
  kennung: string;
  name: string;
  beschreibung: string;
  datei: string;
  adresse: string;
  sha256: string;
  bytes: number;
  lizenz: string;
}

export interface AbschriftStand {
  /** Kennung des gewählten, geladenen Modells. */
  gewaehlt: string | null;
  katalog: { modell: Abschriftmodell; vorhanden: boolean; teil: number }[];
  /** Gesetzt, wenn dieser Prozessor die Abschrift nicht ausführen kann. */
  prozessor: string | null;
  /** Liegt der Erkennungsprozess bei der App? */
  programm: boolean;
  laedt: string | null;
}

/** Stand des Einlesens (Ereignis `einlesen-fortschritt`). */
export interface EinleseFortschritt {
  datei: string;
  nr: number;
  gesamt: number;
  anteil: number | null;
  text: string | null;
}

export interface LadeFortschritt {
  kennung: string;
  geladen: number;
  gesamt: number;
}

export interface AnalyseFortschritt {
  /** Die Analyse, die läuft. */
  id: string;
  fertig: number;
  gesamt: number;
}

/** Stand der Schritte eines Laufs (Zusammenfassung, Auswertung, deine Beispiele). */
export interface AnalyseSchritt {
  id: string;
  nummer: number;
  von: number;
  text: string;
  /** Das Modell wird gerade geladen. */
  laedt: boolean;
  /** Mehrere Stellen werden zugleich durchdacht: Die Antworten kommen gesammelt. */
  denkt: boolean;
  fertig: number;
  gesamt: number;
  /** Geschätzter Anteil der ganzen Analyse (0 bis 1). */
  anteil: number;
  /** Geschätzte Restzeit in Sekunden; `null` ohne Grundlage. */
  restSekunden: number | null;
  /** Davon in diesem Schritt. */
  schrittSekunden: number | null;
}

/** Welche Analyse läuft und welche unterbrochen wurden. */
export interface AnalyseLage {
  laeuft: string | null;
  unterbrochen: string[];
}

// Bericht und Wortwolke (`kern/src/bericht.rs`, `kern/src/wortwolke.rs`).

/** Was ein Begriff der Wolke ist: Thema (Nomen, Name) oder ein wertendes Wort. */
export type WortArt = "thema" | "lob" | "kritik" | "gemischt";

export interface Wort {
  wort: string;
  art: WortArt;
  /** In wie vielen Textstellen der Begriff vorkommt: das Gewicht. */
  textstellen: number;
  nennungen: number;
  /** Alle zusammengefassten Formen, häufigste zuerst. */
  formen: string[];
  /** Vorkommen in lobenden und kritischen Belegen (bei Themen 0). */
  lob: number;
  kritik: number;
}

export interface Wortzaehlung {
  woerter: Wort[];
  /** Gezeigte Themen und wertende Wörter stehen in mindestens so vielen Textstellen (0: keine). */
  abThemen: number;
  abWertend: number;
  quellen: number;
  woerterGesamt: number;
  textstellenGesamt: number;
}

export interface Legendeneintrag {
  farbe: string;
  /** CSS-Klasse, über die der dunkle Modus die Farbe tauscht. */
  klasse: string;
  name: string;
}

export interface Grafiken {
  /**
   * Der ganze Bericht als HTML zum Einbetten, wortgleich mit dem Export. Vor der ersten Analyse nur
   * „Worum es geht“, sobald es geschrieben ist.
   */
  bericht: string | null;
  /** Dem Bericht fehlt die Zusammenfassung der Quellen, und sie ließe sich nachholen. */
  worumFehlt: boolean;
  /** Wortwolke als SVG (fehlt, wenn kein Wort oft genug vorkommt). */
  wolke: string | null;
  woerter: Wortzaehlung | null;
  /** Je Wort der Hinweis beim Zeigen, in der Reihenfolge von `woerter.woerter`. */
  hinweise: string[];
  /** Leer, wenn die Wolke nur Themen zeigt. */
  legende: Legendeneintrag[];
  beschriftung: string;
  /** Texte aus dem Bericht für die anderen Ansichten (fehlt ohne Analyse). */
  erzaehlung: Erzaehlung | null;
}

/** Überschrift und Lesehilfe eines Teils (`kern::erzaehlung`). */
export interface Teil {
  ueberschrift: string;
  lesehilfe: string;
}

/**
 * Aus der Erzählung des Berichts (`kern::erzaehlung`) nur, was die Ansichten neben dem Bericht
 * brauchen; den Bericht selbst liefert der Kern fertig (`Grafiken.bericht`).
 */
export interface Erzaehlung {
  wortwolke: Teil | null;
  /** Fehlt, wenn keine Textstelle ein Datum hat. */
  quellen: Teil & { karten: QuellenKarte[] };
}

/** Aus welcher Zeit die Quellen stammen (`kern::zeit::Quellenzeit`). */
export interface Quellenzeit {
  /** „14.–18. Mai 2026“, „1863–2024“ */
  kurz: string;
  /** „4 Tage“, „161 Jahre“ */
  dauer: string | null;
  quellenOhne: number;
}

/** Art einer Quelle als Symbol (`kern::grafik::Symbol`). */
export type QuellenSymbol = "webseite" | "dokument" | "tabelle" | "bild" | "audio" | "video" | "text";

/** Eine Quelle, wie Bericht und Quellenansicht sie zeigen (`kern::erzaehlung::QuellenKarte`). */
export interface QuellenKarte {
  id: string;
  symbol: QuellenSymbol;
  art: string;
  titel: string;
  herkunft: string | null;
  adresse: string | null;
  /** „15. Mai 2026“, bei Tabellen die Spanne der Zeilen. */
  datum: string | null;
  /** „veröffentlicht“, „von Hand datiert“, „Datum der Zeilen“ */
  datumArt: string | null;
  angaben: string[];
  textstellen: number;
  zusammenfassung: string;
  verteilung: { klasse: Klasse; bezeichnung: string; anzahl: number }[];
  hinweise: string[];
}

/** Eine Analyse in der Seitenleiste (ohne Texte und Ergebnis). */
export interface ProjektKurz {
  id: string;
  name: string;
  geaendert: string;
  quellen: number;
  analysiert: boolean;
}

/** Ein Projekt der Seitenleiste: ein Ordner für Analysen (`src-tauri/src/ablage.rs`). */
export interface Ordner {
  id: string;
  name: string;
  angelegt: string;
  /** Kennungen der Analysen darin. */
  analysen: string[];
}

export interface SeitenleisteDaten {
  ordner: Ordner[];
  /** Alle Analysen, neueste zuerst. */
  analysen: ProjektKurz[];
}

// Tabellen (`einlesen/src/tabelle.rs`).

export type Spaltenart = "text" | "datum" | "zahl" | "leer";

export interface Spalte {
  name: string;
  art: Spaltenart;
  gefuellt: number;
  verschiedene: number;
  mittlereLaenge: number;
}

export interface Zuordnung {
  text: number;
  datum: number | null;
  gruppe: number | null;
}

export interface Vorschau {
  format: string;
  blaetter: string[];
  blatt: string | null;
  spalten: Spalte[];
  zeilen: number;
  beispiele: string[][];
  vorschlag: Zuordnung | null;
}

/** Eine Tabelle, deren Spalten noch zu wählen sind (Datei oder aus dem Netz geholt). */
export interface OffeneTabelle {
  /** Laufende Nummer in der Warteschlange. */
  nr: number;
  /** Das Projekt, in das die Tabelle gehört. */
  projektId: string;
  pfad: string;
  name: string;
  /** Gesetzt, wenn die Tabelle aus dem Netz stammt. */
  adresse?: string;
}

/** Ein Absatz einer Webseite im Lesemodus. */
export interface Absatz {
  text: string;
  /** Warum die App den Absatz ausblendet („Werbung“, „Verweis auf andere Artikel“ …), sonst null. */
  grund: string | null;
  ausgeblendet: boolean;
  ueberschrift: boolean;
}

/** Eine geholte Webseite im Lesemodus, bevor sie übernommen wird. */
export interface Leseseite {
  /** Die Seite im Eingang des Projekts. */
  pfad: string;
  adresse: string;
  zeichensatz: string | null;
  titel: string;
  datum: string | null;
  absaetze: Absatz[];
  hinweise: string[];
}

/** Antwort auf „Holen“: eine neue Quelle, eine geholte Tabelle oder eine Webseite im Lesemodus. */
export type Abgerufen = { projekt: Projekt } | { tabelle: Omit<OffeneTabelle, "nr" | "projektId"> } | { lesemodus: Leseseite };

/** Ein Baustein anderer Urheber, der in die App eingebaut ist (`werkzeuge/hinweise/hinweise.mjs`). */
export interface Baustein {
  art: "C/C++" | "Daten" | "Rust" | "JavaScript";
  name: string;
  version: string;
  /** SPDX-Ausdruck oder Name der Lizenz. */
  lizenz: string;
  /** Wo der Quelltext dieser Fassung liegt. */
  quelle: string;
  /** Nummern in `Drittanbieter.texte`. */
  texte: number[];
  /** Die Quelle bringt keine Lizenzdatei mit; der Text ist der Standardtext der Lizenz. */
  ersatz: boolean;
}

export interface Drittanbieter {
  bausteine: Baustein[];
  /** Lizenztexte, jeder nur einmal. */
  texte: string[];
}

// Training (`kern/src/stimmungscheck.rs`).

/** Entscheiden: strittige Stelle; Prüfen: blinder Abgleich; Lernen: Übungskarte nach den Regeln der App. */
export type KartenArt = "entscheiden" | "pruefen" | "lernen";

export interface Karte {
  art: KartenArt;
  projektId?: string | null;
  projektName?: string | null;
  quelle?: string | null;
  text: string;
  davor?: string | null;
  danach?: string | null;
  lernkarte?: string | null;
}

export interface Aufloesung {
  art: KartenArt;
  /** Deine Antwort; leer bei „Weiß nicht“. */
  du: Klasse | null;
  /** Was die App sagt; leer, wo die Stelle strittig bleibt. */
  app: Klasse | null;
  von: "verfahren" | "beispiele" | "regeln" | null;
  belege: Beleg[];
  /** Gleich wie die App; leer, wo es nichts zu vergleichen gibt. */
  gleich: boolean | null;
  erklaerung: string;
}

export interface Spielstufe {
  nr: number;
  name: string;
  /** Ab so vielen Karten. */
  ab: number;
  /** Ab so vielen Karten gilt die nächste Stufe; leer auf der höchsten. */
  naechste: number | null;
}

export interface Spielfortschritt {
  heute: number;
  tagesziel: number;
  serie: number;
  gesamt: number;
  stufe: Spielstufe;
}

export interface Nachrechnen {
  id: string;
  name: string;
  stellen: number;
}

export interface CheckUebersicht extends Spielfortschritt {
  /** Strittige Stellen, die noch auf dich warten. */
  offen: number;
  lernkartenRichtig: number;
  lernkartenAlle: number;
  /** Gesammelte Beispiele (deine Bewertungen). */
  beispiele: number;
  minBeispiele: number;
  /** Übereinstimmung deiner blinden Bewertungen mit dem Verfahren. */
  uebereinstimmung: Uebereinstimmung | null;
  /** … mit den Urteilen nach deinen Beispielen. */
  mitBeispielen: Uebereinstimmung | null;
  nachrechnen: Nachrechnen[];
}

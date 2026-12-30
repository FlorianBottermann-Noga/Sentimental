// Typisierte Aufrufe der Rust-Befehle (`src-tauri/src/lib.rs`).
import { invoke } from "@tauri-apps/api/core";
import type { AbschriftStand, Abgerufen, AnalyseLage, Aufloesung, CheckUebersicht, Grafiken, Karte, Klasse, ModellStand, Ordner, Projekt, PruefStand, Quellenzeit, SeitenleisteDaten, Spielfortschritt, Vorschau, Zuordnung } from "./typen";

/** Formate zum Speichern: Bericht als PDF, HTML oder Markdown, Kurzfassung als JPEG, Ergebnis je Quelle oder Tabellenzeile als CSV. */
export type Exportformat = "pdf" | "html" | "jpeg" | "markdown" | "csv";

export const api = {
  programm: () => invoke<string>("programm"),
  /** Lizenzhinweise der eingebauten Bausteine als JSON (siehe `Drittanbieter`). */
  drittanbieter: () => invoke<string>("drittanbieter"),
  /** Projekte (Ordner) und Analysen für die Seitenleiste. */
  seitenleiste: () => invoke<SeitenleisteDaten>("seitenleiste"),
  /** Legt eine Analyse an, auf Wunsch gleich in einem Projekt. */
  projektAnlegen: (name: string, ordner: string | null = null) => invoke<Projekt>("projekt_anlegen", { name, ordner }),
  projektFrage: (id: string, frage: string) => invoke<Projekt>("projekt_frage", { id, frage }),
  ordnerAnlegen: (name: string) => invoke<Ordner>("ordner_anlegen", { name }),
  ordnerUmbenennen: (id: string, name: string) => invoke<void>("ordner_umbenennen", { id, name }),
  /** Löscht nur das Projekt, die Analysen darin bleiben. */
  ordnerLoeschen: (id: string) => invoke<void>("ordner_loeschen", { id }),
  /** Legt eine Analyse in ein Projekt oder nimmt sie heraus (`null`). */
  verschieben: (id: string, ordner: string | null) => invoke<void>("verschieben", { id, ordner }),
  projektLaden: (id: string) => invoke<Projekt>("projekt_laden", { id }),
  projektUmbenennen: (id: string, name: string) => invoke<Projekt>("projekt_umbenennen", { id, name }),
  projektLoeschen: (id: string) => invoke<void>("projekt_loeschen", { id }),
  /** `datum`: von wann der Text stammt, wie eingetippt („14.5.2026“, „Mai 2026“, „1863“). */
  quelleText: (id: string, titel: string, text: string, datum: string | null) => invoke<Projekt>("quelle_text", { id, titel, text, datum }),
  /** Gibt an, von wann eine Quelle stammt; leer entfernt die Angabe. */
  quelleDatum: (projektId: string, quelleId: string, eingabe: string) => invoke<Projekt>("quelle_datum_setzen", { projektId, quelleId, eingabe }),
  /** Setzt den Stichtag; beides leer entfernt ihn. */
  stichtag: (projektId: string, name: string, datum: string) => invoke<Projekt>("stichtag_setzen", { projektId, name, datum }),
  /** Aus welcher Zeit die Quellen stammen; `null`, solange keine ein Datum hat. */
  quellenzeit: (id: string) => invoke<Quellenzeit | null>("quellenzeit", { id }),
  quellenDateien: (id: string, pfade: string[]) => invoke<[Projekt, string[]]>("quellen_dateien", { id, pfade }),
  einlesenAbbrechen: () => invoke<void>("einlesen_abbrechen"),
  quelleAdresse: (id: string, adresse: string) => invoke<Abgerufen>("quelle_adresse", { id, adresse }),
  /** Übernimmt eine Webseite aus dem Lesemodus ohne die ausgeblendeten Absätze (Nummern ab 0). */
  quelleLesemodus: (id: string, pfad: string, adresse: string, zeichensatz: string | null, ausgeblendet: number[]) =>
    invoke<Projekt>("quelle_lesemodus", { id, pfad, adresse, zeichensatz, ausgeblendet }),
  tabelleVorschau: (pfad: string, blatt: string | null) => invoke<Vorschau>("tabelle_vorschau", { pfad, blatt }),
  quelleTabelle: (id: string, pfad: string, blatt: string | null, zuordnung: Zuordnung, adresse: string | null) =>
    invoke<Projekt>("quelle_tabelle", { id, pfad, blatt, zuordnung, adresse }),
  eingangVerwerfen: (id: string, pfad: string) => invoke<void>("eingang_verwerfen", { id, pfad }),
  quelleEntfernen: (id: string, quelleId: string) => invoke<Projekt>("quelle_entfernen", { id, quelleId }),
  analysieren: (id: string) => invoke<Projekt>("analysieren", { id }),
  /** Schreibt nur die Zusammenfassung der Quellen (für Berichte, denen sie fehlt). */
  zusammenfassen: (id: string) => invoke<Projekt>("zusammenfassen", { id }),
  analyseAbbrechen: () => invoke<void>("analyse_abbrechen"),
  analyseLage: () => invoke<AnalyseLage>("analyse_lage"),
  sprachmodellStand: () => invoke<ModellStand>("sprachmodell_stand"),
  modellLaden: (kennung: string) => invoke<ModellStand>("modell_laden", { kennung }),
  modellLadenAbbrechen: () => invoke<void>("modell_laden_abbrechen"),
  modellVerwerfen: (kennung: string) => invoke<ModellStand>("modell_verwerfen", { kennung }),
  modellAktivieren: (kennung: string) => invoke<ModellStand>("modell_aktivieren", { kennung }),
  modellLoeschen: (kennung: string) => invoke<ModellStand>("modell_loeschen", { kennung }),
  modellAktualisieren: (kennung: string) => invoke<{ ergebnis: "aktuell" | "aktualisiert" | "nichtMehrAngeboten"; stand: ModellStand }>("modell_aktualisieren", { kennung }),
  modellEinbinden: (pfad: string) => invoke<{ meldung: string; stand: ModellStand }>("modell_einbinden", { pfad }),
  abschriftStand: () => invoke<AbschriftStand>("abschrift_stand"),
  abschriftLaden: (kennung: string) => invoke<AbschriftStand>("abschrift_laden", { kennung }),
  abschriftLadenAbbrechen: () => invoke<void>("abschrift_laden_abbrechen"),
  abschriftLoeschen: (kennung: string) => invoke<AbschriftStand>("abschrift_loeschen", { kennung }),
  abschriftWaehlen: (kennung: string) => invoke<AbschriftStand>("abschrift_waehlen", { kennung }),
  pruefungStand: (id: string) => invoke<PruefStand>("pruefung_stand", { id }),
  checkUebersicht: () => invoke<CheckUebersicht>("stimmungscheck_uebersicht"),
  /** Eine Runde Karten, mit `nur` nur aus dieser Analyse. */
  checkRunde: (nur: string | null) => invoke<Karte[]>("stimmungscheck_runde", { nur }),
  /** Deine Antwort (`null`: „Weiß nicht“); bei Stellen aus Analysen kommt die geänderte Analyse mit. */
  checkAntworten: (karte: Karte, klasse: Klasse | null) => invoke<[Aufloesung, Projekt | null, Spielfortschritt]>("stimmungscheck_antworten", { karte, klasse }),
  checkZuruecknehmen: (karte: Karte) => invoke<[Projekt | null, Spielfortschritt]>("stimmungscheck_zuruecknehmen", { karte }),
  /** Rechnet strittige Stellen mit deinen Beispielen nach (Sorgfaltsmodus). */
  beispieleNachrechnen: (id: string) => invoke<Projekt>("beispiele_nachrechnen", { id }),
  berichtSpeichern: (id: string, format: Exportformat, pfad: string) => invoke<void>("bericht_speichern", { id, format, pfad }),
  /** Bericht und Wortwolke zur Analyse. */
  grafiken: (id: string) => invoke<Grafiken>("grafiken", { id }),
  /** Speichert Teaserbild und Diagramme als PNG in einen neuen Ordner `name` in `ordner`; gibt ihn und die Zahl der Bilder zurück. */
  bilderSpeichern: (id: string, ordner: string, name: string) => invoke<[string, number]>("bilder_speichern", { id, ordner, name }),
};

/** Fehlertext aus einem abgelehnten Aufruf. */
export function fehlertext(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : "Unbekannter Fehler.";
}

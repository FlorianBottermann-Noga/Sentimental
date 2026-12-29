// Farben, Namen und Zahlenformate, gleich wie im Bericht (`kern/src/bericht.rs`).
import type { Abschnitt, Analyse, AnalyseSchritt, Beleg, Gegenstand, Klasse, Projekt, Quelle, QuellenSymbol } from "./typen";

/** Reihenfolge in Balken, Legenden und Tabellen: von positiv über die Mitte nach negativ (wie im Bericht). */
export const KLASSEN_BEWERTBAR: Klasse[] = ["positiv", "neutral", "gemischt", "negativ"];

/** Dieselbe Reihenfolge, „nicht beurteilbar“ am Ende. */
export const KLASSEN_ALLE: Klasse[] = [...KLASSEN_BEWERTBAR, "nicht_beurteilbar"];

/** Feste Farbe je Bewertung (nie nach Rang). Neutral ist die graue Mitte. */
export const FARBE: Record<Klasse, string> = {
  positiv: "var(--positiv)",
  neutral: "var(--neutral)",
  negativ: "var(--negativ)",
  gemischt: "var(--gemischt)",
  nicht_beurteilbar: "var(--nicht)",
};

/** Namen der Klassen in allen Ansichten, im Satz und in Legenden. */
export const NAME: Record<Klasse, string> = {
  positiv: "Lob",
  neutral: "neutral",
  negativ: "Kritik",
  gemischt: "gemischt",
  nicht_beurteilbar: "nicht einordenbar",
};

/** Prozent mit geschütztem Leerzeichen, damit „38 %“ nicht umbricht. */
export const prozent = (x: number) => `${Math.round(x * 100)}\u00a0%`;

/** Eine geschätzte Dauer in Worten, gerundet: „etwa 2 Stunden 10 Minuten“, „etwa 40 Minuten“. */
export function dauer(sekunden: number): string {
  const min = Math.round(sekunden / 60);
  if (min < 1) return "weniger als eine Minute";
  if (min < 60) return `etwa ${min}\u00a0${min === 1 ? "Minute" : "Minuten"}`;
  // Ab einer Stunde auf 10 Minuten gerundet: genauer ist keine Schätzung.
  const gerundet = Math.round(min / 10) * 10;
  const h = Math.floor(gerundet / 60);
  const m = gerundet % 60;
  const stunden = `${h}\u00a0${h === 1 ? "Stunde" : "Stunden"}`;
  return m ? `etwa ${stunden} ${m}\u00a0Minuten` : `etwa ${stunden}`;
}

/**
 * Schreibt den Stand der Analyse zwischen zwei Meldungen fort: Beim Nachdenken kommen mehrere
 * Antworten erst nach vielen Minuten zugleich, Restzeit und Balken sollen dabei nicht stehen
 * bleiben. Höchstens um die geschätzte Dauer dieses Schritts, denn der nächste hat nicht begonnen.
 */
export function fortschreiben(s: AnalyseSchritt, vergangen: number): AnalyseSchritt {
  if (s.laedt || !s.restSekunden || !s.schrittSekunden) return s;
  const t = Math.min(Math.max(0, vergangen), s.schrittSekunden * 0.95);
  return { ...s, restSekunden: s.restSekunden - t, anteil: s.anteil + (1 - s.anteil) * (t / s.restSekunden) };
}

/** Saldo mit Vorzeichen und deutschem Komma; null hat keins. */
export function saldo(x: number | null): string {
  if (x === null) return "–";
  const betrag = Math.abs(x).toFixed(2).replace(".", ",");
  return betrag === "0,00" ? betrag : (x > 0 ? "+" : "−") + betrag;
}

// Intervalle wie in `kern/src/statistik.rs`: Grenzen werden nach außen gerundet, damit das
// gezeigte Intervall das berechnete nie verkleinert.
const Z95 = 1.959963984540054;
const unten = (x: number) => Math.floor(x * 100 + 1e-9);
const oben = (x: number) => Math.ceil(x * 100 - 1e-9);

/** 95-%-Intervall nach Wilson für k von n. */
function wilson(k: number, n: number): [number, number] {
  if (n === 0) return [0, 1];
  const p = k / n;
  const z2 = Z95 * Z95;
  const nenner = 1 + z2 / n;
  const mitte = (p + z2 / (2 * n)) / nenner;
  const halb = (Z95 * Math.sqrt((p * (1 - p)) / n + z2 / (4 * n * n))) / nenner;
  return [Math.max(0, mitte - halb), Math.min(1, mitte + halb)];
}

/** 95-%-Intervall des Saldos (positiv minus negativ) nach MOVER, wie `saldo_intervall` im Kern. */
export function saldoIntervall(pos: number, neg: number, n: number): [number, number] {
  if (n === 0) return [-1, 1];
  const [p1, p2] = [pos / n, neg / n];
  const [[l1, u1], [l2, u2]] = [wilson(pos, n), wilson(neg, n)];
  const nenner = (1 - p1) * (1 - p2);
  const r = nenner > 0 ? -Math.sqrt((p1 * p2) / nenner) : -1;
  const d = p1 - p2;
  const u = d - Math.sqrt(Math.max(0, (p1 - l1) ** 2 + (u2 - p2) ** 2 - 2 * r * (p1 - l1) * (u2 - p2)));
  const o = d + Math.sqrt(Math.max(0, (u1 - p1) ** 2 + (p2 - l2) ** 2 - 2 * r * (u1 - p1) * (p2 - l2)));
  return [Math.max(-1, u), Math.min(1, o)];
}

/** „+0,25 (−0,05 bis +0,52)“: Saldo mit 95-%-Intervall, wie im Bericht. */
export function saldoMitIntervall(pos: number, neg: number, n: number): string {
  if (n === 0) return "nicht bestimmbar";
  const [u, o] = saldoIntervall(pos, neg, n);
  return `${saldo((pos - neg) / n)} (${saldo(unten(u) / 100)} bis ${saldo(oben(o) / 100)})`;
}

/** Saldo eines Gegenstands mit Intervall (über alle Abschnitte, in denen er bewertet wird). */
export const saldoGegenstand = (g: Gegenstand) => saldoMitIntervall(g.positiv, g.negativ, g.positiv + g.neutral + g.negativ + g.gemischt);

/** „38–52 %“, nach außen gerundet; im Satz und in Tabellen in Klammern: „(38–52 %)“. */
export const intervall = (u: number, o: number) => `${unten(u)}–${oben(o)}\u00a0%`;

export const zahl = (n: number) => n.toLocaleString("de-DE");

/** Anzahl mit passendem Wort: „1 Zeile“, „1.200 Zeilen“. */
export const mehrzahl = (n: number, eins: string, viele: string) => `${zahl(n)} ${n === 1 ? eins : viele}`;

/** Dateigröße, etwa „2,5 GB“. */
export function groesse(bytes: number): string {
  if (bytes >= 1e9) return `${(bytes / 1e9).toLocaleString("de-DE", { maximumFractionDigits: 1 })}\u00a0GB`;
  return `${Math.max(1, Math.round(bytes / 1e6)).toLocaleString("de-DE")}\u00a0MB`;
}

type Verfahrensname = { kennung: string; name: string };
/** Der Sorgfaltsmodus, ob als aktives Verfahren („sorgfalt“) oder in einer Analyse („sorgfalt:…“). */
export const istSorgfalt = (v: { kennung: string }) => /^sorgfalt(:|$)/.test(v.kennung);
const kurzname = (v: Verfahrensname) => v.name.replace(/ \(lokales Sprachmodell\)$/, "");

/** Name eines Verfahrens nach „mit“: „mit dem Sorgfaltsmodus“, „mit Qwen3 4B“. Analysen aus 0.6 können noch vom eigenen Modell stammen. */
export function imSatz(v: Verfahrensname): string {
  if (istSorgfalt(v)) return "dem Sorgfaltsmodus";
  return v.kennung.startsWith("eigenes-modell:") ? "eigenem Modell" : kurzname(v);
}

export const datum = (iso: string) =>
  new Date(iso).toLocaleDateString("de-DE", { day: "2-digit", month: "2-digit", year: "numeric" });

const MONATE = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/** Ein gespeichertes Datum ausgeschrieben, so genau wie bekannt: „14. Mai 2026“, „Mai 2026“, „1863“ (wie `Datum::lang` im Kern). */
export function datumLang(iso: string): string {
  const [jahr, monat, tag] = iso.split("-").map(Number);
  return [tag ? `${tag}.` : "", monat ? MONATE[monat - 1] : "", String(jahr)].filter(Boolean).join(" ");
}

/** Art und Format einer Quelle, wie der Bericht sie nennt (`kern::bericht::format_name`). */
export function quellenArt(q: Quelle): string {
  if (q.format) return q.format === "html" && q.art === "adresse" ? "Webseite" : (FORMATNAME[q.format] ?? q.format.toUpperCase());
  return q.art === "adresse" ? "Webseite" : q.art === "eingabe" ? "Eingefügter Text" : "Datei";
}

const FORMATNAME: Record<string, string> = {
  pdf: "PDF",
  docx: "Word (DOCX)",
  odt: "OpenDocument (ODT)",
  html: "HTML-Datei",
  md: "Markdown",
  txt: "Text",
  csv: "CSV-Tabelle",
  xlsx: "Excel-Tabelle",
  xls: "Excel-Tabelle",
  ods: "OpenDocument-Tabelle (ODS)",
  png: "Bild (PNG)",
  jpg: "Bild (JPEG)",
  webp: "Bild (WebP)",
  tif: "Bild (TIFF)",
  gif: "Bild (GIF)",
  bmp: "Bild (BMP)",
  mp3: "Audio (MP3)",
  wav: "Audio (WAV)",
  m4a: "Audio (M4A)",
  aac: "Audio (AAC)",
  ogg: "Audio (Ogg)",
  flac: "Audio (FLAC)",
  aif: "Audio (AIFF)",
  mp4: "Video (MP4)",
  mov: "Video (MOV)",
  mkv: "Video (MKV)",
  webm: "Video (WebM)",
};

/** Symbol der Art einer Quelle (`kern::erzaehlung::symbol`). */
export function quellenSymbol(q: Quelle): QuellenSymbol {
  if (q.tabelle) return "tabelle";
  const f = q.format;
  if (f === null) return q.art === "adresse" ? "webseite" : q.art === "eingabe" ? "text" : "dokument";
  if (["csv", "xlsx", "xls", "ods"].includes(f)) return "tabelle";
  if (["png", "jpg", "webp", "tif", "gif", "bmp"].includes(f)) return "bild";
  if (["mp3", "wav", "m4a", "aac", "ogg", "flac", "aif"].includes(f)) return "audio";
  if (["mp4", "mov", "mkv", "webm"].includes(f)) return "video";
  if (f === "html" && q.art === "adresse") return "webseite";
  return "dokument";
}

/** Endungen von Tabellen: Sie gehen erst in die Spaltenwahl. */
export const TABELLENENDUNGEN = ["csv", "tsv", "xlsx", "xlsm", "xls", "ods"];

/** Endungen von Bildern: Ihr Text kommt aus der Texterkennung. */
export const BILDENDUNGEN = ["png", "jpg", "jpeg", "jfif", "webp", "tif", "tiff", "gif", "bmp"];

/** Endungen von Audio und Video: Ihr Text kommt aus der Abschrift. */
export const MEDIENENDUNGEN = ["mp3", "wav", "m4a", "aac", "ogg", "oga", "flac", "aif", "aiff", "mp4", "m4v", "mov", "mkv", "webm"];

/** Endungen von Dokumenten mit Text. */
export const DOKUMENTENDUNGEN = ["pdf", "docx", "odt", "html", "htm", "txt", "md", "markdown", "text"];

/** Wählbare Dateiendungen im Dialog „Dateien“. */
export const DATEIENDUNGEN = [...DOKUMENTENDUNGEN, ...TABELLENENDUNGEN, ...BILDENDUNGEN, ...MEDIENENDUNGEN];

/** Endung eines Pfads, klein. */
const endung = (pfad: string) => (dateiname(pfad).includes(".") ? (dateiname(pfad).split(".").pop()?.toLowerCase() ?? "") : "");

/** Ist der Pfad Audio oder Video (nach Endung)? */
export const istMedien = (pfad: string) => MEDIENENDUNGEN.includes(endung(pfad));

/** Sekunden als „1:05“ oder „1:02:03“ (wie im Bericht). */
export function zeitangabe(sekunden: number): string {
  const s = Math.max(0, Math.round(sekunden));
  const mm = String(Math.floor(s / 60) % 60).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return s >= 3600 ? `${Math.floor(s / 3600)}:${mm}:${ss}` : `${Math.floor(s / 60)}:${ss}`;
}

/** Ist der Pfad eine Tabelle (nach Endung)? */
export function istTabelle(pfad: string): boolean {
  return TABELLENENDUNGEN.includes(endung(pfad));
}

/** Dateiname aus einem Pfad (Windows und Linux). */
export const dateiname = (pfad: string) => pfad.split(/[\\/]/).pop() ?? pfad;

/** „45 % (38–52 %)“ wie im Bericht, Grenzen nach außen gerundet. */
export const mitIntervall = (a: { anteil: number; unten: number; oben: number }) => `${prozent(a.anteil)} (${intervall(a.unten, a.oben)})`;

/** Server einer Adresse für die Anzeige („example.org“). */
export function server(adresse: string | null): string {
  if (!adresse) return "";
  try {
    return new URL(adresse).host;
  } catch {
    return adresse;
  }
}

/** Analyse passt noch zu den Quellen (gleiche Prüfsummen in gleicher Reihenfolge)? */
export function analyseAktuell(p: Projekt): boolean {
  const a: Analyse | null = p.analyse;
  if (!a || a.pruefsummen.length !== p.quellen.length) return false;
  return a.pruefsummen.every(([id, sha], i) => p.quellen[i].id === id && p.quellen[i].sha256 === sha);
}

/** Sind sich die Modelle des Sorgfaltsmodus hier uneinig geblieben, und hat noch niemand entschieden? */
export const istStrittig = (a: Abschnitt) => a.klasse === "nicht_beurteilbar" && !a.entscheid && a.hinweise.some((h) => h.startsWith("Strittig"));

export type Stueck = { text: string; beleg: Beleg | null };

/** Zerlegt einen Text in Stücke mit und ohne Beleg (`von`/`bis` zählen UTF-16 wie JavaScript). */
export function stuecke(text: string, belege: Beleg[]): Stueck[] {
  const aus: Stueck[] = [];
  let pos = 0;
  for (const b of [...belege].sort((x, y) => x.von - y.von)) {
    if (b.von < pos || b.bis > text.length) continue;
    if (b.von > pos) aus.push({ text: text.slice(pos, b.von), beleg: null });
    aus.push({ text: text.slice(b.von, b.bis), beleg: b });
    pos = b.bis;
  }
  if (pos < text.length) aus.push({ text: text.slice(pos), beleg: null });
  return aus;
}

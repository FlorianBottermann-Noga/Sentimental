// Zerlegt das Handbuch (`docs/HANDBUCH.md`) in einfache Blöcke, damit die Hilfe es als Text
// anzeigt, ohne HTML aus einer Datei einzusetzen. Verstanden werden nur die Mittel, die das
// Handbuch nutzt: Überschriften (#, ##, ###), Absätze, Listen (- und 1.), **fett** und `Code`.

export type Stueck = { text: string; fett?: boolean; code?: boolean };

export type Block =
  | { art: "titel"; ebene: 1 | 2 | 3; text: string }
  | { art: "absatz"; stuecke: Stueck[] }
  | { art: "liste"; nummeriert: boolean; punkte: Stueck[][] };

/** Eine Zeile in fette, Code- und normale Stücke. */
export function stuecke(zeile: string): Stueck[] {
  const aus: Stueck[] = [];
  let pos = 0;
  for (const m of zeile.matchAll(/\*\*(.+?)\*\*|`([^`]+)`/g)) {
    const i = m.index ?? 0;
    if (i > pos) aus.push({ text: zeile.slice(pos, i) });
    aus.push(m[1] !== undefined ? { text: m[1], fett: true } : { text: m[2], code: true });
    pos = i + m[0].length;
  }
  if (pos < zeile.length) aus.push({ text: zeile.slice(pos) });
  return aus;
}

export function bloecke(text: string): Block[] {
  const aus: Block[] = [];
  const offen: { absatz: string[]; liste: { nummeriert: boolean; punkte: string[] } | null } = { absatz: [], liste: null };
  const abschliessen = () => {
    if (offen.absatz.length) aus.push({ art: "absatz", stuecke: stuecke(offen.absatz.join(" ")) });
    if (offen.liste) aus.push({ art: "liste", nummeriert: offen.liste.nummeriert, punkte: offen.liste.punkte.map(stuecke) });
    offen.absatz = [];
    offen.liste = null;
  };
  for (const roh of text.split(/\r?\n/)) {
    const zeile = roh.trim();
    const titel = /^(#{1,3})\s+(.+)$/.exec(zeile);
    const punkt = /^(?:[-*]|(\d+)\.)\s+(.+)$/.exec(zeile);
    if (!zeile) {
      abschliessen();
    } else if (titel) {
      abschliessen();
      aus.push({ art: "titel", ebene: titel[1].length as 1 | 2 | 3, text: titel[2] });
    } else if (punkt) {
      const nummeriert = punkt[1] !== undefined;
      if (offen.absatz.length || (offen.liste && offen.liste.nummeriert !== nummeriert)) abschliessen();
      offen.liste ??= { nummeriert, punkte: [] };
      offen.liste.punkte.push(punkt[2]);
    } else if (offen.liste && /^\s/.test(roh)) {
      // Eingerückte Zeile: gehört zum letzten Punkt.
      offen.liste.punkte[offen.liste.punkte.length - 1] += ` ${zeile}`;
    } else {
      if (offen.liste) abschliessen();
      offen.absatz.push(zeile);
    }
  }
  abschliessen();
  return aus;
}

// Typen für vite.config.ts.
export interface Baustein {
  art: "C/C++" | "Daten" | "Rust" | "JavaScript";
  name: string;
  version: string;
  lizenz: string;
  quelle: string;
  texte: number[];
  ersatz: boolean;
}
export function hinweiseErzeugen(eingabe: { module: string[] }): { bausteine: Baustein[]; texte: string[] };

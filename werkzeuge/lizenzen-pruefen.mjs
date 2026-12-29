// Prüft die Lizenzen aller npm-Pakete aus package-lock.json.
// Erlaubt sind nur Lizenzen, die jede Nutzung erlauben, auch eine kommerzielle, und kein Copyleft
// verlangen (GPL verträgt sich nicht mit der nichtkommerziellen Lizenz der App, siehe LIZENZ.md).
// Aufruf: npm run lizenzen
import { readFileSync } from "node:fs";

/** Freizügige Lizenzen, erlaubt für alles, was in die App eingebaut wird. */
const FREI = new Set(["MIT", "ISC", "BSD-2-Clause", "BSD-3-Clause", "Apache-2.0", "0BSD", "Unlicense", "CC0-1.0", "Zlib", "BlueOak-1.0.0"]);
/** Nur für Werkzeuge beim Bauen erlaubt (landen nicht in der App). MPL-2.0 gilt je Datei. */
const NUR_WERKZEUG = new Set(["MPL-2.0", "CC-BY-4.0", "Python-2.0"]);

/** Einfache SPDX-Ausdrücke: „A OR B“ reicht eine, „A AND B“ braucht alle. */
function erlaubt(ausdruck, erlaubte) {
  const s = ausdruck.replace(/[()]/g, " ").trim();
  if (/ OR /.test(s)) return s.split(/ OR /).some((t) => erlaubt(t, erlaubte));
  if (/ AND /.test(s)) return s.split(/ AND /).every((t) => erlaubt(t, erlaubte));
  return erlaubte.has(s.trim());
}

const lock = JSON.parse(readFileSync(new URL("../package-lock.json", import.meta.url), "utf8"));
const fehler = [];
let anzahl = 0;
for (const [pfad, paket] of Object.entries(lock.packages ?? {})) {
  if (!pfad) continue;
  anzahl++;
  const lizenz = paket.license;
  const name = pfad.replace(/^.*node_modules\//, "");
  if (typeof lizenz !== "string") {
    fehler.push(`${name}: keine Lizenzangabe`);
    continue;
  }
  const erlaubte = paket.dev ? new Set([...FREI, ...NUR_WERKZEUG]) : FREI;
  if (!erlaubt(lizenz, erlaubte)) fehler.push(`${name}${paket.dev ? " (Werkzeug)" : ""}: ${lizenz}`);
}

if (fehler.length) {
  console.error(`Nicht erlaubte Lizenzen (${fehler.length}):\n  ${fehler.join("\n  ")}`);
  process.exit(1);
}
console.log(`Lizenzen in Ordnung: ${anzahl} npm-Pakete geprüft.`);

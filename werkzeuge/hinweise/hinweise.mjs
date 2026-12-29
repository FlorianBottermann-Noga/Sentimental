// Sammelt die Lizenzhinweise aller Bausteine anderer Urheber, die in die App eingebaut werden:
//
// - Rust-Crates: normale Abhängigkeiten der drei Programme (App, Sprachmodell, Erkennung) für
//   Linux und Windows, ohne Werkzeuge, die nur beim Bauen laufen
// - npm-Pakete: genau die Module, die Vite ins Bundle der Oberfläche packt
// - C/C++-Bibliotheken und eingebaute Daten (Schriften, Modelle), die in keinem Crate-Wurzelordner
//   liegen, aus der Liste `ZUSATZ` unten
//
// Jeder Baustein bekommt die Lizenzdateien seiner Quelle. Fehlen sie, kommt der Standardtext der
// Lizenz aus `texte/` mit den Autoren als Inhabern; der Eintrag ist dann als Ersatz markiert.
// Fehlt auch das, bricht der Bau ab: Kein Baustein ohne Lizenztext.
//
// Vite ruft `hinweiseErzeugen` beim Bauen auf und legt das Ergebnis als `drittanbieter.json` ins
// Bundle (siehe vite.config.ts). Zum Prüfen von Hand: `npm run hinweise`.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const WURZEL = fileURLToPath(new URL("../..", import.meta.url));
const TEXTE = join(WURZEL, "werkzeuge", "hinweise", "texte");
const PROGRAMME = ["sentimental", "sentiment-sprachmodell", "sentiment-erkennung"];
const ZIELE = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"];
const LIZENZDATEI = /^(licen[cs]e|copying|notice|copyright|unlicense)([-_.].*)?$/i;
/** Lizenzen mit Standardtext in `texte/`, in der Reihenfolge, in der sie bei Wahl gelten. */
const VORLAGEN = ["MIT", "Apache-2.0", "BSD-3-Clause", "0BSD", "Unlicense", "MPL-2.0"];

/**
 * Bausteine ohne eigenes Crate oder npm-Paket. `crate` meint den Ordner des Crates, das die
 * Quellen mitbringt; `repo` Dateien in diesem Repository; `texte` Dateien aus `texte/`;
 * `vorlage` einen Standardtext mit `inhaber`.
 */
const ZUSATZ = [
  { art: "C/C++", name: "llama.cpp mit ggml", lizenz: "MIT", crate: "llama-cpp-sys-2", dateien: ["llama.cpp/LICENSE"], quelle: "https://github.com/ggml-org/llama.cpp" },
  { art: "C/C++", name: "cpp-httplib (in llama.cpp)", lizenz: "MIT", crate: "llama-cpp-sys-2", dateien: ["llama.cpp/vendor/cpp-httplib/LICENSE"], quelle: "https://github.com/yhirose/cpp-httplib" },
  {
    art: "C/C++",
    name: "JSON for Modern C++ (in llama.cpp)",
    lizenz: "MIT",
    crate: "llama-cpp-sys-2",
    vorlage: "MIT",
    inhaberAus: { datei: "llama.cpp/vendor/nlohmann/json.hpp", muster: /SPDX-FileCopyrightText: (.+)/ },
    quelle: "https://github.com/nlohmann/json",
  },
  { art: "C/C++", name: "subprocess.h (in llama.cpp)", lizenz: "Unlicense", vorlage: "Unlicense", quelle: "https://github.com/sheredom/subprocess.h" },
  { art: "C/C++", name: "xxHash (in llama.cpp)", lizenz: "BSD-2-Clause", crate: "llama-cpp-sys-2", dateien: ["llama.cpp/vendor/hash/xxhash/LICENSE"], quelle: "https://github.com/Cyan4973/xxHash" },
  { art: "C/C++", name: "SHA-256 von Igor Pavlov (in llama.cpp)", lizenz: "gemeinfrei", crate: "llama-cpp-sys-2", dateien: ["llama.cpp/vendor/hash/sha256/LICENSE"], quelle: "https://github.com/ggml-org/llama.cpp/tree/master/vendor/hash" },
  { art: "C/C++", name: "rotate-bits (in llama.cpp)", lizenz: "MIT", crate: "llama-cpp-sys-2", dateien: ["llama.cpp/vendor/hash/rotate-bits/LICENSE.md"], quelle: "https://github.com/jb55/rotate-bits.h" },
  {
    art: "C/C++",
    name: "SHA-1 von Steve Reid (in llama.cpp)",
    lizenz: "gemeinfrei",
    crate: "llama-cpp-sys-2",
    ausschnitt: { datei: "llama.cpp/vendor/hash/sha1/sha1.h", muster: /\/\*\s*(SHA-1 in C[\s\S]*?Public Domain)/ },
    quelle: "https://github.com/ggml-org/llama.cpp/tree/master/vendor/hash",
  },
  { art: "C/C++", name: "whisper.cpp mit ggml", lizenz: "MIT", crate: "whisper-rs-sys", dateien: ["whisper.cpp/LICENSE"], quelle: "https://github.com/ggml-org/whisper.cpp" },
  {
    art: "C/C++",
    name: "Tesseract OCR",
    lizenz: "Apache-2.0",
    vorlage: "Apache-2.0",
    versionAus: { crate: "tesseract-rs", datei: "build.rs", muster: /TESSERACT_VERSION: &str = "([^"]+)"/ },
    quelle: "https://github.com/tesseract-ocr/tesseract",
  },
  {
    art: "C/C++",
    name: "Leptonica",
    lizenz: "BSD-2-Clause",
    texte: ["leptonica.txt"],
    versionAus: { crate: "tesseract-rs", datei: "build.rs", muster: /LEPTONICA_VERSION: &str = "([^"]+)"/ },
    quelle: "https://github.com/DanBloomberg/leptonica",
  },
  { art: "C/C++", name: "Microsoft Edge WebView2 Loader (nur Windows)", lizenz: "BSD-3-Clause", texte: ["webview2.txt"], quelle: "https://www.nuget.org/packages/Microsoft.Web.WebView2" },
  { art: "Daten", name: "Tesseract-Modell Deutsch (tessdata_best)", lizenz: "Apache-2.0", repo: ["erkennung/daten/LIZENZ-tessdata.txt"], quelle: "https://github.com/tesseract-ocr/tessdata_best" },
  { art: "Daten", name: "Silero VAD 5.1.2", lizenz: "MIT", repo: ["erkennung/daten/LIZENZ-silero-vad.txt"], quelle: "https://huggingface.co/ggml-org/whisper-vad" },
  { art: "Daten", name: "Open Sans (Schrift)", lizenz: "OFL-1.1", repo: ["kern/schriften/LIZENZ-OpenSans.txt"], quelle: "https://github.com/googlefonts/opensans" },
];

const lesen = (pfad) => readFileSync(pfad, "utf8").replace(/\r\n/g, "\n").trim();

/** Lizenzdateien im Wurzelordner eines Pakets (und in `LICENSES/`), sortiert. */
function lizenzdateien(ordner, zusaetzlich) {
  const dateien = new Set();
  for (const name of readdirSync(ordner)) {
    const pfad = join(ordner, name);
    if (LIZENZDATEI.test(name) && statSync(pfad).isFile()) dateien.add(pfad);
    if (/^licenses$/i.test(name) && statSync(pfad).isDirectory())
      for (const n of readdirSync(pfad)) if (statSync(join(pfad, n)).isFile()) dateien.add(join(pfad, n));
  }
  if (zusaetzlich && existsSync(join(ordner, zusaetzlich))) dateien.add(join(ordner, zusaetzlich));
  return [...dateien].sort();
}

/** Standardtext einer Lizenz aus dem SPDX-Ausdruck, mit `inhaber` statt des Platzhalters. */
function vorlage(ausdruck, inhaber) {
  const teile = ausdruck.replace(/[()]/g, " ").split(/\s+(?:OR|AND|WITH)\s+|\s*\/\s*/).map((t) => t.trim());
  const wahl = VORLAGEN.find((v) => teile.includes(v));
  if (!wahl) return null;
  return lesen(join(TEXTE, `${wahl}.txt`)).replace("{inhaber}", inhaber);
}

const ohneMail = (name) => name.replace(/\s*<[^>]*>/g, "").trim();

/** Rust-Crates, die in eines der Programme eingebaut werden, für alle Zielplattformen. */
function rustPakete() {
  const pakete = new Map();
  for (const ziel of ZIELE) {
    const meta = JSON.parse(
      execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", ziel], {
        cwd: WURZEL,
        encoding: "utf8",
        maxBuffer: 1 << 28,
      }),
    );
    const nachId = new Map(meta.packages.map((p) => [p.id, p]));
    const knoten = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
    const offen = meta.packages.filter((p) => PROGRAMME.includes(p.name) && p.source === null).map((p) => p.id);
    if (offen.length !== PROGRAMME.length) throw new Error(`Programme nicht gefunden: ${PROGRAMME.join(", ")}`);
    const gesehen = new Set();
    while (offen.length) {
      const id = offen.pop();
      if (gesehen.has(id)) continue;
      gesehen.add(id);
      // Nur normale Abhängigkeiten: Build-Skripte und Tests landen nicht in der App.
      for (const d of knoten.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) offen.push(d.pkg);
    }
    for (const id of gesehen) {
      const p = nachId.get(id);
      if (p.source !== null) pakete.set(`${p.name}@${p.version}`, p);
    }
  }
  return pakete;
}

function rustBaustein(p) {
  const ordner = dirname(p.manifest_path);
  const dateien = lizenzdateien(ordner, p.license_file);
  const inhaber = p.authors?.length ? p.authors.map(ohneMail).join(", ") : `the ${p.name} authors`;
  const texte = dateien.map(lesen).filter(Boolean);
  const ersatz = texte.length === 0;
  if (ersatz) {
    const t = vorlage(p.license ?? "", inhaber);
    if (t) texte.push(t);
  }
  return {
    art: "Rust",
    name: p.name,
    version: p.version,
    lizenz: p.license ?? "unbekannt",
    quelle: `https://crates.io/crates/${p.name}/${p.version}`,
    texte,
    ersatz,
  };
}

/** npm-Pakete aus den Modulpfaden des Bundles. */
function npmBausteine(module) {
  const ordner = new Set();
  for (const roh of module) {
    const id = roh.replace(/\\/g, "/").split("?")[0];
    if (id.startsWith("\0")) continue;
    const i = id.lastIndexOf("/node_modules/");
    if (i < 0) continue;
    const rest = id.slice(i + "/node_modules/".length).split("/");
    const name = rest[0].startsWith("@") ? `${rest[0]}/${rest[1]}` : rest[0];
    ordner.add(id.slice(0, i) + "/node_modules/" + name);
  }
  return [...ordner].map((o) => {
    const paket = JSON.parse(readFileSync(join(o, "package.json"), "utf8"));
    const autor = typeof paket.author === "string" ? paket.author : paket.author?.name;
    const texte = lizenzdateien(o).map(lesen).filter(Boolean);
    const ersatz = texte.length === 0;
    if (ersatz) {
      const t = vorlage(paket.license ?? "", autor ? ohneMail(autor) : `the ${paket.name} authors`);
      if (t) texte.push(t);
    }
    return {
      art: "JavaScript",
      name: paket.name,
      version: paket.version,
      lizenz: paket.license ?? "unbekannt",
      quelle: `https://www.npmjs.com/package/${paket.name}/v/${paket.version}`,
      texte,
      ersatz,
    };
  });
}

function zusatzBausteine(rust) {
  const crateOrdner = (name) => {
    const treffer = [...rust.values()].filter((p) => p.name === name);
    if (treffer.length !== 1) throw new Error(`Crate ${name} nicht eindeutig im Abhängigkeitsbaum (${treffer.length}).`);
    return { ordner: dirname(treffer[0].manifest_path), version: treffer[0].version };
  };
  return ZUSATZ.map((z) => {
    const texte = [];
    let version = "";
    if (z.crate) version = `aus ${z.crate} ${crateOrdner(z.crate).version}`;
    if (z.versionAus) {
      const { ordner } = crateOrdner(z.versionAus.crate);
      const m = z.versionAus.muster.exec(readFileSync(join(ordner, z.versionAus.datei), "utf8"));
      if (!m) throw new Error(`Version von ${z.name} nicht gefunden.`);
      version = m[1];
    }
    for (const d of z.dateien ?? []) texte.push(lesen(join(crateOrdner(z.crate).ordner, d)));
    for (const d of z.repo ?? []) texte.push(lesen(join(WURZEL, d)));
    for (const d of z.texte ?? []) texte.push(lesen(join(TEXTE, d)));
    if (z.ausschnitt) {
      const m = z.ausschnitt.muster.exec(readFileSync(join(crateOrdner(z.crate).ordner, z.ausschnitt.datei), "utf8"));
      if (!m) throw new Error(`Lizenzangabe von ${z.name} nicht gefunden.`);
      texte.push(m[1].replace(/\r?\n\s*/g, "\n").trim());
    }
    if (z.vorlage) {
      let inhaber = "";
      if (z.inhaberAus) {
        const m = z.inhaberAus.muster.exec(readFileSync(join(crateOrdner(z.crate).ordner, z.inhaberAus.datei), "utf8"));
        if (!m) throw new Error(`Inhaber von ${z.name} nicht gefunden.`);
        inhaber = m[1].trim();
      }
      texte.push(vorlage(z.vorlage, inhaber));
    }
    return { art: z.art, name: z.name, version, lizenz: z.lizenz, quelle: z.quelle, texte: texte.filter(Boolean), ersatz: false };
  });
}

const REIHENFOLGE = ["C/C++", "Daten", "Rust", "JavaScript"];

/**
 * Alle Hinweise als ein Objekt. Gleiche Lizenztexte stehen nur einmal in `texte`; jeder Baustein
 * verweist mit Nummern darauf.
 * @param {{ module: string[] }} eingabe Modulpfade des Vite-Bundles
 */
export function hinweiseErzeugen({ module }) {
  const rust = rustPakete();
  const alle = [...zusatzBausteine(rust), ...[...rust.values()].map(rustBaustein), ...npmBausteine(module)];
  const fehlen = alle.filter((b) => b.texte.length === 0).map((b) => `${b.art} ${b.name} ${b.version} (${b.lizenz})`);
  if (fehlen.length) throw new Error(`Ohne Lizenztext (${fehlen.length}):\n  ${fehlen.join("\n  ")}`);
  alle.sort((a, b) => REIHENFOLGE.indexOf(a.art) - REIHENFOLGE.indexOf(b.art) || a.name.localeCompare(b.name) || a.version.localeCompare(b.version));

  const texte = [];
  const nummer = new Map();
  const bausteine = alle.map(({ texte: eigene, ...b }) => ({
    ...b,
    texte: eigene.map((t) => {
      if (!nummer.has(t)) {
        nummer.set(t, texte.length);
        texte.push(t);
      }
      return nummer.get(t);
    }),
  }));
  return { bausteine, texte };
}

// Von Hand: npm run hinweise (nimmt die npm-Pakete aus dem letzten Bau in dist/).
if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const datei = join(WURZEL, "dist", "drittanbieter.json");
  if (!existsSync(datei)) {
    console.error("dist/drittanbieter.json fehlt: erst `npm run build`.");
    process.exit(1);
  }
  const { bausteine, texte } = JSON.parse(readFileSync(datei, "utf8"));
  const nachArt = Object.groupBy(bausteine, (b) => b.art);
  for (const art of REIHENFOLGE) console.log(`${art}: ${nachArt[art]?.length ?? 0}`);
  const ersatz = bausteine.filter((b) => b.ersatz);
  console.log(`Lizenztexte: ${texte.length} verschiedene, ${(JSON.stringify(texte).length / 1e3).toFixed(0)} kB`);
  console.log(`Standardtext statt eigener Lizenzdatei: ${ersatz.length}${ersatz.length ? ` (${ersatz.map((b) => b.name).join(", ")})` : ""}`);
}

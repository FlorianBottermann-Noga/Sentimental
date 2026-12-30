// Dieses Repository ist öffentlich. Die Prüfung bricht ab, wenn in einer Datei oder im Verlauf etwas
// steht, das hier nicht hingehört: E-Mail-Adressen, Schlüssel, Benutzerordner, Telefonnummern, Links zu
// Chat-Sitzungen, eingebettete Angaben in Bildern. Dazu tote Verweise in der Doku.
//
//   npm run schutz
//
// Schlägt sie an, wird die Stelle bereinigt, nicht die Prüfung gelockert. Der Name des Rechteinhabers
// ist erlaubt: Er gehört in die Lizenz und steckt im Namen des GitHub-Kontos.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const wurzel = join(dirname(fileURLToPath(import.meta.url)), "..");
const git = (...a) => execFileSync("git", ["-C", wurzel, ...a], { encoding: "utf8", maxBuffer: 1 << 28 });

const ADRESSE = /[\p{L}\d._%+-]+@[a-z\d-]+(?:\.[a-z\d-]+)+/giu;
/** Die öffentliche Kontaktadresse des Rechteinhabers (`LIZENZ.md` › Kontakt), genau diese und nur in Dateien */
const KONTAKT = "mail@bottermann-noga.com";
/** Beispieladressen, anonyme GitHub-Adressen und Dateinamen wie `128x128@2x.png` */
const adresseErlaubt = (a) => /@(?:[\w-]+\.)*(?:example\.(?:org|com|net)|example|users\.noreply\.github\.com)$|@2x\.png$/i.test(a);

const VERBOTEN = [
  [/\b[A-Z]:\\+Users\\+(?!%|<)[\w.-]+|\/(?:home|Users)\/(?!user\b|runner\b|<)[\w.-]+/g, "Benutzerordner"],
  [/\bgh[pousr]_\w{20,}|github_pat_\w{20,}|AGE-SECRET-KEY-1\w+|BEGIN [A-Z ]*PRIVATE KEY|\bsk-[\w-]{20,}|\bhf_\w{20,}|\bAKIA[\dA-Z]{16}\b/g, "Schlüssel"],
  [/claude\.ai\/(?:code|chat|share)/g, "Link zu einer Chat-Sitzung"],
  [/(?<![\w.,-])(?:\+49|0049|0[1-9]\d{1,4}[ /-])[\d /-]{6,}\d(?![\w.,-])/g, "Telefonnummer"],
];

const fehler = [];
const zeile = (text, pos) => text.slice(0, pos).split("\n").length;

const dateien = git("ls-files", "-z", "--cached", "--others", "--exclude-standard").split("\0").filter((d) => d && existsSync(join(wurzel, d)));
for (const datei of dateien) {
  const roh = readFileSync(join(wurzel, datei));
  if (datei.endsWith(".png")) {
    for (let i = 8; i < roh.length; i += 12 + roh.readUInt32BE(i)) {
      const art = roh.toString("latin1", i + 4, i + 8);
      if (["tEXt", "iTXt", "zTXt", "eXIf"].includes(art)) fehler.push(`${datei}: eingebettete Angaben (${art})`);
    }
    continue;
  }
  if (/\.jpe?g$/.test(datei) && /Exif|http:\/\/ns\.adobe\.com/.test(roh.toString("latin1"))) fehler.push(`${datei}: eingebettete Angaben`);
  if (roh.includes(0)) continue;
  const text = roh.toString("utf8");
  for (const m of text.matchAll(ADRESSE)) if (m[0] !== KONTAKT && !adresseErlaubt(m[0])) fehler.push(`${datei}:${zeile(text, m.index)}: E-Mail-Adresse`);
  for (const [muster, was] of VERBOTEN) for (const m of text.matchAll(muster)) fehler.push(`${datei}:${zeile(text, m.index)}: ${was}`);
  if (datei.endsWith(".md")) {
    for (const m of text.matchAll(/\]\((?!https?:|mailto:|#)([^)#\s]+)/g)) {
      if (!existsSync(join(wurzel, dirname(datei), m[1]))) fehler.push(`${datei}:${zeile(text, m.index)}: Verweis ins Leere (${m[1]})`);
    }
  }
}

// Verlauf: keine Chat-Links, der Rechteinhaber nur mit seiner anonymen Adresse und ohne weitere im Text.
const ANONYM = /^\d+\+FlorianBottermann-Noga@users\.noreply\.github\.com$/;
let commits = 0;
for (const eintrag of git("log", "--format=%H%x1f%an%x1f%ae%x1f%cn%x1f%ce%x1f%B%x1e").split("\x1e")) {
  const [hash, an, ae, cn, ce, text] = eintrag.trim().split("\x1f");
  if (!hash) continue;
  commits++;
  const kurz = `Commit ${hash.slice(0, 7)}`;
  if (/claude\.ai\//.test(text)) fehler.push(`${kurz}: Link zu einer Chat-Sitzung`);
  for (const [name, adresse] of [[an, ae], [cn, ce]]) if (/bottermann/i.test(name + adresse) && !ANONYM.test(adresse)) fehler.push(`${kurz}: nicht die anonyme Adresse`);
  if (ANONYM.test(ae) && [...text.matchAll(ADRESSE)].some((m) => !adresseErlaubt(m[0]))) fehler.push(`${kurz}: E-Mail-Adresse im Text`);
}

// Windows PowerShell 5.1 liest diese Zeichen aus einer Datei ohne BOM als Anführungszeichen.
if (/[„“”‚‘’–—Ä\uFEFF]/.test(readFileSync(join(wurzel, "installieren.ps1"), "utf8"))) fehler.push("installieren.ps1: Zeichen, das Windows PowerShell 5.1 falsch liest");

const fassung = JSON.parse(readFileSync(join(wurzel, "src-tauri/tauri.conf.json"), "utf8")).version;
if (JSON.parse(readFileSync(join(wurzel, "package.json"), "utf8")).version !== fassung) fehler.push("package.json: andere Fassung als src-tauri/tauri.conf.json");
if (!readFileSync(join(wurzel, "docs/NEUES.md"), "utf8").includes(`Fassung: ${fassung} `)) fehler.push(`docs/NEUES.md beschreibt nicht die Fassung ${fassung}`);

if (fehler.length) {
  console.error(`Gehört nicht in ein öffentliches Repository:\n- ${fehler.join("\n- ")}`);
  process.exit(1);
}
console.log(`In Ordnung: ${dateien.length} Dateien und ${commits} Commits ohne persönliche Angaben und Schlüssel, Fassung ${fassung}.`);

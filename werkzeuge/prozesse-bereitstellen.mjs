// Baut die Hilfsprozesse der App und legt sie dort ab, wo Tauri sie beim Bündeln sucht:
// `src-tauri/binaries/<Name>-<Zielplattform>[.exe]`. Danach bündelt
// `npx tauri build --config src-tauri/tauri.prozesse.json` sie neben die App.
//
// - `sentiment-sprachmodell` (Crate `sprachmodell`): lokales Sprachmodell mit llama.cpp
// - `sentiment-erkennung` (Crate `erkennung`): Texterkennung (Tesseract) und Abschrift (whisper.cpp)
//
// Für die Entwicklung reicht `cargo build -p sentiment-sprachmodell -p sentiment-erkennung`:
// Die App sucht die Prozesse neben sich selbst, also in `target/debug/`.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, statSync } from "node:fs";
import { join } from "node:path";

const PROZESSE = ["sentiment-sprachmodell", "sentiment-erkennung"];

const wurzel = new URL("..", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const rustc = execFileSync("rustc", ["-vV"], { encoding: "utf8" });
const ziel = /^host: (\S+)$/m.exec(rustc)?.[1];
if (!ziel) throw new Error("Zielplattform aus `rustc -vV` nicht lesbar.");
const endung = ziel.includes("windows") ? ".exe" : "";

execFileSync("cargo", ["build", "--release", "--locked", ...PROZESSE.flatMap((p) => ["-p", p])], { cwd: wurzel, stdio: "inherit" });

const ordner = join(wurzel, "src-tauri", "binaries");
mkdirSync(ordner, { recursive: true });
for (const name of PROZESSE) {
  const datei = join(ordner, `${name}-${ziel}${endung}`);
  copyFileSync(join(wurzel, "target", "release", `${name}${endung}`), datei);
  console.log(`Bereit: ${datei} (${(statSync(datei).size / 1e6).toFixed(1)} MB)`);
}

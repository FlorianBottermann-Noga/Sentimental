// Stellt GitHub für den Test der Installationsbefehle nach: die Skripte wie raw.githubusercontent.com
// (Text in UTF-8) und die Pakete wie die Dateien einer Veröffentlichung.
//
//   node werkzeuge/installation/server.mjs <Ordner Seite> <Ordner Pakete>
//
// Unter /kaputt/ passt keine Prüfsumme: Dort müssen die Skripte abbrechen.
import { createReadStream, existsSync, readFileSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { basename, join } from "node:path";

const [seite, pakete] = process.argv.slice(2);
createServer((anfrage, antwort) => {
  const name = basename(new URL(anfrage.url, "http://test").pathname);
  const kaputt = anfrage.url.startsWith("/kaputt/");
  const datei = name.startsWith("installieren.") ? join(seite, name) : join(pakete, name);
  if (!existsSync(datei)) return antwort.writeHead(404).end();
  if (kaputt && name === "SHA256SUMS") {
    return antwort.writeHead(200).end(readFileSync(datei, "utf8").replace(/^[0-9a-f]{64}/gm, "0".repeat(64)));
  }
  const art = name.startsWith("installieren.") ? "text/plain; charset=utf-8" : "application/octet-stream";
  antwort.writeHead(200, { "content-type": art, "content-length": statSync(datei).size });
  createReadStream(datei).pipe(antwort);
}).listen(8123, "127.0.0.1", () => console.log("bereit"));

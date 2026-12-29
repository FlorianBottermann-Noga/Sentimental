// Zustand der Sprachmodelle für die ganze Oberfläche: Auswahl beim ersten Start, Einstellungen und
// Analyse lesen und ändern denselben Stand. Downloads laufen weiter, auch wenn die Ansicht wechselt.
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { api, fehlertext } from "./api";
import type { GeladenesModell, LadeFortschritt, ModellStand } from "./typen";

export const modelle = $state({
  stand: null as ModellStand | null,
  /** Fortschritt des laufenden Downloads oder Einbindens. */
  fortschritt: null as LadeFortschritt | null,
  /** Letzter Fehler einer Aktion; gilt für das Modell mit dieser Kennung (`eigen` beim Einbinden). */
  fehler: null as { kennung: string; text: string } | null,
  /** Für den Probelauf beim Einbinden. */
  prueft: false,
});

/** Meldet Erfolge an die Oberfläche (App.svelte setzt das). */
let melden: (text: string) => void = () => {};

export function meldungen(f: (text: string) => void) {
  melden = f;
}

export async function stand() {
  modelle.stand = (await api.sprachmodellStand().catch(() => null)) ?? modelle.stand;
}

/** Hört auf den Fortschritt; gibt die Abmeldung zurück. */
export async function beobachten(): Promise<() => void> {
  return listen<LadeFortschritt>("modell-fortschritt", (e) => {
    const a = modelle.stand?.arbeit;
    if (!a || e.payload.kennung !== a.kennung) return;
    // Beim Einbinden meldet (0, 0) den Probelauf.
    modelle.prueft = a.art === "einbinden" && e.payload.gesamt === 0;
    if (!modelle.prueft) modelle.fortschritt = e.payload;
  });
}

/** Das aktive Verfahren: der Sorgfaltsmodus oder ein einzelnes eigenes oder früheres Modell. */
export function aktivesVerfahren(s: ModellStand | null): { kennung: string; name: string } | null {
  if (!s?.aktiv) return null;
  if (s.sorgfalt.aktiv) return { kennung: s.sorgfalt.kennung, name: "Sorgfaltsmodus" };
  const g = s.geladen.find((x) => x.aktiv && !x.katalog);
  return g ? { kennung: g.kennung, name: g.name } : null;
}

async function ausfuehren(kennung: string, arbeit: () => Promise<ModellStand>): Promise<boolean> {
  modelle.fehler = null;
  try {
    modelle.stand = await arbeit();
    return true;
  } catch (e) {
    const t = fehlertext(e);
    // Selbst angehalten ist kein Fehler: Die Karte zeigt „angehalten“.
    if (!t.startsWith("Download angehalten") && !t.startsWith("Einbinden abgebrochen")) modelle.fehler = { kennung, text: t };
    await stand();
    return false;
  }
}

/** Lädt die fehlenden Modelle des Sorgfaltsmodus nacheinander. Quellen lassen sich währenddessen hinzufügen. */
export async function laden() {
  const s = modelle.stand;
  if (!s || s.arbeit) return;
  const k = s.sorgfalt.kennung;
  modelle.fortschritt = { kennung: k, geladen: s.sorgfalt.teil, gesamt: s.sorgfalt.bytes };
  modelle.stand = { ...s, arbeit: { kennung: k, art: "laden" } };
  const ok = await ausfuehren(k, () => api.modellLaden(k));
  modelle.fortschritt = null;
  if (ok) melden(modelle.stand?.sorgfalt.aktiv ? "Der Sorgfaltsmodus ist geladen und aktiv. Du kannst jetzt analysieren." : "Der Sorgfaltsmodus ist geladen. Aktivieren kannst du ihn in den Einstellungen.");
}

export async function anhalten() {
  await api.modellLadenAbbrechen().catch(() => {});
}

export async function verwerfen(kennung: string) {
  await ausfuehren(kennung, () => api.modellVerwerfen(kennung));
}

/** Macht den Sorgfaltsmodus (`name` „Sorgfaltsmodus“) oder ein einzelnes Modell aktiv. */
export async function aktivieren(kennung: string, name: string) {
  if (await ausfuehren(kennung, () => api.modellAktivieren(kennung))) melden(`${name} ist jetzt aktiv.`);
}

export async function loeschen(g: GeladenesModell) {
  const vorher = aktivesVerfahren(modelle.stand);
  if (!(await ausfuehren(g.kennung, () => api.modellLoeschen(g.kennung)))) return;
  const neu = aktivesVerfahren(modelle.stand);
  melden(
    vorher && vorher.kennung !== neu?.kennung
      ? neu
        ? `${g.name} ist gelöscht. Jetzt aktiv: ${neu.name}.`
        : `${g.name} ist gelöscht. Lade den Sorgfaltsmodus oder binde ein Modell ein, um weiter zu analysieren.`
      : `${g.name} ist gelöscht.`,
  );
}

/** Sucht an der Quelle des Modells nach einer neueren Fassung und übernimmt sie. */
export async function aktualisieren(g: GeladenesModell) {
  const s = modelle.stand;
  if (!s || s.arbeit) return;
  modelle.fehler = null;
  modelle.stand = { ...s, arbeit: { kennung: g.kennung, art: "aktualisieren" } };
  modelle.fortschritt = null;
  try {
    const a = await api.modellAktualisieren(g.kennung);
    modelle.stand = a.stand;
    melden(
      a.ergebnis === "aktualisiert"
        ? `${g.name} ist aktualisiert. Die neue Fassung ist nicht geprüft; Analysen im Sorgfaltsmodus gelten damit als Vorschau.`
        : a.ergebnis === "aktuell"
          ? `${g.name} ist auf dem neuesten Stand.`
          : `${g.name} wird an seiner Quelle nicht mehr angeboten. Deine Fassung bleibt nutzbar.`,
    );
  } catch (e) {
    const t = fehlertext(e);
    if (!t.startsWith("Download angehalten")) modelle.fehler = { kennung: g.kennung, text: `${t} Die bisherige Fassung bleibt unverändert.` };
    await stand();
  }
  modelle.fortschritt = null;
}

/** Bindet eine Modelldatei vom Rechner ein. */
export async function einbinden() {
  const s = modelle.stand;
  if (!s || s.arbeit) return;
  let pfad: string | null = null;
  try {
    const wahl = await open({ title: "Modelldatei wählen", multiple: false, filters: [{ name: "Sprachmodell (GGUF)", extensions: ["gguf"] }] });
    pfad = typeof wahl === "string" ? wahl : null;
  } catch (e) {
    modelle.fehler = { kennung: "eigen", text: fehlertext(e) };
  }
  if (!pfad) return;
  modelle.fehler = null;
  modelle.stand = { ...s, arbeit: { kennung: "eigen", art: "einbinden" } };
  modelle.fortschritt = { kennung: "eigen", geladen: 0, gesamt: 1 };
  try {
    const e = await api.modellEinbinden(pfad);
    modelle.stand = e.stand;
    melden(e.meldung);
  } catch (e) {
    const t = fehlertext(e);
    if (!t.startsWith("Einbinden abgebrochen")) modelle.fehler = { kennung: "eigen", text: t };
    await stand();
  }
  modelle.fortschritt = null;
  modelle.prueft = false;
}

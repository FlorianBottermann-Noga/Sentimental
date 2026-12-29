<script lang="ts">
  import { escapeHalten, oeffnen } from "./dialog";
  // Abschriftmodelle für Audio und Video: laden, wählen, löschen.
  import { onMount, untrack } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api, fehlertext } from "./api";
  import Bestaetigen from "./Bestaetigen.svelte";
  import type { AbschriftStand, LadeFortschritt } from "./typen";
  import { groesse, prozent } from "./format";

  let { stand: anfang, wartend = 0, fertig }: { stand: AbschriftStand; wartend?: number; fertig: (s: AbschriftStand) => void } = $props();

  type Eintrag = AbschriftStand["katalog"][number];

  let stand: AbschriftStand = $state(untrack(() => anfang));
  let fortschritt: LadeFortschritt | null = $state(null);
  let fehler = $state("");
  let dialog: HTMLDialogElement | undefined = $state();
  /** Modell, dessen Löschen gerade bestätigt werden soll. */
  let loeschen: Eintrag | null = $state(null);

  onMount(() => {
    oeffnen(dialog);
    let ab: (() => void) | undefined;
    // Auch das Sprachmodell meldet seinen Download; hier zählt nur das Abschriftmodell.
    listen<LadeFortschritt>("modell-fortschritt", (e) => {
      if (e.payload.kennung === stand.laedt) fortschritt = e.payload;
    })
      .then((f) => (ab = f))
      .catch(() => {});
    return () => ab?.();
  });

  const gesperrt = $derived(!!stand.prozessor || !stand.programm);

  async function aufrufen(arbeit: () => Promise<AbschriftStand>) {
    fehler = "";
    try {
      stand = await arbeit();
    } catch (e) {
      fehler = fehlertext(e);
      stand = await api.abschriftStand().catch(() => stand);
    }
  }

  async function laden(k: Eintrag) {
    fortschritt = { kennung: k.modell.kennung, geladen: k.teil, gesamt: k.modell.bytes };
    stand = { ...stand, laedt: k.modell.kennung };
    await aufrufen(() => api.abschriftLaden(k.modell.kennung));
    if (fehler.startsWith("Download angehalten")) fehler = "";
    fortschritt = null;
  }

  function schliessen() {
    if (stand.laedt) return;
    dialog?.close();
    fertig(stand);
  }

  const anteil = (k: Eintrag) => (fortschritt && fortschritt.kennung === k.modell.kennung ? fortschritt.geladen / fortschritt.gesamt : k.teil / k.modell.bytes);
  const aufnahmen = (n: number) => (n === 1 ? "1 Aufnahme" : `${n} Aufnahmen`);
</script>

<!-- Am Fenster: Der gedrückte Knopf wird gesperrt und verliert den Fokus, die Taste käme im Dialog nicht mehr an. -->
<svelte:window onkeydown={(e) => escapeHalten(e, !!stand.laedt)} />

<dialog bind:this={dialog} class="dialog" oncancel={(e) => (e.preventDefault(), schliessen())} aria-labelledby="abschrift-titel">
  <div class="inhalt">
    <header>
      <h2 id="abschrift-titel">Abschrift von Audio und Video</h2>
      <p class="leise-text klein">
        Die App schreibt Aufnahmen auf diesem Rechner ab; dafür braucht sie einmalig ein Abschriftmodell. Stille und Musik werden übersprungen. Wer spricht, wird nicht unterschieden.
      </p>
    </header>

    {#if wartend > 0 && !stand.gewaehlt}
      <p class="hinweis klein" role="note">Für {aufnahmen(wartend)} fehlt noch ein Abschriftmodell. Lade eines; danach geht es weiter.</p>
    {/if}
    {#if stand.prozessor}
      <p class="hinweis klein" role="note">{stand.prozessor}</p>
    {:else if !stand.programm}
      <p class="hinweis klein" role="note">Der Erkennungsprozess fehlt in dieser Installation. Installiere die App bitte neu.</p>
    {/if}

    <div class="liste" role="radiogroup" aria-label="Abschriftmodell">
      {#each stand.katalog as k (k.modell.kennung)}
        {@const laeuft = stand.laedt === k.modell.kennung}
        <div class="eintrag" class:an={stand.gewaehlt === k.modell.kennung}>
          <label class="zeile">
            <input
              type="radio"
              name="abschrift"
              aria-label={k.modell.name}
              checked={stand.gewaehlt === k.modell.kennung}
              disabled={!k.vorhanden || gesperrt || !!stand.laedt}
              onchange={() => aufrufen(() => api.abschriftWaehlen(k.modell.kennung))}
            />
            <div class="mitte">
              <strong>{k.modell.name}</strong>
              <span class="leise-text klein">Abschriftmodell · {groesse(k.modell.bytes)} · Lizenz {k.modell.lizenz}</span>
              <p class="klein leise-text">{k.modell.beschreibung}</p>
              {#if laeuft || (k.teil > 0 && !k.vorhanden)}
                <div class="balken" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(anteil(k) * 100)} aria-label="Download {k.modell.name}">
                  <span style:width="{anteil(k) * 100}%"></span>
                </div>
                <p class="klein leise-text">{prozent(anteil(k))} von {groesse(k.modell.bytes)}{laeuft ? "" : " · angehalten"}</p>
              {/if}
            </div>
          </label>
          <div class="knopf">
            {#if k.vorhanden}
              <button class="leise klein" onclick={() => (loeschen = k)} disabled={!!stand.laedt}>Löschen …</button>
            {:else if laeuft}
              <button class="klein" onclick={() => api.abschriftLadenAbbrechen().catch(() => {})}>Anhalten</button>
            {:else}
              <button class="klein" onclick={() => laden(k)} disabled={gesperrt || !!stand.laedt}>{k.teil > 0 ? "Fortsetzen" : "Laden"}</button>
            {/if}
          </div>
        </div>
      {/each}
    </div>

    <p class="leise-text klein">
      Eine Abschrift kann Wörter falsch hören. Unsicher gehörte Wörter zählt die App mit, und zu jeder Textstelle steht zum Nachhören, wo in der Aufnahme sie vorkommt.
    </p>

    {#if fehler}
      <p class="fehler klein" role="alert">{fehler}</p>
    {/if}

    <footer>
      <button class="haupt" onclick={schliessen} disabled={!!stand.laedt}>
        {stand.laedt ? "Wird geladen …" : wartend > 0 && stand.gewaehlt ? `Weiter mit ${aufnahmen(wartend)}` : "Fertig"}
      </button>
    </footer>
  </div>
</dialog>

{#if loeschen}
  {@const m = loeschen.modell}
  <Bestaetigen
    titel="Modell „{m.name}“ löschen?"
    text="Die Modelldatei ({groesse(m.bytes)}) wird von diesem Rechner gelöscht. Du kannst sie jederzeit neu laden; bis dahin schreibt die App keine Aufnahmen damit ab."
    ja="Löschen"
    fertig={(ja) => {
      const kennung = loeschen?.modell.kennung;
      loeschen = null;
      if (ja && kennung) aufrufen(() => api.abschriftLoeschen(kennung));
    }}
  />
{/if}

<style>
  dialog { --dialog-breite: 640px; }
  .inhalt { display: flex; flex-direction: column; gap: var(--a4); padding: var(--a5); }
  header p { margin: 6px 0 0; }
  .liste { display: flex; flex-direction: column; gap: var(--a2); }
  .eintrag { display: grid; grid-template-columns: auto 1fr auto; gap: var(--a3); align-items: start; padding: var(--a3) var(--a4); border: 1px solid var(--linie); border-radius: var(--rund); }
  .eintrag.an { border-color: var(--text); box-shadow: inset 0 0 0 1px var(--text); }
  .zeile { display: contents; cursor: pointer; }
  /* Eigene Optionsfelder: WebKitGTK zeichnet die eingebauten sehr klein. */
  .eintrag input { appearance: none; -webkit-appearance: none; width: 16px; height: 16px; min-width: 16px; padding: 0; margin: 3px 0 0; border: 1.5px solid var(--text-3); border-radius: 50%; background: var(--karte); cursor: pointer; }
  .eintrag input:checked { border: 5px solid var(--akzent); }
  .eintrag input:disabled { opacity: 0.4; cursor: default; }
  .eintrag p { margin: 2px 0 0; }
  .mitte { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .knopf { align-self: center; }
  .balken { height: 6px; border-radius: 3px; background: var(--linie); overflow: hidden; margin-top: 6px; }
  .balken span { display: block; height: 100%; background: var(--text); border-radius: 3px; transition: width 0.2s; }
  .hinweis { background: var(--warn-grund); color: var(--warn-text); border-radius: var(--rund); padding: var(--a2) var(--a3); margin: 0; }
  .fehler { color: var(--fehler); white-space: pre-line; margin: 0; }
  footer { display: flex; justify-content: flex-end; }
</style>

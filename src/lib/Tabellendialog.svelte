<script lang="ts">
  // Spaltenwahl für eine Tabelle: welche Spalte den Text enthält, dazu auf Wunsch Datum und Gruppe.
  import { onMount, tick } from "svelte";
  import { api, fehlertext } from "./api";
  import { escapeHalten } from "./dialog";
  import type { OffeneTabelle, Projekt, Spalte, Vorschau, Zuordnung } from "./typen";
  import { mehrzahl } from "./format";

  let {
    projektId,
    tabelle,
    fertig,
  }: {
    projektId: string;
    tabelle: OffeneTabelle;
    /** Mit dem Projekt nach dem Übernehmen, ohne beim Abbrechen. */
    fertig: (p?: Projekt) => void;
  } = $props();

  let vorschau = $state<Vorschau | null>(null);
  let blatt = $state<string | null>(null);
  let text = $state(0);
  let datum = $state(-1);
  let gruppe = $state(-1);
  let fehler = $state("");
  let laedt = $state(true);
  let speichert = $state(false);
  let dialog: HTMLDialogElement | undefined = $state();
  let knopf: HTMLButtonElement | undefined = $state();

  const ART: Record<Spalte["art"], string> = { text: "Text", datum: "Datum", zahl: "Zahlen", leer: "leer" };

  async function laden(b: string | null) {
    laedt = true;
    fehler = "";
    try {
      const v = await api.tabelleVorschau(tabelle.pfad, b);
      vorschau = v;
      blatt = v.blatt;
      const vor = v.vorschlag;
      text = vor?.text ?? 0;
      datum = vor?.datum ?? -1;
      gruppe = vor?.gruppe ?? -1;
    } catch (e) {
      fehler = fehlertext(e);
    } finally {
      laedt = false;
    }
    // Der Vorschlag passt meist: Eingabetaste übernimmt ihn. Übernehmen lässt sich wieder entfernen.
    if (vorschau && b === null) {
      await tick();
      knopf?.focus();
    }
  }

  onMount(() => {
    dialog?.showModal();
    laden(null);
  });

  async function uebernehmen(e: SubmitEvent) {
    e.preventDefault();
    if (!vorschau) return;
    const zuordnung: Zuordnung = { text, datum: datum >= 0 ? datum : null, gruppe: gruppe >= 0 ? gruppe : null };
    speichert = true;
    fehler = "";
    try {
      const p = await api.quelleTabelle(projektId, tabelle.pfad, blatt, zuordnung, tabelle.adresse ?? null);
      dialog?.close();
      fertig(p);
    } catch (err) {
      fehler = fehlertext(err);
    } finally {
      speichert = false;
    }
  }

  let verwirft = false;
  async function abbrechen() {
    // Nur einmal, und nicht, während die Tabelle gerade übernommen wird: Sonst fiele die nächste
    // Tabelle der Warteschlange ohne Spaltenwahl weg.
    if (speichert || verwirft) return;
    verwirft = true;
    // Eine aus dem Netz geholte Tabelle wird wieder verworfen; eigene Dateien bleiben, wo sie sind.
    if (tabelle.adresse) await api.eingangVerwerfen(projektId, tabelle.pfad).catch(() => {});
    dialog?.close();
    fertig();
  }

  // Eine Spalte hat nur eine Rolle: Wird die Textspalte gewechselt, fallen Datum und Gruppe weg,
  // wenn sie dieselbe Spalte waren.
  $effect(() => {
    if (datum === text) datum = -1;
    if (gruppe === text || (gruppe >= 0 && gruppe === datum)) gruppe = -1;
  });

  /** Gefüllte Zeilen der Textspalte: So viele werden eingeordnet. */
  const beitraege = $derived(vorschau?.spalten[text]?.gefuellt ?? 0);
  const rolle = (i: number) => (i === text ? "text" : i === datum ? "datum" : i === gruppe ? "gruppe" : "");
  const ROLLE: Record<string, string> = { text: "wird bewertet", datum: "für den Verlauf", gruppe: "zum Vergleichen" };
</script>

<!-- Am Fenster: Der gedrückte Knopf wird gesperrt und verliert den Fokus, die Taste käme im Dialog nicht mehr an. -->
<svelte:window onkeydown={(e) => escapeHalten(e, speichert)} />

<dialog bind:this={dialog} class="dialog" oncancel={(e) => (e.preventDefault(), abbrechen())} aria-labelledby="tabelle-titel">
  <form onsubmit={uebernehmen}>
    <header>
      <h2 id="tabelle-titel">Spalten wählen</h2>
      <p class="leise-text klein">{tabelle.name}{tabelle.adresse ? " · aus dem Netz" : ""}{vorschau ? ` · ${mehrzahl(vorschau.zeilen, "Zeile", "Zeilen")}` : ""}</p>
    </header>

    {#if laedt && !vorschau}
      <p class="leise-text">Tabelle wird gelesen …</p>
    {:else if vorschau}
      <div class="felder">
        {#if vorschau.blaetter.length > 1}
          <label>
            <span>Blatt</span>
            <select value={blatt} onchange={(e) => laden((e.currentTarget as HTMLSelectElement).value)} disabled={laedt}>
              {#each vorschau.blaetter as b (b)}
                <option value={b}>{b}</option>
              {/each}
            </select>
          </label>
        {/if}
        <label>
          <span>Text <span class="leise-text">(wird bewertet)</span></span>
          <select bind:value={text}>
            {#each vorschau.spalten as s, i (i)}
              <option value={i}>{s.name} · {ART[s.art]}</option>
            {/each}
          </select>
        </label>
        <label>
          <span>Datum <span class="leise-text">(für den Verlauf)</span></span>
          <select bind:value={datum}>
            <option value={-1}>keins</option>
            {#each vorschau.spalten as s, i (i)}
              {#if i !== text}<option value={i}>{s.name} · {ART[s.art]}</option>{/if}
            {/each}
          </select>
        </label>
        <label>
          <span>Gruppe <span class="leise-text">(zum Vergleichen)</span></span>
          <select bind:value={gruppe}>
            <option value={-1}>keine</option>
            {#each vorschau.spalten as s, i (i)}
              {#if i !== text && i !== datum}<option value={i}>{s.name} · {mehrzahl(s.verschiedene, "Wert", "Werte")}</option>{/if}
            {/each}
          </select>
        </label>
      </div>

      <div class="vorschau" aria-label="Erste Zeilen">
        <table class="tabelle">
          <thead>
            <tr>
              {#each vorschau.spalten as s, i (i)}
                <th class={rolle(i)}>{s.name}{#if rolle(i)}<span class="rolle">{ROLLE[rolle(i)]}</span>{/if}</th>
              {/each}
            </tr>
          </thead>
          <tbody>
            {#each vorschau.beispiele as z, j (j)}
              <tr>
                {#each vorschau.spalten as _, i (i)}
                  <td class={rolle(i)}>{z[i] ?? ""}</td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <p class="leise-text klein">
        Jede Zeile mit Text wird für sich eingeordnet. Personen werden nicht bewertet: Wähle als Gruppe Merkmale wie Standort, Kanal oder Thema, keine Namen.
      </p>
    {/if}

    {#if fehler}
      <p class="fehler klein" role="alert">{fehler}</p>
    {/if}

    <footer>
      <button type="button" class="leise" onclick={abbrechen} disabled={speichert}>Abbrechen</button>
      <button type="submit" class="haupt" bind:this={knopf} disabled={!vorschau || laedt || speichert || beitraege === 0}>
        {speichert ? "Wird übernommen …" : `Übernehmen (${mehrzahl(beitraege, "Zeile", "Zeilen")})`}
      </button>
    </footer>
  </form>
</dialog>

<style>
  dialog { --dialog-breite: 860px; }
  form { display: flex; flex-direction: column; gap: var(--a4); padding: var(--a5); }
  .felder { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: var(--a3); }
  label { display: flex; flex-direction: column; gap: var(--a1); font-size: var(--gr-klein); font-weight: var(--halb); }
  label select { font-size: var(--gr-text); }
  label span span { font-weight: 400; }
  .vorschau { overflow: auto; max-height: 260px; border: 1px solid var(--linie); border-radius: var(--rund); }
  .vorschau table { font-size: var(--gr-mini); }
  .vorschau th, .vorschau td { max-width: 280px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .vorschau th { position: sticky; top: 0; background: var(--karte); }
  /* Neutral hervorgehoben: Grün und Violett bedeuten in der App Lob und gemischt. */
  td.text { background: var(--markiert); color: var(--text); }
  th.text { background: linear-gradient(var(--markiert), var(--markiert)) var(--karte); }
  th.text, th.datum, th.gruppe { color: var(--text); }
  .rolle { display: block; font-size: var(--gr-zeile); font-weight: var(--halb); letter-spacing: 0.06em; text-transform: uppercase; color: var(--text-3); }
  .fehler { color: var(--fehler); white-space: pre-line; }
  footer { display: flex; justify-content: flex-end; gap: var(--a2); }
</style>

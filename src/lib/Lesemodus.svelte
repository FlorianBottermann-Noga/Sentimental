<script lang="ts">
  // Lesemodus für eine geholte Webseite: nur der Artikel, ohne Werbung, Verweise und Hinweise der
  // Seite. Jeder Absatz lässt sich vor dem Übernehmen ein- oder ausblenden; analysiert wird genau
  // der Text, der hier steht.
  import { onMount, tick, untrack } from "svelte";
  import { api, fehlertext } from "./api";
  import { escapeHalten } from "./dialog";
  import type { Leseseite, Projekt } from "./typen";
  import { mehrzahl, server, datumLang } from "./format";

  let {
    projektId,
    seite,
    fertig,
  }: {
    projektId: string;
    seite: Leseseite;
    /** Mit dem Projekt nach dem Übernehmen, ohne beim Abbrechen. */
    fertig: (p?: Projekt) => void;
  } = $props();

  let weg = $state(untrack(() => seite.absaetze.map((a) => a.ausgeblendet)));
  let alleZeigen = $state(false);
  let fehler = $state("");
  let speichert = $state(false);
  let dialog: HTMLDialogElement | undefined = $state();
  let knopf: HTMLButtonElement | undefined = $state();

  const anzahlWeg = $derived(weg.filter(Boolean).length);
  const woerter = $derived(seite.absaetze.reduce((n, a, i) => (weg[i] ? n : n + a.text.split(/\s+/).filter(Boolean).length), 0));
  /** Der Titel steht schon als Überschrift im Artikel? Dann nicht doppelt zeigen. */
  const titelImText = $derived(seite.absaetze.some((a) => a.ueberschrift && a.text.trim().toLowerCase() === seite.titel.trim().toLowerCase()));

  onMount(async () => {
    dialog?.showModal();
    // Eingabetaste übernimmt.
    await tick();
    knopf?.focus();
  });

  async function uebernehmen(e: SubmitEvent) {
    e.preventDefault();
    speichert = true;
    fehler = "";
    try {
      const ausgeblendet = weg.flatMap((w, i) => (w ? [i] : []));
      const p = await api.quelleLesemodus(projektId, seite.pfad, seite.adresse, seite.zeichensatz, ausgeblendet);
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
    // Nur einmal, und nicht, während die Seite gerade übernommen wird.
    if (speichert || verwirft) return;
    verwirft = true;
    await api.eingangVerwerfen(projektId, seite.pfad).catch(() => {});
    dialog?.close();
    fertig();
  }
</script>

<!-- Am Fenster: Der gedrückte Knopf wird gesperrt und verliert den Fokus, die Taste käme im Dialog nicht mehr an. -->
<svelte:window onkeydown={(e) => escapeHalten(e, speichert)} />

<dialog bind:this={dialog} class="dialog hoch" oncancel={(e) => (e.preventDefault(), abbrechen())} aria-labelledby="lese-titel">
  <form onsubmit={uebernehmen}>
    <header>
      <p class="leise-text klein">Lesemodus · {server(seite.adresse)}{seite.datum ? ` · ${datumLang(seite.datum)}` : ""}</p>
      {#if anzahlWeg > 0}
        <label class="klein"><input type="checkbox" bind:checked={alleZeigen} /> Ausgeblendetes zeigen</label>
      {/if}
    </header>

    <div class="blatt">
      <article>
        <h1 id="lese-titel" class:nur-vorlesen={titelImText}>{seite.titel}</h1>
        {#each seite.absaetze as a, i (i)}
          {#if !weg[i] || alleZeigen}
            <div class="absatz" class:weg={weg[i]}>
              {#if a.ueberschrift}<h2>{a.text}</h2>{:else}<p>{a.text}</p>{/if}
              <div class="rand">
                <button type="button" class="leise klein" onclick={() => (weg[i] = !weg[i])}>{weg[i] ? "Einblenden" : "Ausblenden"}</button>
                {#if weg[i]}<span class="grund">{a.grund ?? "von dir ausgeblendet"}</span>{/if}
              </div>
            </div>
          {/if}
        {/each}
      </article>
    </div>

    {#each seite.hinweise as h, i (i)}
      <p class="hinweis klein">{h}</p>
    {/each}
    {#if fehler}
      <p class="fehler klein" role="alert">{fehler}</p>
    {/if}

    <footer>
      <p class="leise-text klein">
        {mehrzahl(woerter, "Wort wird", "Wörter werden")} analysiert{anzahlWeg ? ` · ${mehrzahl(anzahlWeg, "Absatz", "Absätze")} ausgeblendet (Werbung, Verweise und Ähnliches)` : ""}
      </p>
      <button type="button" class="leise" onclick={abbrechen} disabled={speichert}>Abbrechen</button>
      <button type="submit" class="haupt" bind:this={knopf} disabled={speichert || woerter === 0}>{speichert ? "Wird übernommen …" : "Übernehmen"}</button>
    </footer>
  </form>
</dialog>

<style>
  dialog { --dialog-breite: 960px; }
  form { display: flex; flex-direction: column; flex: 1; min-height: 0; }
  header { display: flex; justify-content: space-between; align-items: center; gap: var(--a3); padding: var(--a3) var(--a5); border-bottom: 1px solid var(--linie); }
  header p { margin: 0; }
  header label { display: flex; align-items: center; gap: 6px; color: var(--text-2); cursor: pointer; white-space: nowrap; flex-shrink: 0; }
  .blatt { flex: 1; overflow-y: auto; padding: var(--a6) var(--a5) var(--a7); }
  article { max-width: calc(66ch + 172px); margin: 0 auto; font-family: var(--schrift); }
  h1 { margin: 0 172px var(--a5) 0; }
  .nur-vorlesen { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); margin: 0; }
  .absatz { display: grid; grid-template-columns: minmax(0, 1fr) 148px; column-gap: var(--a5); align-items: start; }
  .absatz p { margin: 0 0 1em; font-size: var(--gr-lesen); line-height: 1.75; }
  .absatz h2 { margin: 0.6em 0 0.5em; font-size: var(--gr-h2); line-height: 1.3; }
  /* Steht der Seitentitel im Text, ist seine Überschrift der sichtbare Titel des Artikels. */
  h1, h1.nur-vorlesen + .absatz h2 { font-size: var(--gr-gross); font-weight: 800; line-height: 1.2; letter-spacing: -0.015em; }
  h1.nur-vorlesen + .absatz h2 { margin: 0 0 var(--a5); }
  .rand { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; padding-top: 2px;  opacity: 0; transition: opacity 0.12s; }
  .absatz:hover .rand, .absatz:focus-within .rand, .absatz.weg .rand { opacity: 1; }
  .weg p, .weg h2 { color: var(--text-3); text-decoration: line-through; text-decoration-color: var(--linie); }
  .grund { font-size: var(--gr-mini); color: var(--text-3); line-height: 1.3; padding-inline: 13px; }
  .hinweis { margin: 0; padding: var(--a2) var(--a5) 0; color: var(--text-2); }
  .fehler { margin: 0; padding: var(--a2) var(--a5) 0; color: var(--fehler); white-space: pre-line; }
  footer { display: flex; align-items: center; gap: var(--a2); padding: var(--a3) var(--a5); border-top: 1px solid var(--linie); margin-top: var(--a2); }
  footer p { margin: 0 auto 0 0; }
  @media (prefers-reduced-motion: reduce) { .rand { transition: none; } }
</style>

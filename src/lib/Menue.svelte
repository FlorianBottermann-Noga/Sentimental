<script lang="ts" module>
  import type { SymbolName } from "./Symbol.svelte";

  /** Ein Eintrag im Menü: eine Aktion, eine Trennlinie oder eine Zwischenüberschrift. */
  export type Eintrag =
    | { art?: "aktion"; text: string; /** Sichtbare Erklärung unter dem Text. */ erklaerung?: string; symbol?: SymbolName; aktion: () => void; gefahr?: boolean; aus?: boolean; gewaehlt?: boolean }
    | { art: "trenner" }
    | { art: "titel"; text: string };
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import { tick } from "svelte";
  import Symbol from "./Symbol.svelte";
  import { hinweis } from "./tippzustand.svelte";

  let {
    eintraege,
    beschriftung,
    knopf,
    klasse = "symbol",
    titel,
    aus = false,
    buendig = "rechts",
  }: {
    eintraege: Eintrag[];
    /** Für Screenreader, etwa „Mehr zu Bibliothek“. */
    beschriftung: string;
    /** Eigener Inhalt des Knopfs; sonst drei Punkte. */
    knopf?: Snippet;
    klasse?: string;
    /** Hinweis beim Zeigen; leer, wenn der Knopf schon einen Text hat. */
    titel?: string;
    aus?: boolean;
    /** An welcher Kante des Knopfs das Menü ausgerichtet ist (solange es ins Fenster passt). */
    buendig?: "links" | "rechts";
  } = $props();

  let offen = $state(false);
  let ausloeser: HTMLButtonElement | undefined = $state();
  let liste: HTMLDivElement | undefined = $state();
  let lage = $state({ links: 0, oben: 0, unten: false });

  const aktionen = () => [...(liste?.querySelectorAll<HTMLButtonElement>("button[role=menuitem]:not(:disabled)") ?? [])];

  async function oeffnen() {
    if (!ausloeser) return;
    const r = ausloeser.getBoundingClientRect();
    offen = true;
    await tick();
    const b = liste?.offsetWidth ?? 220;
    const h = liste?.offsetHeight ?? 200;
    const links = Math.max(8, Math.min(buendig === "links" ? r.left : r.right - b, window.innerWidth - b - 8));
    const unten = r.bottom + h + 8 > window.innerHeight && r.top - h - 8 > 0;
    lage = { links, oben: unten ? r.top - h - 4 : r.bottom + 4, unten };
    aktionen()[0]?.focus();
  }

  function schliessen(fokus = true) {
    offen = false;
    if (fokus) ausloeser?.focus();
  }

  function waehlen(e: Extract<Eintrag, { aktion: () => void }>) {
    // Erst zurück zum Auslöser: Öffnet die Aktion eine Rückfrage, kehrt der Fokus danach dorthin zurück.
    schliessen();
    e.aktion();
  }

  function tasten(e: KeyboardEvent) {
    const a = aktionen();
    const i = a.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      schliessen();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const n = e.key === "ArrowDown" ? (i + 1) % a.length : (i - 1 + a.length) % a.length;
      a[n]?.focus();
    } else if (e.key === "Home" || e.key === "End") {
      e.preventDefault();
      (e.key === "Home" ? a[0] : a[a.length - 1])?.focus();
    } else if (e.key === "Tab") {
      schliessen(false);
    }
  }

  function aussen(e: PointerEvent) {
    if (!offen) return;
    const ziel = e.target as Node;
    if (liste?.contains(ziel) || ausloeser?.contains(ziel)) return;
    schliessen(false);
  }
</script>

<svelte:window onpointerdown={aussen} onresize={() => offen && schliessen(false)} />

<button
  bind:this={ausloeser}
  class={klasse}
  aria-label={beschriftung}
  use:hinweis={offen ? undefined : (titel ?? beschriftung)}
  aria-haspopup="menu"
  aria-expanded={offen}
  disabled={aus}
  onclick={(e) => {
    e.stopPropagation();
    if (offen) schliessen();
    else oeffnen();
  }}>
  {#if knopf}{@render knopf()}{:else}<Symbol name="menue" />{/if}
</button>

{#if offen}
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div
    bind:this={liste}
    class="menue"
    class:unten={lage.unten}
    role="menu"
    aria-label={beschriftung}
    style:left="{lage.links}px"
    style:top="{lage.oben}px"
    onkeydown={tasten}>
    {#each eintraege as e, i (i)}
      {#if e.art === "trenner"}
        <div class="trenner" role="separator"></div>
      {:else if e.art === "titel"}
        <div class="titel">{e.text}</div>
      {:else}
        <button role="menuitem" class:gefahr={e.gefahr} class:gewaehlt={e.gewaehlt} disabled={e.aus} onclick={() => waehlen(e)}>
          <span class="sym">
            {#if e.gewaehlt}<Symbol name="haken" groesse={16} />{:else if e.symbol}<Symbol name={e.symbol} groesse={16} />{/if}
          </span>
          <span class="text">{e.text}{#if e.erklaerung}<span class="erklaerung">{e.erklaerung}</span>{/if}</span>
        </button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .menue {
    position: fixed;
    z-index: 45;
    min-width: 220px;
    max-width: 320px;
    max-height: min(70vh, 480px);
    overflow-y: auto;
    padding: 6px;
    background: var(--karte);
    border: 1px solid var(--linie);
    border-radius: var(--rund);
    box-shadow: var(--schatten-hoch);
    display: flex;
    flex-direction: column;
    gap: 1px;
    animation: auf 0.12s ease-out;
  }
  .menue.unten { animation-name: auf-oben; }
  @keyframes auf { from { opacity: 0; transform: translateY(-4px); } }
  @keyframes auf-oben { from { opacity: 0; transform: translateY(4px); } }
  [role="menuitem"] {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    text-align: left;
    border: none;
    background: transparent;
    border-radius: var(--rund-k);
    padding: 6px 10px 6px 8px;
    min-height: 32px;
    color: var(--text);
  }
  [role="menuitem"]:hover:not(:disabled),
  [role="menuitem"]:focus-visible { background: var(--markiert); outline: none; }
  [role="menuitem"].gefahr { color: var(--fehler); }
  [role="menuitem"].gewaehlt { font-weight: var(--halb); }
  .sym { display: inline-flex; width: 16px; color: var(--text-2); flex: none; }
  .gefahr .sym { color: inherit; }
  .text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .erklaerung { display: block; font-size: var(--gr-mini); font-weight: 400; line-height: 1.35; color: var(--text-2); white-space: normal; }
  .trenner { height: 1px; background: var(--linie); margin: 5px 4px; }
  .titel { font-size: var(--gr-zeile); font-weight: var(--halb); letter-spacing: 0.07em; text-transform: uppercase; color: var(--text-3); padding: 8px 10px 4px; }
</style>

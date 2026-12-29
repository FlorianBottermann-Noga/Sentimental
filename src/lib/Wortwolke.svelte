<script lang="ts">
  import type { Grafiken, WortArt } from "./typen";
  import { zahl } from "./format";
  import { zeigen, verbergen } from "./tippzustand.svelte";
  import Ladefehler from "./Ladefehler.svelte";

  /** `fehler`: warum die Grafiken fehlen; `erneut` versucht es noch einmal. */
  let { grafiken, fehler = "", erneut }: { grafiken: Grafiken | null; fehler?: string; erneut?: () => void } = $props();
  const woerter = $derived(grafiken?.woerter?.woerter ?? []);
  /** Überschrift und Lesehilfe wörtlich wie im Bericht. */
  const teil = $derived(grafiken?.erzaehlung?.wortwolke ?? null);
  // Eigene Hinweise beim Zeigen statt der eingebauten <title>-Texte (sonst erscheinen beide).
  const bild = $derived(grafiken?.wolke?.replace(/<title>[^<]*<\/title>/g, "") ?? null);
  /** Kleine Wolken nicht über ihre natürliche Größe hinaus aufblasen. */
  const natuerlich = $derived(Number(/viewBox="[^ ]+ [^ ]+ ([\d.]+)/.exec(bild ?? "")?.[1] ?? 0) * 1.25 || null);
  const ART: Record<WortArt, string> = { thema: "Thema", lob: "lobend", kritik: "kritisch", gemischt: "gemischt" };

  // Hell oder dunkel: dieselbe Wolke, nur andere Farben. Ohne Wahl wie die App.
  const DUNKEL = window.matchMedia("(prefers-color-scheme: dark)");
  let systemDunkel = $state(DUNKEL.matches);
  $effect(() => {
    const f = (e: MediaQueryListEvent) => (systemDunkel = e.matches);
    DUNKEL.addEventListener("change", f);
    return () => DUNKEL.removeEventListener("change", f);
  });
  let wahl: "hell" | "dunkel" | null = $state(null);
  const schema = $derived(wahl ?? (systemDunkel ? "dunkel" : "hell"));

  function tipp(e: MouseEvent) {
    const g = e.target instanceof Element ? e.target.closest("g[data-nr]") : null;
    const nr = g ? Number(g.getAttribute("data-nr")) : -1;
    const w = woerter[nr];
    if (!w || !grafiken) return verbergen();
    zeigen(e, [w.wort, grafiken.hinweise[nr] ?? "", ...(w.formen.length > 1 ? [`Formen: ${w.formen.join(", ")}`] : [])]);
  }
</script>

<section class="karte">
  <div class="kopf">
    <h2>{teil?.ueberschrift ?? "Wortwolke"}</h2>
    {#if bild}
      <div class="schalter" role="group" aria-label="Farben der Wortwolke">
        <button aria-pressed={schema === "hell"} class:an={schema === "hell"} onclick={() => (wahl = "hell")}>Hell</button>
        <button aria-pressed={schema === "dunkel"} class:an={schema === "dunkel"} onclick={() => (wahl = "dunkel")}>Dunkel</button>
      </div>
    {/if}
  </div>
  {#if teil}<p class="lesehilfe">{teil.lesehilfe}</p>{/if}
  {#if !grafiken && fehler}
    <Ladefehler text="Die Wortwolke lässt sich gerade nicht zeichnen." grund={fehler} {erneut} />
  {:else if !grafiken}
    <p class="leise-text">Einen Moment …</p>
  {:else if !bild}
    <p class="leise-text">{grafiken.beschriftung}</p>
  {:else}
    <div class="buehne buehne-{schema}">
      <div class="bild" style:max-width={natuerlich ? `${natuerlich}px` : null} role="presentation" onmousemove={tipp} onmouseleave={verbergen}>
        <!-- SVG aus dem Kern: Buchstaben als Pfade, Wörter maskiert. -->
        {@html bild}
      </div>
      {#if grafiken.legende.length}
        <!-- Die Klasse „wortwolke“ lässt die Fläche die Farben wie in der Wolke tauschen. -->
        <ul class="legende wortwolke">
          {#each grafiken.legende as l (l.klasse)}
            <li><svg viewBox="0 0 10 10" aria-hidden="true"><rect class={l.klasse} fill={l.farbe} width="10" height="10" rx="3" /></svg>{l.name}</li>
          {/each}
        </ul>
      {/if}
    </div>
    <p class="leise-text klein unterschrift">{grafiken.beschriftung}</p>

    <details class="tabellenansicht">
      <summary>Als Tabelle</summary>
      <table class="tabelle">
        <thead><tr><th>Begriff</th><th>Art</th><th class="r">Textstellen</th><th class="r">Nennungen</th><th>Formen</th></tr></thead>
        <tbody>
          {#each woerter as w (w.wort)}
            <tr><td>{w.wort}</td><td>{ART[w.art]}</td><td class="r">{zahl(w.textstellen)}</td><td class="r">{zahl(w.nennungen)}</td><td>{w.formen.join(", ")}</td></tr>
          {/each}
        </tbody>
      </table>
    </details>
  {/if}
</section>

<style>
  .lesehilfe { font-size: var(--gr-klein); color: var(--text-2); margin-top: var(--a1); max-width: 70ch; text-wrap: pretty; }
  .kopf { display: flex; align-items: baseline; justify-content: space-between; gap: var(--a3); flex-wrap: wrap; }
  .schalter { display: inline-flex; gap: 2px; padding: 2px; border-radius: 999px; background: var(--markiert); }
  .schalter button { border: 0; background: none; padding: 3px 12px; border-radius: 999px; font-size: var(--gr-mini); font-weight: var(--halb); color: var(--text-2); }
  .schalter button:hover:not(:disabled) { color: var(--text); }
  .schalter button.an { background: var(--karte); color: var(--text); box-shadow: var(--schatten); }
  .buehne { margin: var(--a4) 0 var(--a3); padding: var(--a5) var(--a5) var(--a4); border-radius: var(--rund-g); transition: background 0.2s; }
  .bild { margin: 0 auto; }
  .bild :global(svg) { display: block; width: 100%; height: auto; max-height: 520px; }
  .legende { justify-content: center; margin: var(--a4) 0 0; }
  .legende li { display: flex; align-items: center; color: var(--ww-legende); }
  .legende svg { width: 10px; height: 10px; margin-right: 6px; }
  .unterschrift { text-align: center; }
</style>

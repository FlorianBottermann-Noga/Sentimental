<script lang="ts">
  // Die gemessene Güte eines Verfahrens als kleiner Balken: Trefferquote mit 95-%-Intervall, die
  // beiden Schwellen der App (75 % vorläufig, 80 % Ziel) und die Stufe, die daraus folgt.
  import type { Kurzguete } from "./typen";
  import { intervall, prozent } from "./format";
  import Symbol from "./Symbol.svelte";
  import { hinweis } from "./tippzustand.svelte";

  let { guete, aktualisiert = false, ungemessen = "Nicht geprüft" }: { guete: Kurzguete | null; aktualisiert?: boolean; ungemessen?: string } = $props();

  const URTEIL = { belastbar: "belastbar", vorlaeufig: "vorläufig", vorschau: "Vorschau" } as const;
  const erklaerung = $derived.by(() => {
    if (!guete) return "";
    const offen = guete.gesamt - guete.anzahl;
    const strittig = offen > 0 ? ` Bei ${offen} der ${guete.gesamt} Texte blieb es strittig (Urteil bei ${prozent(guete.abdeckung)}).` : "";
    return `Stimmt bei ${prozent(guete.trefferquote)} der ${guete.anzahl} entschiedenen Texte mit dem Urteil der Fachleute überein (${guete.datensatz}), 95-%-Intervall (${intervall(guete.unten, guete.oben)}).${strittig} Belastbar ab 80 % mit unterer Grenze ab 75 %, vorläufig ab 75 %.`;
  });
</script>

{#if guete && !aktualisiert}
  <div class="guete" use:hinweis={erklaerung}>
    <span class="beschriftung">Trefferquote im Test</span>
    <span class="balken" aria-hidden="true">
      <span class="spanne" style:left="{guete.unten * 100}%" style:width="{(guete.oben - guete.unten) * 100}%"></span>
      <span class="schwelle" style:left="75%"></span>
      <span class="schwelle ziel" style:left="80%"></span>
      <span class="wert {guete.stufe}" style:left="{guete.trefferquote * 100}%"></span>
    </span>
    <span class="zahl">{prozent(guete.trefferquote)}</span>
    <span class="urteil {guete.stufe}">{URTEIL[guete.stufe]}</span>
    <span class="unsichtbar">{erklaerung}</span>
  </div>
  {#if guete.abdeckung < 1}
    <p class="leise">Urteilt bei {prozent(guete.abdeckung)} der Texte; die übrigen zeigt es ehrlich als strittig.</p>
  {/if}
  {#if guete.stufe !== "belastbar" || guete.schwaeche}
    <p class="warnung" class:vorlaeufig={guete.stufe === "vorlaeufig"} role="note">
      <Symbol name="warnung" groesse={14} />
      <span>
        {guete.schwaeche ? `${guete.schwaeche} ` : ""}{guete.stufe === "vorlaeufig"
          ? "Knapp unter dem Ziel von 80 %: Analysen damit gelten als vorläufig."
          : guete.stufe === "vorschau"
            ? "Unter dem Standard der App: Analysen damit gelten als Vorschau."
            : ""}
      </span>
    </p>
  {/if}
{:else}
  <p class="ungemessen">
    <Symbol name="info" groesse={14} />
    <span>{aktualisiert ? "Neuere Fassung, noch nicht geprüft" : ungemessen}: Analysen damit gelten als Vorschau.</span>
  </p>
{/if}

<style>
  /* In schmalen Karten rutscht das Urteil in die nächste Zeile, statt über den Rand zu ragen. */
  .guete { position: relative; display: flex; flex-wrap: wrap; align-items: center; column-gap: var(--a2); row-gap: 2px; font-size: var(--gr-mini); color: var(--text-2); }
  .beschriftung { white-space: nowrap; }
  .balken { position: relative; flex: 1 1 64px; height: 6px; border-radius: 3px; background: var(--linie); min-width: 64px; }
  .spanne { position: absolute; top: 0; bottom: 0; border-radius: 3px; background: var(--text-3); opacity: 0.35; }
  .wert { position: absolute; top: -3px; width: 3px; height: 12px; margin-left: -1.5px; border-radius: 2px; background: var(--fehler); }
  /* Kein Grün: Grün heißt in der App „Lob“. */
  .wert.belastbar { background: var(--text); }
  .wert.vorlaeufig { background: var(--warn-text); }
  .schwelle { position: absolute; top: -2px; bottom: -2px; width: 1px; background: var(--text-3); opacity: 0.5; }
  .schwelle.ziel { opacity: 0.9; }
  .zahl { font-variant-numeric: tabular-nums; font-weight: var(--halb); color: var(--text); }
  .urteil { white-space: nowrap; color: var(--fehler); }
  .urteil.belastbar { color: var(--text); font-weight: var(--halb); }
  .urteil.vorlaeufig { color: var(--warn-text); }
  .leise { margin: 0; font-size: var(--gr-mini); color: var(--text-2); }
  .warnung, .ungemessen { display: flex; gap: 6px; align-items: flex-start; margin: 0; font-size: var(--gr-mini); line-height: 1.45; }
  .warnung { color: var(--fehler); }
  .warnung.vorlaeufig { color: var(--warn-text); }
  .warnung :global(svg), .ungemessen :global(svg) { flex: none; margin-top: 1px; }
  .ungemessen { color: var(--text-2); }
  .unsichtbar { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>

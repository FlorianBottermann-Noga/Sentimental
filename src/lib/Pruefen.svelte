<script lang="ts">
  // Das Training für eine Analyse: strittige Stellen entscheiden und Stichproben blind
  // abgleichen, ohne Übungskarten. Oben steht, was das für diese Analyse heißt.
  import { onMount } from "svelte";
  import { api, fehlertext } from "./api";
  import type { Projekt, PruefStand, Spielfortschritt } from "./typen";
  import { NAME, analyseAktuell, istStrittig, zahl } from "./format";
  import Karten from "./Karten.svelte";

  let {
    projekt,
    stufe = null,
    geaendert,
    fortschritt,
  }: { projekt: Projekt; stufe?: number | null; geaendert: (p: Projekt) => void; fortschritt: (f: Spielfortschritt) => void } = $props();

  const analyse = $derived(projekt.analyse!);
  const aktuell = $derived(analyseAktuell(projekt));
  let stand = $state<PruefStand | null>(null);
  let fehler = $state("");

  async function standLaden() {
    try {
      stand = await api.pruefungStand(projekt.id);
    } catch (e) {
      fehler = fehlertext(e);
    }
  }
  onMount(standLaden);

  function neu(p: Projekt) {
    geaendert(p);
    standLaden();
  }

  /** Strittige Stellen dieser Analyse: noch offen, von dir, mit deinen Beispielen. */
  const strittig = $derived.by(() => {
    let offen = 0, du = 0, beispiele = 0;
    for (const x of analyse.abschnitte) {
      if (x.entscheid?.von === "du") du++;
      else if (x.entscheid?.von === "beispiele") beispiele++;
      else if (istStrittig(x)) offen++;
    }
    return { offen, du, beispiele };
  });
  const u = $derived(stand?.uebereinstimmung ?? null);
</script>

<div class="pruefen">
  <section class="karte stand">
    {#if u}
      <p class="gross">Übereinstimmung mit dir: <strong>{zahl(u.gleich)} von {zahl(u.geprueft)}</strong></p>
      <p class="klein">{stand?.satz}</p>
      {#if u.abweichungen[0]}
        <p class="klein leise-text">Häufigste Abweichung: du „{NAME[u.abweichungen[0].hand]}“, App „{NAME[u.abweichungen[0].verfahren]}“ ({u.abweichungen[0].anzahl}×)</p>
      {/if}
      {#if u.kleineStichprobe}<p class="klein leise-text">Ab 30 Abgleichen wird der Wert verlässlicher.</p>{/if}
    {:else}
      <p class="gross">Wie gut passt die App zu deinem Maßstab?</p>
      <p class="klein leise-text">Freiwillig: Bewerte Stellen selbst, ohne das Ergebnis der App zu sehen. Danach zeigt sie, was sie sagt. Die Übereinstimmung steht im Bericht; sie ersetzt nicht die Messung gegenüber Fachleuten.</p>
    {/if}
    {#if strittig.offen || strittig.du || strittig.beispiele}
      <p class="klein">
        Strittige Stellen: {zahl(strittig.offen)} offen{#if strittig.du}, {zahl(strittig.du)} von dir entschieden{/if}{#if strittig.beispiele}, {zahl(strittig.beispiele)} mit deinen Beispielen{/if}.
        <span class="leise-text">Entschiedene Stellen zählen in den Anteilen mit, aber nicht zur gemessenen Trefferquote.</span>
      </p>
    {/if}
  </section>

  {#if fehler}<p class="fehler klein" role="alert">{fehler}</p>{/if}

  {#key projekt.id + analyse.erstellt}
    <Karten nur={projekt.id} {stufe} geaendert={neu} {fortschritt}>
      {#snippet leer()}
        <section class="karte">
          {#if !aktuell}
            <p>Die Quellen haben sich seit der Analyse geändert. Analysiere neu, dann geht es hier weiter.</p>
          {:else}
            <p>In dieser Analyse ist alles entschieden und abgeglichen. Danke!</p>
            <p class="klein leise-text">Im Training in der Seitenleiste gibt es Karten aus allen Analysen und Übungskarten.</p>
          {/if}
        </section>
      {/snippet}
    </Karten>
  {/key}
</div>

<style>
  .pruefen { display: flex; flex-direction: column; gap: var(--a4); max-width: 780px; }
  .stand { display: flex; flex-direction: column; gap: var(--a1); }
  .gross { font-size: var(--gr-h2); }
  .fehler { color: var(--fehler); }
</style>

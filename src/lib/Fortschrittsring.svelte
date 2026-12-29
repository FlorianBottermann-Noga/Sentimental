<script lang="ts">
  // Ring für das Tagesziel des Trainings: Spur, gefüllter Bogen, voll mit Haken.
  let { wert, ziel, groesse = 18, beschriftung = "" }: { wert: number; ziel: number; groesse?: number; beschriftung?: string } = $props();

  const anteil = $derived(ziel > 0 ? Math.min(1, wert / ziel) : 0);
  const voll = $derived(anteil >= 1);
  // Strich und Radius im Raster 24 × 24; der Bogen beginnt oben und läuft im Uhrzeigersinn.
  const R = 9.5;
  const UMFANG = 2 * Math.PI * R;
</script>

<svg viewBox="0 0 24 24" width={groesse} height={groesse} role={beschriftung ? "img" : undefined} aria-label={beschriftung || undefined} aria-hidden={beschriftung ? undefined : "true"} class:voll>
  <circle class="spur" cx="12" cy="12" r={R} />
  {#if anteil > 0}
    <circle class="bogen" cx="12" cy="12" r={R} stroke-dasharray="{UMFANG * anteil} {UMFANG}" transform="rotate(-90 12 12)" />
  {/if}
  {#if voll}
    <path class="haken" d="m8 12.3 2.8 2.8L16.2 9.6" />
  {/if}
</svg>

<style>
  svg { flex: none; display: block; }
  circle { fill: none; stroke-width: 2.6; }
  .spur { stroke: var(--linie); }
  .bogen { stroke: var(--akzent); stroke-linecap: round; transition: stroke-dasharray 0.4s ease; }
  /* Kein Grün: Grün heißt in der App „Lob“. */
  .haken { fill: none; stroke: var(--akzent); stroke-width: 2.4; stroke-linecap: round; stroke-linejoin: round; }
  @media (prefers-reduced-motion: reduce) { .bogen { transition: none; } }
</style>

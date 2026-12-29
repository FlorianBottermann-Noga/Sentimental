<script lang="ts">
  /** Etwas ließ sich nicht laden: was, warum, und ein neuer Versuch. */
  let { text, grund, erneut }: { text: string; grund: string; erneut?: () => void } = $props();
</script>

<div class="ladefehler" role="alert">
  <p>{text}</p>
  <p class="klein leise-text grund">{grund}</p>
  {#if erneut}<button onclick={erneut}>Erneut versuchen</button>{/if}
</div>

<style>
  .ladefehler { display: flex; flex-direction: column; align-items: flex-start; gap: var(--a2); }
  .grund { white-space: pre-line; overflow-wrap: anywhere; }
</style>

<script lang="ts">
  import { tipp, verbergen } from "./tippzustand.svelte";

  /** Als Popover liegt der Hinweis auch über offenen Dialogen. Ohne Popover (ältere WebViews) bleibt er ein festes Element. */
  function nachOben(el: HTMLElement) {
    el.showPopover?.();
  }
</script>

<!-- Der Hinweis steht fest am Fenster: Beim Scrollen würde er neben seinem Element stehen. -->
<svelte:window onscrollcapture={verbergen} onblur={verbergen} />

{#if tipp.sichtbar}
  <div class="tipp" role="tooltip" popover="manual" use:nachOben style:left="{tipp.x}px" style:top="{tipp.y}px">
    {#each tipp.zeilen as z, i (i)}
      <div class:kopf={i === 0 && tipp.zeilen.length > 1}>{z}</div>
    {/each}
  </div>
{/if}

<style>
  .kopf { font-weight: var(--halb); }
</style>

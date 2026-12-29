<script lang="ts">
  /**
   * Rückfrage vor etwas, das sich nicht rückgängig machen lässt. Die Regel der App: Was von
   * diesem Rechner gelöscht oder verworfen wird, fragt vorher hier nach. Ein natives <dialog>
   * hält den Fokus im Fenster und gibt ihn danach an den Auslöser zurück.
   */
  import { onMount } from "svelte";

  let {
    titel,
    text,
    ja,
    gefahr = true,
    fertig,
  }: {
    /** Was geschieht, mit Art und Name: „Analyse „X“ löschen?“ */
    titel: string;
    text: string;
    /** Aufschrift des bestätigenden Knopfs, etwa „Löschen“. */
    ja: string;
    gefahr?: boolean;
    fertig: (bestaetigt: boolean) => void;
  } = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let abbrechenKnopf: HTMLButtonElement | undefined = $state();

  onMount(() => {
    dialog?.showModal();
    abbrechenKnopf?.focus();
  });

  function schliessen(bestaetigt: boolean) {
    // Erst schließen, dann melden: `close` gibt den Fokus an den Auslöser zurück.
    dialog?.close();
    fertig(bestaetigt);
  }
</script>

<!-- Der Dialog hat keinen eigenen Innenabstand: Ein Klick auf ihn selbst traf die Abdunklung. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dialog}
  class="dialog bestaetigen"
  role="alertdialog"
  aria-labelledby="bestaetigen-titel"
  aria-describedby="bestaetigen-text"
  oncancel={(e) => (e.preventDefault(), schliessen(false))}
  onclick={(e) => e.target === e.currentTarget && schliessen(false)}
>
  <div class="inhalt">
    <h2 id="bestaetigen-titel">{titel}</h2>
    <p id="bestaetigen-text" class="leise-text">{text}</p>
    <div class="dialog-knoepfe">
      <button bind:this={abbrechenKnopf} class="leise" onclick={() => schliessen(false)}>Abbrechen</button>
      <button class={gefahr ? "gefahr" : "haupt"} onclick={() => schliessen(true)}>{ja}</button>
    </div>
  </div>
</dialog>

<style>
  .bestaetigen { --dialog-breite: 440px; }
  .inhalt { display: flex; flex-direction: column; gap: var(--a4); padding: var(--a5); }
  h2, p { overflow-wrap: anywhere; }
</style>

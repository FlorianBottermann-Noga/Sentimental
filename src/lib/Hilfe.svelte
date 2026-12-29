<script lang="ts">
  import { oeffnen } from "./dialog";
  import Symbol from "./Symbol.svelte";
  import { hinweis } from "./tippzustand.svelte";
  // Das Handbuch in der App. Quelle ist `docs/HANDBUCH.md`, damit es nur eine Fassung gibt.
  import { onMount } from "svelte";
  import handbuch from "../../docs/HANDBUCH.md?raw";
  import { bloecke } from "./handbuch";

  let { fertig }: { fertig: () => void } = $props();

  const inhalt = bloecke(handbuch);
  const titel = inhalt.find((b) => b.art === "titel" && b.ebene === 1);
  const abschnitte = inhalt.filter((b) => b.art === "titel" && b.ebene === 2).map((b) => (b.art === "titel" ? b.text : ""));
  const anker = (text: string) => `hilfe-${abschnitte.indexOf(text)}`;

  let dialog: HTMLDialogElement | undefined = $state();
  onMount(() => oeffnen(dialog));

  function springen(text: string) {
    document.getElementById(anker(text))?.scrollIntoView({ behavior: "smooth", block: "start" });
  }
  function schliessen() {
    dialog?.close();
    fertig();
  }
</script>

<dialog bind:this={dialog} class="dialog hoch" oncancel={(e) => (e.preventDefault(), schliessen())} aria-labelledby="hilfe-titel">
  <header>
    <h2 id="hilfe-titel">{titel?.art === "titel" ? titel.text : "Handbuch"}</h2>
    <button class="symbol" onclick={schliessen} aria-label="Handbuch schließen" use:hinweis={"Schließen (Esc)"}><Symbol name="schliessen" /></button>
  </header>
  <nav aria-label="Inhalt">
    {#each abschnitte as a (a)}
      <button class="chip klein" onclick={() => springen(a)}>{a}</button>
    {/each}
  </nav>
  <div class="text">
    <div class="spalte">
      {#each inhalt as b, i (i)}
        {#if b.art === "titel" && b.ebene === 2}
          <h3 id={anker(b.text)}>{b.text}</h3>
        {:else if b.art === "titel" && b.ebene === 3}
          <h4>{b.text}</h4>
        {:else if b.art === "absatz"}
          <p>
            {#each b.stuecke as s, j (j)}{#if s.fett}<strong>{s.text}</strong>{:else if s.code}<code>{s.text}</code>{:else}{s.text}{/if}{/each}
          </p>
        {:else if b.art === "liste"}
          <svelte:element this={b.nummeriert ? "ol" : "ul"}>
            {#each b.punkte as punkt, j (j)}
              <li>{#each punkt as s, k (k)}{#if s.fett}<strong>{s.text}</strong>{:else if s.code}<code>{s.text}</code>{:else}{s.text}{/if}{/each}</li>
            {/each}
          </svelte:element>
        {/if}
      {/each}
    </div>
  </div>
</dialog>

<style>
  dialog { --dialog-breite: 700px; }
  header { display: flex; justify-content: space-between; align-items: center; padding: var(--a4) var(--a5) var(--a2); }
  nav { display: flex; flex-wrap: wrap; gap: 6px; padding: 0 var(--a5) var(--a3); border-bottom: 1px solid var(--linie); }
  .chip { border-radius: 999px; padding: var(--a1) 10px; font-size: var(--gr-klein); }
  .text { overflow-y: auto; padding: var(--a2) var(--a5) var(--a6); line-height: 1.6; }
  .spalte { max-width: 72ch; }
  h3 { margin: var(--a5) 0 6px; font-size: var(--gr-h2); scroll-margin-top: var(--a3); }
  h4 { margin: var(--a4) 0 var(--a1); font-size: var(--gr-h3); }
  p { margin: var(--a2) 0; }
  ul, ol { margin: var(--a2) 0; padding-left: 22px; }
  li { margin: var(--a1) 0; }
  code { font-size: 0.92em; background: var(--flaeche); border-radius: 4px; padding: 1px 4px; overflow-wrap: anywhere; }
</style>

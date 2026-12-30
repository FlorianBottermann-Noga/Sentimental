<script lang="ts">
  import { oeffnen } from "./dialog";
  import Symbol from "./Symbol.svelte";
  import { hinweis } from "./tippzustand.svelte";
  // Über die App: Fassung, Lizenz, Modelle und die Lizenzen aller eingebauten Bausteine anderer Urheber.
  import { onMount } from "svelte";
  import lizenztext from "../../LICENSE.md?raw";
  import { api, fehlertext } from "./api";
  import type { AbschriftStand, Baustein, Drittanbieter, ModellStand } from "./typen";

  let {
    programm,
    modell,
    abschrift,
    fertig,
  }: { programm: string; modell: ModellStand | null; abschrift: AbschriftStand | null; fertig: () => void } = $props();

  const ARTEN: { art: Baustein["art"]; titel: string }[] = [
    { art: "C/C++", titel: "Bibliotheken in C und C++" },
    { art: "Daten", titel: "Eingebaute Daten und Schriften" },
    { art: "Rust", titel: "Rust-Bausteine" },
    { art: "JavaScript", titel: "Bausteine der Oberfläche" },
  ];

  let hinweise: Drittanbieter | null = $state(null);
  let fehler = $state("");
  let suche = $state("");
  let offen: Record<string, boolean> = $state({});
  let dialog: HTMLDialogElement | undefined = $state();

  onMount(() => {
    oeffnen(dialog);
    api
      .drittanbieter()
      .then((json) => (hinweise = JSON.parse(json) as Drittanbieter))
      .catch((e) => (fehler = fehlertext(e)));
  });

  const gefiltert = $derived.by(() => {
    const s = suche.trim().toLowerCase();
    const alle = hinweise?.bausteine ?? [];
    return s ? alle.filter((b) => `${b.name} ${b.lizenz}`.toLowerCase().includes(s)) : alle;
  });
  const modelle = $derived([
    ...(modell?.katalog ?? []).map((k) => ({ name: k.modell.name, art: `Sprachmodell von ${k.modell.hersteller}`, lizenz: k.modell.lizenz, vorhanden: k.geladen })),
    ...(modell?.geladen ?? []).filter((g) => g.herkunft === "eigen").map((g) => ({ name: g.name, art: "eigene Modelldatei", lizenz: "laut Datei", vorhanden: true })),
    ...(abschrift?.katalog ?? []).map((k) => ({ name: k.modell.name, art: "Abschriftmodell", lizenz: k.modell.lizenz, vorhanden: k.vorhanden })),
  ]);
  const schluessel = (b: Baustein) => `${b.art}:${b.name}@${b.version}`;
  const anzahl = (n: number) => (n === 1 ? "1 Baustein" : `${n.toLocaleString("de-DE")} Bausteine`);

  function schliessen() {
    dialog?.close();
    fertig();
  }
</script>

<dialog bind:this={dialog} class="dialog hoch" oncancel={(e) => (e.preventDefault(), schliessen())} aria-labelledby="ueber-titel">
  <header>
    <div>
      <h2 id="ueber-titel">{programm}</h2>
      <p class="leise-text klein">© 2026 Florian Bottermann-Noga · frei für nichtkommerzielle Nutzung</p>
    </div>
    <button class="symbol" onclick={schliessen} aria-label="Schließen" use:hinweis={"Schließen (Esc)"}><Symbol name="schliessen" /></button>
  </header>

  <div class="text">
    <p>Die Analyse läuft vollständig auf diesem Rechner. Ins Internet geht die App nur, wenn du eine Webseite holst, ein Modell lädst oder es auf Updates prüfst.</p>

    <h3>Lizenz</h3>
    <p>
      Frei für nichtkommerzielle Nutzung: privat, in Schulen, Hochschulen und Forschung, in gemeinnützigen Organisationen und Behörden. Für kommerzielle
      Nutzung frag vorher per E-Mail an <span class="adresse">mail@bottermann-noga.com</span>.
    </p>
    <p>
      Der Quelltext liegt unter <span class="adresse">github.com/FlorianBottermann-Noga/Sentimental</span>. Er ist einsehbar, damit sich nachprüfen lässt, was die App tut, aber nicht „Open Source“: Auch für ihn gilt diese Lizenz.
    </p>
    <details>
      <summary><span class="name">PolyForm Noncommercial License 1.0.0</span> <span class="lizenz">Lizenztext, englisch</span></summary>
      <pre>{lizenztext}</pre>
    </details>

    <h3>Haftungsausschluss</h3>
    <p>
      Die App ist nach bestem Wissen und Gewissen entwickelt, getestet und optimiert, auch mit Hilfe von künstlicher Intelligenz. Trotzdem kann der Code Fehler
      enthalten. Du nutzt sie auf eigenes Risiko. Auswertungen sind Einschätzungen und können falsch sein.
    </p>
    <p>
      Die App ist kostenlos und kommt ohne Gewähr. Die Haftung ist ausgeschlossen, soweit das Gesetz das zulässt, nicht aber bei Vorsatz und grober
      Fahrlässigkeit, bei Verletzung von Leben, Körper oder Gesundheit, für arglistig verschwiegene Mängel sowie nach dem Produkthaftungsgesetz und anderen
      zwingenden Vorschriften.
    </p>

    <h3>Modelle</h3>
    <p class="leise-text klein">Die Modelle gehören nicht zur App. Sie werden bei Bedarf von huggingface.co geladen, vom Hersteller selbst oder in der Fassung der Entwickler von llama.cpp und whisper.cpp, mit denen die App rechnet. Sie stehen unter den Lizenzen ihrer Urheber. Für eigene Modelldateien gilt die Lizenz, unter der du sie bekommen hast.</p>
    <ul class="modelle">
      {#each modelle as m (m.name)}
        <li><strong>{m.name}</strong> <span class="leise-text">· {m.art} · Lizenz {m.lizenz}{m.vorhanden ? " · geladen" : ""}</span></li>
      {/each}
    </ul>

    <h3>Bausteine anderer Urheber</h3>
    {#if fehler}
      <p class="fehler klein" role="alert">{fehler}</p>
    {:else if !hinweise}
      <p class="leise-text klein">Wird geladen …</p>
    {:else}
      <p class="leise-text klein">
        In der App stecken {anzahl(hinweise.bausteine.length)} anderer Urheber. Ihre Lizenzen erlauben die Nutzung in dieser App; hier stehen ihre Lizenztexte und wo ihr Quelltext liegt.
      </p>
      <input class="suche" type="search" bind:value={suche} placeholder="Baustein oder Lizenz suchen" aria-label="Baustein oder Lizenz suchen" />
      {#each ARTEN as a (a.art)}
        {@const teil = gefiltert.filter((b) => b.art === a.art)}
        {#if teil.length}
          <h4>{a.titel} <span class="leise-text">({teil.length})</span></h4>
          <div class="liste">
            {#each teil as b (schluessel(b))}
              {@const k = schluessel(b)}
              <details bind:open={offen[k]}>
                <summary><span class="name">{b.name}</span> <span class="leise-text">{b.version}</span> <span class="lizenz">{b.lizenz}</span></summary>
                {#if offen[k]}
                  <p class="klein">Quelltext: <span class="adresse">{b.quelle}</span></p>
                  {#if b.ersatz}
                    <p class="klein leise-text">Die Quelle bringt keine eigene Lizenzdatei mit; hier steht der Standardtext ihrer Lizenz.</p>
                  {/if}
                  {#each b.texte as t (t)}
                    <pre>{hinweise.texte[t]}</pre>
                  {/each}
                {/if}
              </details>
            {/each}
          </div>
        {/if}
      {:else}
        <p class="leise-text klein">Nichts gefunden.</p>
      {/each}
    {/if}
  </div>
</dialog>

<style>
  dialog { --dialog-breite: 760px; }
  header { display: flex; justify-content: space-between; align-items: flex-start; gap: var(--a3); padding: var(--a4) var(--a5) var(--a3); border-bottom: 1px solid var(--linie); }
  header p { margin: var(--a1) 0 0; }
  .text { overflow-y: auto; padding: var(--a2) var(--a5) var(--a6); line-height: 1.5; }
  h3 { margin: var(--a5) 0 var(--a1); font-size: var(--gr-h3); }
  h4 { margin: var(--a4) 0 var(--a2); font-size: var(--gr-text); }
  p { margin: 6px 0; }
  .modelle { margin: 6px 0; padding-left: 20px; }
  .suche { width: 100%; margin: var(--a2) 0 var(--a1); }
  .liste { display: flex; flex-direction: column; }
  details { border-bottom: 1px solid var(--linie); padding: 6px 2px; }
  summary { cursor: pointer; display: flex; flex-wrap: wrap; gap: 6px; align-items: baseline; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  summary::before { content: "›"; display: inline-block; width: 10px; color: var(--text-3); transition: transform 0.15s; }
  details[open] > summary::before { transform: rotate(90deg); }
  .name { font-weight: var(--halb); overflow-wrap: anywhere; }
  .lizenz { margin-left: auto; font-size: var(--gr-mini); color: var(--text-2); }
  .adresse { overflow-wrap: anywhere; user-select: text; }
  pre { white-space: pre-wrap; overflow-wrap: anywhere; font-size: var(--gr-mini); background: var(--flaeche); border-radius: var(--rund-k); padding: 10px 12px; margin: 6px 0; max-height: 320px; overflow-y: auto; user-select: text; }
  .fehler { color: var(--fehler); }
</style>

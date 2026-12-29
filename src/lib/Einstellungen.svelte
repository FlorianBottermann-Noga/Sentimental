<script lang="ts">
  // Einstellungen: Sprachmodelle verwalten (Sorgfaltsmodus laden, aktualisieren, löschen; eigene Datei),
  // Abschrift von Audio und Video, Hilfe und „Über die App“.
  import Modellguete from "./Modellguete.svelte";
  import Modellwahl from "./Modellwahl.svelte";
  import Symbol from "./Symbol.svelte";
  import { modelle, aktivieren, loeschen, aktivesVerfahren } from "./modelle.svelte";
  import { datum, groesse, istSorgfalt } from "./format";
  import { fensterOffen } from "./dialog";
  import { hinweis } from "./tippzustand.svelte";
  import type { AbschriftStand, GeladenesModell } from "./typen";

  let {
    programm,
    abschrift,
    abschriftOeffnen,
    hilfe,
    ueber,
    bestaetigen,
    schliessen,
  }: {
    programm: string;
    abschrift: AbschriftStand | null;
    abschriftOeffnen: () => void;
    hilfe: () => void;
    ueber: () => void;
    /** Rückfrage vor dem Löschen (App.svelte zeigt sie). */
    bestaetigen: (titel: string, text: string, ja: string, weiter: () => void) => void;
    schliessen: () => void;
  } = $props();

  const stand = $derived(modelle.stand);
  const aktiv = $derived(aktivesVerfahren(stand));
  const beschaeftigt = $derived(!!stand?.arbeit);
  /** Eigene und frühere Modelle (nicht Teil des Sorgfaltsmodus). */
  const weitere = $derived(stand?.geladen.filter((g) => !g.katalog) ?? []);
  const abschriftModell = $derived(abschrift?.katalog.find((k) => k.modell.kennung === abschrift?.gewaehlt)?.modell ?? null);

  function loeschenFragen(g: GeladenesModell) {
    if (!stand) return;
    const datei = g.herkunft === "eigen" ? " Die Kopie in der App wird gelöscht, deine Originaldatei bleibt." : " Du kannst es jederzeit neu laden.";
    const rest = weitere.filter((x) => x.kennung !== g.kennung);
    let folge = "";
    if (g.katalog) {
      folge = " Ohne dieses Modell ist der Sorgfaltsmodus nicht nutzbar, bis du es neu lädst.";
      if (stand.sorgfalt.aktiv) folge += rest[0] ? ` Danach ist ${rest[0].name} aktiv.` : " Danach ist kein Modell mehr aktiv.";
    } else if (g.aktiv) {
      folge = stand.sorgfalt.bereit ? " Es ist gerade aktiv; danach ist der Sorgfaltsmodus aktiv." : rest[0] ? ` Es ist gerade aktiv; danach ist ${rest[0].name} aktiv.` : " Es ist gerade aktiv; danach ist kein Modell mehr aktiv.";
    }
    bestaetigen(`Modell „${g.name}“ löschen?`, `Die Modelldatei (${groesse(g.bytes)}) und alle zugehörigen Dateien werden von diesem Rechner entfernt.${datei}${folge}`, "Löschen", () => loeschen(g));
  }

</script>

<div class="einstellungen">
  <header class="kopf">
    <h1>Einstellungen</h1>
    <button class="symbol" onclick={schliessen} aria-label="Einstellungen schließen" use:hinweis={"Schließen (Esc)"}><Symbol name="schliessen" /></button>
  </header>

  <section aria-labelledby="e-modell">
    <h2 id="e-modell"><Symbol name="modell" groesse={18} /> Sprachmodell</h2>
    <p class="leise-text klein einleitung">
      {aktiv && !istSorgfalt(aktiv) ? aktiv.name : "Der Sorgfaltsmodus"} bewertet deine Texte, Textstelle für Textstelle, mit wörtlichem Beleg. Alles läuft nur auf diesem Rechner. Womit eine
      Analyse entstanden ist, steht in ihrem Bericht.
    </p>

    {#if stand}
      <Modellwahl {stand} verwalten {loeschenFragen} />

      {#if weitere.length}
        <h3>Weitere Modelle</h3>
        <ul class="geladen" aria-label="Weitere Modelle">
          {#each weitere as g (g.kennung)}
            {@const fehler = modelle.fehler?.kennung === g.kennung ? modelle.fehler.text : ""}
            <li class="modell" class:aktiv={g.aktiv}>
              <div class="zeile">
                <span class="punkt" class:an={g.aktiv} aria-hidden="true"></span>
                <div class="name">
                  <strong>{g.name}</strong>
                  {#if g.aktiv}<span class="marke an">Aktiv</span>{/if}
                  <span class="marke">{g.herkunft === "eigen" ? "Eigene Datei" : "Frühere Fassung der App"}</span>
                </div>
                <div class="knoepfe">
                  {#if !g.aktiv}
                    <button class="klein" onclick={() => aktivieren(g.kennung, g.name)} disabled={beschaeftigt}>Aktivieren</button>
                  {/if}
                  <button class="symbol klein" onclick={() => loeschenFragen(g)} disabled={beschaeftigt} aria-label="{g.name} löschen" use:hinweis={"Löschen"}><Symbol name="papierkorb" groesse={17} /></button>
                </div>
              </div>
              <p class="fakten mini">
                {groesse(g.bytes)} · {g.herkunft === "eigen" ? "eingebunden" : "geladen"} am {datum(g.seit)} · {g.herkunft === "eigen"
                  ? "Eigene Dateien aktualisiert die App nicht."
                  : "Die App bietet dieses Modell nicht mehr an."}
              </p>
              <Modellguete guete={g.guete} />
              {#if fehler}<p class="fehler mini" role="alert">{fehler}</p>{/if}
            </li>
          {/each}
        </ul>
      {/if}
      {#if !aktiv && (stand.sorgfalt.bereit || weitere.length)}
        <p class="hinweis klein" role="note">Kein Modell ist aktiv. Aktiviere {stand.sorgfalt.bereit ? "den Sorgfaltsmodus" : "eines"}, um zu analysieren.</p>
      {/if}
      <p class="mini leise-text fussnote">
        Gemma 4 kommt von Google selbst, Qwen3.6 in der Fassung von ggml-org, den Entwicklern der eingebauten Laufzeit llama.cpp; beide von Hugging Face, in einer festen Fassung mit Prüfsumme (SHA-256),
        unter Apache-2.0. Die Trefferquote stammt aus der Messung der App an 231 deutschen Tweets, bei denen sich die Fachleute einig waren (PotTS); eine aktualisierte oder eigene Datei ist nicht geprüft.
      </p>
    {:else}
      <p class="leise-text klein">Der Stand der Modelle lässt sich gerade nicht lesen.</p>
    {/if}
  </section>

  <section aria-labelledby="e-abschrift">
    <h2 id="e-abschrift"><Symbol name="mikrofon" groesse={18} /> Abschrift von Audio und Video</h2>
    <div class="reihe">
      <p class="klein">
        {#if abschriftModell}
          Gewählt: <strong>{abschriftModell.name}</strong>. Aufnahmen werden auf diesem Rechner abgeschrieben.
        {:else}
          Noch kein Abschriftmodell geladen. Es wird gebraucht, sobald du eine Aufnahme hinzufügst.
        {/if}
      </p>
      <button class="klein" onclick={abschriftOeffnen} disabled={!abschrift}>Abschriftmodelle verwalten …</button>
    </div>
  </section>

  <section aria-labelledby="e-hilfe">
    <h2 id="e-hilfe"><Symbol name="hilfe" groesse={18} /> Hilfe und Info</h2>
    <div class="reihe">
      <p class="klein">Das Handbuch erklärt jeden Schritt, die Zahlen im Bericht und die Grenzen der Methode.</p>
      <button class="klein" onclick={hilfe}>Handbuch öffnen <span class="taste">F1</span></button>
    </div>
    <div class="reihe">
      <p class="klein">{programm} · © 2026 Florian Bottermann-Noga · frei für nichtkommerzielle Nutzung</p>
      <button class="klein" onclick={ueber}>Über die App und Lizenzen …</button>
    </div>
  </section>
</div>

<svelte:window onkeydown={(e) => e.key === "Escape" && !fensterOffen() && schliessen()} />

<style>
  .einstellungen { display: flex; flex-direction: column; gap: var(--a6); max-width: 920px; }
  .kopf { display: flex; align-items: center; justify-content: space-between; gap: var(--a3); }
  .kopf h1 { margin: 0; font-size: var(--gr-titel); }
  section { display: flex; flex-direction: column; gap: var(--a3); }
  h2 { display: flex; align-items: center; gap: var(--a2); margin: 0; font-size: var(--gr-h2); }
  h2 :global(svg) { color: var(--text-2); }
  h3 { margin: var(--a3) 0 0; font-size: var(--gr-h3); }
  .einleitung, .fussnote { margin: 0; max-width: 70ch; text-wrap: pretty; }
  .geladen { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--a2); }
  .modell { display: flex; flex-direction: column; gap: var(--a2); padding: var(--a3) var(--a4); border: 1px solid var(--linie); border-radius: var(--rund); background: var(--karte); }
  .modell.aktiv { border-color: var(--text-3); box-shadow: inset 0 0 0 1px var(--text-3); }
  .zeile { display: flex; align-items: center; gap: var(--a3); flex-wrap: wrap; }
  .punkt { width: 10px; height: 10px; border-radius: 50%; border: 1.5px solid var(--text-3); flex: none; }
  .punkt.an { border-color: var(--akzent); background: var(--akzent); }
  .name { flex: 1; display: flex; align-items: center; gap: var(--a2); flex-wrap: wrap; min-width: 160px; }
  .name strong { font-size: var(--gr-text); }
  .marke { font-size: var(--gr-zeile); font-weight: var(--halb); letter-spacing: 0.04em; text-transform: uppercase; padding: 2px 6px; border-radius: 999px; background: var(--markiert); color: var(--text-2); }
  /* Kein Grün: Grün heißt in der App „Lob“. */
  .marke.an { background: var(--akzent); color: var(--karte); }
  .knoepfe { display: flex; align-items: center; gap: var(--a2); }
  .knoepfe button:not(.symbol) { display: inline-flex; align-items: center; gap: 6px; }
  .fakten { margin: 0 0 0 22px; color: var(--text-2); }
  .modell > :global(.guete), .modell > :global(.warnung), .modell > :global(.ungemessen), .modell > .fehler { margin-left: 22px; }
  .reihe { display: flex; align-items: center; justify-content: space-between; gap: var(--a4); flex-wrap: wrap; padding: var(--a3) var(--a4); border: 1px solid var(--linie); border-radius: var(--rund); background: var(--karte); }
  .reihe p { margin: 0; flex: 1; min-width: 240px; }
  .taste { font-size: var(--gr-zeile); font-weight: var(--halb); padding: 1px 5px; border: 1px solid var(--linie); border-radius: 4px; color: var(--text-2); margin-left: 4px; }
  .hinweis { background: var(--warn-grund); color: var(--warn-text); border-radius: var(--rund); padding: var(--a2) var(--a3); margin: 0; }
  .fehler { color: var(--fehler); white-space: pre-line; margin: 0; }
</style>

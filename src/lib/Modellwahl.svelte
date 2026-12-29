<script lang="ts">
  // Der Sorgfaltsmodus als eine Karte: zwei Modelle, die sich gegenseitig prüfen. Ein Klick lädt
  // beide nacheinander, prüft sie und aktiviert den Modus. In den Einstellungen (`verwalten`)
  // stehen dazu je Modell „Auf Updates prüfen“ und „Löschen“. Auf der Startseite steht nur, was
  // man zum Entscheiden braucht; Modelle, Quellen und Messung sind eingeklappt. Darunter: eine
  // eigene Datei.
  import Bestaetigen from "./Bestaetigen.svelte";
  import Modellguete from "./Modellguete.svelte";
  import Symbol from "./Symbol.svelte";
  import { modelle, laden, anhalten, verwerfen, einbinden, aktivieren, aktualisieren } from "./modelle.svelte";
  import { dauer, groesse, prozent } from "./format";
  import { hinweis } from "./tippzustand.svelte";
  import type { GeladenesModell, ModellStand } from "./typen";

  let {
    stand,
    verwalten = false,
    loeschenFragen,
  }: {
    stand: ModellStand;
    /** In den Einstellungen: Aktivieren, Aktualisieren und Löschen je Modell. */
    verwalten?: boolean;
    loeschenFragen?: (g: GeladenesModell) => void;
  } = $props();

  const s = $derived(stand.sorgfalt);
  const gesperrt = $derived(!!stand.prozessor || !stand.programm);
  const beschaeftigt = $derived(!!stand.arbeit);
  const laeuft = $derived(stand.arbeit?.kennung === s.kennung);
  const einbindenLaeuft = $derived(stand.arbeit?.art === "einbinden");
  const fehler = $derived(modelle.fehler?.kennung === s.kennung ? modelle.fehler.text : "");
  const teilweise = $derived(s.fehlt.length > 0 && s.fehlt.length < stand.katalog.length);
  const geladen = (kennung: string) => stand.geladen.find((g) => g.kennung === kennung) ?? null;

  function anteil(): number {
    const f = modelle.fortschritt;
    const fertig = f && f.kennung === s.kennung ? f.geladen : s.teil;
    return s.bytes > 0 ? fertig / s.bytes : 1;
  }
  /** Beispiel für die Dauer: so viele Textstellen hat eine kleine Analyse. */
  const BEISPIEL = 50;
  /** Rückfrage vor dem Verwerfen eines angefangenen Downloads. */
  let verwerfenFragen = $state(false);
</script>

{#snippet teile()}
  <ul class="teile" aria-label="Modelle des Sorgfaltsmodus">
    {#each stand.katalog as a (a.modell.kennung)}
      {@const m = a.modell}
      {@const g = geladen(m.kennung)}
      {@const eigenerFehler = modelle.fehler?.kennung === m.kennung ? modelle.fehler.text : ""}
      {@const aktualisiertGerade = stand.arbeit?.kennung === m.kennung}
      <li class="teil">
        <span class="punkt" class:an={!!g} aria-hidden="true"></span>
        <div class="teil-text">
          <span class="teil-name"><strong>{m.name}</strong> <span class="leise-text">· {m.hersteller}</span></span>
          <span class="mini leise-text">
            {groesse(g?.bytes ?? m.bytes)} · {g
              ? g.aktualisiert
                ? "aktualisierte Fassung"
                : "geladen"
              : laeuft
                ? s.fehlt[0] === m.kennung
                  ? "wird geladen …"
                  : "folgt danach"
                : "noch nicht geladen"} · Lizenz {m.lizenz}
          </span>
          <!-- Die App öffnet keinen Browser: Die Adresse steht als Text zum Kopieren da. -->
          <span class="mini leise-text">Quelle: <span class="adresse">{a.adresse}</span></span>
          {#if aktualisiertGerade}
            <span class="mini leise-text" role="status">
              {modelle.fortschritt
                ? `Neue Fassung: ${prozent(modelle.fortschritt.geladen / Math.max(1, modelle.fortschritt.gesamt))} von ${groesse(modelle.fortschritt.gesamt)}`
                : "Suche nach einer neueren Fassung …"}
            </span>
          {/if}
          {#if eigenerFehler}<span class="fehler mini" role="alert">{eigenerFehler}</span>{/if}
        </div>
        {#if verwalten && g}
          <div class="knoepfe">
            {#if aktualisiertGerade}
              <button class="klein" onclick={anhalten}>Anhalten</button>
            {:else}
              <button class="symbol klein" onclick={() => aktualisieren(g)} disabled={beschaeftigt} aria-label="{m.name}: auf Updates prüfen" use:hinweis={"Auf Updates prüfen"}
                ><Symbol name="aktualisieren" groesse={16} /></button
              >
              <button class="symbol klein" onclick={() => loeschenFragen?.(g)} disabled={beschaeftigt} aria-label="{m.name} löschen" use:hinweis={"Löschen"}><Symbol name="papierkorb" groesse={16} /></button>
            {/if}
          </div>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet messung()}
  <ul class="fakten mini">
    <li><strong>{groesse(s.bytesGesamt)}</strong> Download</li>
    <li>ab <strong>{s.arbeitsspeicherGb} GB</strong> Arbeitsspeicher, SSD empfohlen</li>
    <li>
      etwa <strong>{Math.round(s.sekundenJeAbschnitt / 60)} Minuten</strong> je Textstelle ({BEISPIEL} Textstellen: {dauer(BEISPIEL * s.sekundenJeAbschnitt)})
    </li>
  </ul>
  <p class="mini leise-text zeit">
    Gemessen mit 4 Rechenkernen ohne Grafikkarte; schnellere Rechner brauchen weniger. Die Analyse läuft im Hintergrund, du kannst weiterarbeiten. Bricht sie ab, setzt sie beim nächsten Mal
    dort fort.
  </p>
  <Modellguete guete={s.guete} ungemessen="Mit einer aktualisierten Fassung nicht geprüft" />
{/snippet}

{#snippet aktion()}
  <div class="aktion">
    {#if s.bereit}
      {#if s.aktiv}
        <span class="geladen mini"><Symbol name="haken" groesse={14} /> Geladen und aktiv</span>
      {:else if verwalten}
        <button class="klein haupt" onclick={() => aktivieren(s.kennung, "Der Sorgfaltsmodus")} disabled={beschaeftigt}>Aktivieren</button>
      {:else}
        <span class="geladen mini"><Symbol name="haken" groesse={14} /> Geladen</span>
      {/if}
    {:else if laeuft}
      <div class="lauf" role="status">
        <div class="balken" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(anteil() * 100)} aria-label="Download des Sorgfaltsmodus">
          <span style:width="{anteil() * 100}%"></span>
        </div>
        <span class="mini leise-text zahl">{prozent(anteil())} von {groesse(s.bytes)}</span>
      </div>
      <button class="klein" onclick={anhalten}>Anhalten</button>
    {:else if s.teil > 0}
      <div class="lauf">
        <div class="balken" aria-hidden="true"><span style:width="{anteil() * 100}%"></span></div>
        <span class="mini leise-text zahl">angehalten bei {prozent(anteil())}</span>
      </div>
      <button class="leise klein" onclick={() => (verwerfenFragen = true)} disabled={beschaeftigt}>Verwerfen …</button>
      <button class="klein haupt" onclick={laden} disabled={gesperrt || beschaeftigt}>Fortsetzen</button>
    {:else}
      {#if teilweise}<span class="mini leise-text">Es fehlen noch {groesse(s.bytes)}.</span>{/if}
      <button class="klein haupt" onclick={laden} disabled={gesperrt || beschaeftigt}>{teilweise ? "Rest laden" : "Sorgfaltsmodus laden"}</button>
    {/if}
  </div>
{/snippet}

<div class="wahl">
  {#if stand.prozessor}
    <p class="hinweis klein" role="note">{stand.prozessor}</p>
  {:else if !stand.programm}
    <p class="hinweis klein" role="note">Der Modellprozess fehlt in dieser Installation. Installiere die App bitte neu.</p>
  {/if}

  <article class="sorgfalt" class:aktiv={s.aktiv} aria-labelledby="sorgfalt-titel">
    <div class="kopf">
      <h3 id="sorgfalt-titel">Sorgfaltsmodus</h3>
      {#if s.aktiv}<span class="marke an">Aktiv</span>{/if}
    </div>
    <p class="lead klein">
      Zwei Modelle prüfen sich gegenseitig. {verwalten ? "Jede Textstelle wird dreimal gelesen; sind sich die Durchgänge uneinig, denken beide Modelle nach. " : ""}Bleiben sie uneinig, zeigt die App
      die Stelle als strittig, statt zu raten.
    </p>

    {#if verwalten}
      {@render teile()}
      {@render messung()}
      {@render aktion()}
    {:else}
      <ul class="kern">
        <li><strong>{groesse(s.bytesGesamt)}</strong><span>Download, einmalig</span></li>
        <li><strong>ab {s.arbeitsspeicherGb} GB</strong><span>Arbeitsspeicher</span></li>
        <li><strong>etwa {Math.round(s.sekundenJeAbschnitt / 60)} Minuten</strong><span>je Textstelle</span></li>
        {#if s.guete}
          <li><strong>{prozent(s.guete.trefferquote)}</strong><span>Trefferquote im Test{s.guete.stufe === "vorlaeufig" ? ", vorläufig" : s.guete.stufe === "vorschau" ? ", Vorschau" : ""}</span></li>
        {/if}
      </ul>
      {@render aktion()}
      <details class="einzelheiten">
        <summary>Modelle, Dauer und Messung im Einzelnen</summary>
        <div>
          {@render teile()}
          {@render messung()}
        </div>
      </details>
    {/if}
    {#if fehler}<p class="fehler mini" role="alert">{fehler}</p>{/if}
  </article>

  <div class="eigen">
    <div class="eigen-text">
      <button class="leise klein" onclick={einbinden} disabled={gesperrt || beschaeftigt}>
        <Symbol name="ordner" groesse={16} /> Eigene Modelldatei einbinden …
      </button>
      <p class="mini leise-text">
        Eine GGUF-Datei eines Modells, das Anweisungen folgt („Instruct“). Die App prüft Format und Lauffähigkeit mit einem Probelauf und legt eine Kopie an; das Original bleibt unverändert. Eigene
        Modelle sind nicht geprüft, Analysen damit gelten als Vorschau.
      </p>
    </div>
    {#if einbindenLaeuft}
      <div class="lauf zeile" role="status">
        {#if modelle.prueft}
          <span class="mini leise-text">Probelauf: Das Modell bewertet einen Testsatz …</span>
        {:else if modelle.fortschritt}
          <div class="balken" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round((modelle.fortschritt.geladen / Math.max(1, modelle.fortschritt.gesamt)) * 100)} aria-label="Kopie der Modelldatei">
            <span style:width="{(modelle.fortschritt.geladen / Math.max(1, modelle.fortschritt.gesamt)) * 100}%"></span>
          </div>
          <span class="mini leise-text zahl">Kopie: {prozent(modelle.fortschritt.geladen / Math.max(1, modelle.fortschritt.gesamt))}</span>
        {/if}
        <button class="klein" onclick={anhalten}>Abbrechen</button>
      </div>
    {/if}
    {#if modelle.fehler?.kennung === "eigen"}<p class="fehler mini" role="alert">{modelle.fehler.text}</p>{/if}
  </div>
</div>

{#if verwerfenFragen}
  <Bestaetigen
    titel="Angefangenen Download verwerfen?"
    text="Die schon geladenen Teile ({groesse(s.teil)}) werden von diesem Rechner gelöscht. Der Download beginnt danach von vorn."
    ja="Verwerfen"
    fertig={(ja) => {
      verwerfenFragen = false;
      if (ja) verwerfen(s.kennung);
    }}
  />
{/if}

<style>
  .wahl { display: flex; flex-direction: column; gap: var(--a4); }
  .sorgfalt { display: flex; flex-direction: column; gap: var(--a3); padding: var(--a4) var(--a5); border: 1px solid var(--linie); border-radius: var(--rund); background: var(--karte); max-width: 720px; }
  .sorgfalt.aktiv { border-color: var(--text-3); box-shadow: inset 0 0 0 1px var(--text-3); }
  .kopf { display: flex; align-items: center; gap: var(--a2); }
  .kopf h3 { margin: 0; font-size: var(--gr-h3); }
  .marke { font-size: var(--gr-zeile); font-weight: var(--halb); letter-spacing: 0.04em; text-transform: uppercase; padding: 2px 6px; border-radius: 999px; background: var(--markiert); color: var(--text-2); }
  /* Kein Grün: Grün heißt in der App „Lob“. */
  .marke.an { background: var(--akzent); color: var(--karte); }
  .lead { margin: 0; color: var(--text-2); max-width: 64ch; text-wrap: pretty; }
  .teile { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .teil { display: flex; align-items: flex-start; gap: var(--a3); padding: var(--a2) 0; border-top: 1px solid var(--linie); }
  .teil:last-child { border-bottom: 1px solid var(--linie); }
  .punkt { width: 9px; height: 9px; margin-top: 6px; border-radius: 50%; border: 1.5px solid var(--text-3); flex: none; }
  .punkt.an { border-color: var(--akzent); background: var(--akzent); }
  .teil-text { flex: 1; display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .teil-name { font-size: var(--gr-klein); }
  .teil-name strong { font-weight: var(--halb); }
  .adresse { overflow-wrap: anywhere; user-select: text; -webkit-user-select: text; }
  .knoepfe { display: flex; align-items: center; gap: var(--a1); flex: none; }
  .fakten { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 2px var(--a4); color: var(--text-2); }
  .fakten strong { color: var(--text); font-weight: var(--halb); }
  /* Startseite: vier Zahlen zum Entscheiden, dann der Knopf. */
  .kern { list-style: none; margin: var(--a1) 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(130px, 1fr)); gap: var(--a3) var(--a4); }
  .kern li { display: flex; flex-direction: column; }
  .kern strong { font-size: var(--gr-h3); font-weight: 700; white-space: nowrap; }
  .kern span { font-size: var(--gr-mini); color: var(--text-2); }
  .einzelheiten { border-top: 1px solid var(--linie); padding-top: var(--a3); }
  .einzelheiten > summary { cursor: pointer; color: var(--text-2); font-size: var(--gr-klein); width: fit-content; }
  .einzelheiten > div { display: flex; flex-direction: column; gap: var(--a3); padding-top: var(--a3); }
  .zeit { margin: 0; text-wrap: pretty; }
  .aktion { display: flex; align-items: center; justify-content: flex-end; gap: var(--a2); padding-top: var(--a1); min-height: 32px; }
  .aktion > .mini { margin-right: auto; }
  .geladen { display: inline-flex; align-items: center; gap: 4px; color: var(--text); font-weight: var(--halb); }
  .lauf { flex: 1; display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .lauf.zeile { flex-direction: row; align-items: center; gap: var(--a3); }
  .balken { height: 6px; border-radius: 3px; background: var(--linie); overflow: hidden; min-width: 80px; flex: 1; }
  .balken span { display: block; height: 100%; background: var(--text); border-radius: 3px; transition: width 0.2s; }
  .zahl { font-variant-numeric: tabular-nums; }
  .eigen { display: flex; flex-direction: column; gap: var(--a2); padding-top: var(--a3); border-top: 1px solid var(--linie); max-width: 720px; }
  .eigen-text { display: flex; align-items: flex-start; gap: var(--a3); flex-wrap: wrap; }
  .eigen-text button { flex: none; display: inline-flex; align-items: center; gap: 6px; }
  .eigen-text p { margin: 0; flex: 1; min-width: 240px; text-wrap: pretty; }
  .hinweis { background: var(--warn-grund); color: var(--warn-text); border-radius: var(--rund); padding: var(--a2) var(--a3); margin: 0; }
  .fehler { color: var(--fehler); white-space: pre-line; margin: 0; }
</style>

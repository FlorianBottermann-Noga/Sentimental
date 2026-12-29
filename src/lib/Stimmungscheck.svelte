<script lang="ts">
  // Das Training über alle Analysen: Tagesziel, Serie und Stufe, eine Runde Karten, was
  // deine Antworten zeigen, und das Nachrechnen mit deinen Beispielen.
  import { onMount } from "svelte";
  import { api, fehlertext } from "./api";
  import type { AnalyseSchritt, CheckUebersicht, Projekt, Spielfortschritt, Uebereinstimmung } from "./typen";
  import { dauer, imSatz, mehrzahl, mitIntervall, zahl } from "./format";
  import { fensterOffen } from "./dialog";
  import { modelle, aktivesVerfahren } from "./modelle.svelte";
  import Karten from "./Karten.svelte";
  import Symbol from "./Symbol.svelte";
  import Fortschrittsring from "./Fortschrittsring.svelte";

  let {
    geaendert,
    fortschritt,
    nachrechnen,
    laufend,
    schritt,
    zurueck,
    zurueckZu = null,
  }: {
    geaendert: (p: Projekt) => void;
    fortschritt: (f: Spielfortschritt) => void;
    /** Startet das Nachrechnen einer Analyse mit deinen Beispielen. */
    nachrechnen: (id: string, name: string) => void;
    /** Die Analyse, die gerade rechnet (Analyse oder Nachrechnen). */
    laufend: { id: string; name: string } | null;
    schritt: AnalyseSchritt | null;
    /** Schließt das Training. */
    zurueck: () => void;
    /** Name der Analyse dahinter; ohne offene Analyse leer. */
    zurueckZu?: string | null;
  } = $props();

  let ueb = $state<CheckUebersicht | null>(null);
  let fehler = $state("");
  const aktiv = $derived(aktivesVerfahren(modelle.stand));

  async function laden() {
    try {
      ueb = await api.checkUebersicht();
      fehler = "";
    } catch (e) {
      fehler = fehlertext(e);
    }
  }
  onMount(laden);

  // Nach einem Nachrechnen (oder einer Analyse) die Werte neu holen.
  let vorher: string | null = null;
  $effect(() => {
    const jetzt = laufend?.id ?? null;
    if (vorher !== null && jetzt === null) laden();
    vorher = jetzt;
  });

  function neuerStand(f: Spielfortschritt) {
    fortschritt(f);
    if (ueb) ueb = { ...ueb, ...f };
    // Beispiele, Übereinstimmung und Übungskarten ändern sich mit jeder Antwort.
    laden();
  }

  const bisNaechste = $derived(ueb?.stufe.naechste != null ? ueb.stufe.naechste - ueb.gesamt : null);
  const stufenAnteil = $derived(ueb && ueb.stufe.naechste != null ? (ueb.gesamt - ueb.stufe.ab) / (ueb.stufe.naechste - ueb.stufe.ab) : 1);

  /** „Schritt 1 von 2 · Gemma 4 liest die strittigen Textstellen · noch 3 Minuten“. */
  function laufText(s: AnalyseSchritt): string {
    const was = s.text.replace(/^Mit deinen Beispielen: /, "");
    const zeit = s.laedt ? "Modell wird geladen …" : s.restSekunden ? `noch ${dauer(s.restSekunden)}` : "";
    return [`Schritt ${s.nummer} von ${s.von}`, was, zeit].filter(Boolean).join(" · ");
  }

  function satz(u: Uebereinstimmung): string {
    return `${zahl(u.gleich)} von ${zahl(u.geprueft)} gleich, ${mitIntervall(u)}`;
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && !fensterOffen() && zurueck()} />

<div class="check">
  <header>
    <button class="leise klein zurueck" onclick={zurueck}><Symbol name="pfeil" groesse={14} /> <span class="ziel">{zurueckZu ? `Zurück zu „${zurueckZu}“` : "Training schließen"}</span> <kbd>Esc</kbd></button>
    <p class="ueberzeile">Training</p>
    <h1>Wie klingt das für dich?</h1>
    <p class="leise-text einleitung">Eine Textstelle, ein Klick. Wo die Modelle uneinig sind, entscheidest du, und die App lernt dabei deinen Maßstab.</p>
  </header>

  {#if fehler}<p class="fehler klein" role="alert">{fehler}</p>{/if}

  {#if ueb}
    <div class="stand" role="group" aria-label="Dein Stand">
      <div class="wert">
        <Fortschrittsring wert={ueb.heute} ziel={ueb.tagesziel} groesse={40} />
        <div>
          <p class="ueberzeile">Heute</p>
          <p class="zahl gross-zahl">{ueb.heute >= ueb.tagesziel ? "Ziel erreicht" : `${zahl(ueb.heute)} von ${zahl(ueb.tagesziel)}`}</p>
        </div>
      </div>
      <div class="wert">
        <div>
          <p class="ueberzeile">Serie</p>
          <p class="gross-zahl">{ueb.serie === 0 ? "Starte heute" : ueb.serie === 1 ? "1 Tag" : `${zahl(ueb.serie)} Tage in Folge`}</p>
        </div>
      </div>
      <div class="wert stufe">
        <div>
          <p class="ueberzeile">Stufe {ueb.stufe.nr}</p>
          <p class="gross-zahl">{ueb.stufe.name}</p>
          <div class="stufenbalken" role="presentation"><span style:width="{Math.round(stufenAnteil * 100)}%"></span></div>
          <p class="mini leise-text">{bisNaechste !== null ? `Noch ${mehrzahl(bisNaechste, "Karte", "Karten")} bis zur nächsten Stufe` : `${zahl(ueb.gesamt)} Karten: die höchste Stufe`}</p>
        </div>
      </div>
    </div>
  {/if}

  <Karten stufe={ueb?.stufe.nr ?? null} {geaendert} fortschritt={neuerStand} rundeFertig={laden}>
    {#snippet leer()}
      <section class="karte leer">
        <h2>Gerade gibt es keine Karten</h2>
        <p class="leise-text klein">Alle Übungskarten sind gelöst, und in deinen Analysen wartet gerade nichts. Neue Karten kommen mit jeder Analyse: strittige Stellen aus dem Sorgfaltsmodus und Stichproben zum Abgleich.</p>
      </section>
    {/snippet}
  </Karten>

  {#if ueb}
    <section class="karte werte">
      <h2>Was deine Antworten zeigen</h2>
      <dl>
        <dt>Übereinstimmung mit dir</dt>
        <dd>
          {#if ueb.uebereinstimmung}
            {satz(ueb.uebereinstimmung)}
            {#if ueb.uebereinstimmung.kleineStichprobe}<span class="leise-text"> · ab 30 Abgleichen verlässlicher</span>{/if}
          {:else}
            <span class="leise-text">Noch keine Abgleiche{aktiv ? ` mit ${imSatz(aktiv)}` : ""}. Sie kommen in jeder Runde vor.</span>
          {/if}
        </dd>
        {#if ueb.mitBeispielen}
          <dt>Mit deinen Beispielen</dt>
          <dd>{satz(ueb.mitBeispielen)}</dd>
        {/if}
        <dt>Übungskarten</dt>
        <dd>{zahl(ueb.lernkartenRichtig)} von {zahl(ueb.lernkartenAlle)} richtig gelöst</dd>
        <dt>Deine Beispiele</dt>
        <dd>
          {mehrzahl(ueb.beispiele, "Stelle", "Stellen")} hast du bewertet{#if ueb.beispiele < ueb.minBeispiele}<span class="leise-text">. Ab {ueb.minBeispiele} rechnet der Sorgfaltsmodus strittige Stellen damit nach.</span>{/if}
        </dd>
      </dl>
      <p class="mini leise-text">Die Übereinstimmung zeigt, wie gut die App zu deinem Maßstab passt. Sie ersetzt nicht die Messung gegenüber Fachleuten; die steht in jeder Analyse und in jedem Bericht.</p>
    </section>

    {#if ueb.nachrechnen.length}
      <section class="karte nachrechnen">
        <h2>Mit deinen Beispielen nachrechnen</h2>
        <p class="klein leise-text">In diesen Analysen sind Stellen strittig geblieben. Beide Modelle lesen sie noch einmal, diesmal mit deinen Beispielen. Nur wo sie sich dann einig sind, gilt ihr Urteil; es ist in der Analyse als „mit deinen Beispielen entschieden“ markiert.</p>
        {#if laufend && !ueb.nachrechnen.some((n) => n.id === laufend.id)}
          <p class="klein leise-text">Gerade rechnet „{laufend.name}“. Es läuft immer nur eine Analyse; danach geht es hier weiter.</p>
        {/if}
        <ul>
          {#each ueb.nachrechnen as n (n.id)}
            <li>
              <div class="name">
                <strong>{n.name}</strong>
                <span class="mini leise-text">{mehrzahl(n.stellen, "strittige Stelle", "strittige Stellen")}</span>
              </div>
              {#if laufend?.id === n.id}
                <div class="lauf" role="status">
                  <progress max="1" value={schritt?.anteil ?? 0} aria-label="Fortschritt"></progress>
                  <span class="mini leise-text">{schritt ? laufText(schritt) : "Beginnt …"}</span>
                </div>
              {:else}
                <button onclick={() => nachrechnen(n.id, n.name)} disabled={!!laufend}>Nachrechnen</button>
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {/if}
</div>

<style>
  .check { display: flex; flex-direction: column; gap: var(--a5); max-width: 780px; margin: 0 auto; padding-bottom: var(--a7); }
  header { display: flex; flex-direction: column; gap: var(--a2); }
  .einleitung { max-width: 60ch; }
  .stand { display: grid; grid-template-columns: auto auto 1fr; gap: var(--a5); align-items: start; }
  .wert { display: flex; align-items: center; gap: var(--a3); }
  .gross-zahl { font-size: var(--gr-h3); font-weight: var(--halb); }
  .stufe > div { display: flex; flex-direction: column; gap: 2px; width: 100%; }
  .stufenbalken { height: 4px; border-radius: 2px; background: var(--linie); overflow: hidden; margin: 4px 0 2px; max-width: 240px; }
  .stufenbalken span { display: block; height: 100%; background: var(--akzent); border-radius: 2px; transition: width 0.4s ease; }
  .leer, .werte, .nachrechnen { display: flex; flex-direction: column; gap: var(--a3); }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: var(--a2) var(--a5); margin: 0; font-size: var(--gr-klein); }
  dt { color: var(--text-2); }
  dd { margin: 0; }
  .nachrechnen ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .nachrechnen li { display: flex; align-items: center; justify-content: space-between; gap: var(--a4); padding: var(--a3) 0; border-top: 1px solid var(--linie); }
  .name { display: flex; flex-direction: column; min-width: 0; }
  .name strong { font-weight: var(--halb); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .lauf { display: flex; flex-direction: column; gap: 2px; align-items: flex-end; min-width: 200px; max-width: 320px; text-align: right; }
  .lauf progress { width: 200px; }
  .fehler { color: var(--fehler); }
  .zurueck { align-self: flex-start; display: inline-flex; align-items: center; gap: 6px; max-width: 100%; margin-left: calc(-1 * var(--a3)); }
  .zurueck :global(svg) { transform: rotate(180deg); flex: none; }
  .ziel { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  kbd { font-family: inherit; font-size: var(--gr-zeile); color: var(--text-3); border: 1px solid var(--linie); border-radius: 4px; padding: 0 4px; flex: none; }
  @media (max-width: 700px) {
    .stand { grid-template-columns: 1fr 1fr; }
    .stufe { grid-column: 1 / -1; }
    dl { grid-template-columns: 1fr; gap: 2px; }
    dd { margin-bottom: var(--a2); }
  }
  @media (prefers-reduced-motion: reduce) { .stufenbalken span { transition: none; } }
</style>

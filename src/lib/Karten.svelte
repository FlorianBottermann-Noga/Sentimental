<script lang="ts">
  // Eine Runde des Trainings: Karte für Karte, drei große Antworttasten, danach die
  // Auflösung. Die Regeln (welche Karten, was eine Antwort bewirkt) stehen in
  // kern/src/stimmungscheck.rs; hier ist nur die Bühne.
  import { onMount, type Snippet } from "svelte";
  import { fly, fade } from "svelte/transition";
  import { api, fehlertext } from "./api";
  import type { Aufloesung, Karte, KartenArt, Klasse, Projekt, Spielfortschritt, Spielstufe } from "./typen";
  import { FARBE, mehrzahl, stuecke } from "./format";
  import { fensterOffen } from "./dialog";
  import Symbol, { type SymbolName } from "./Symbol.svelte";

  let {
    nur = null,
    stufe = null,
    geaendert,
    fortschritt,
    rundeFertig,
    leer,
  }: {
    /** Nur Stellen dieser Analyse (und keine Übungskarten). */
    nur?: string | null;
    /** Die Stufe vor der Runde, um einen Aufstieg zu feiern. */
    stufe?: number | null;
    /** Eine Antwort hat eine Analyse geändert. */
    geaendert: (p: Projekt) => void;
    fortschritt: (f: Spielfortschritt) => void;
    /** Die Runde ist vorbei (Werte neu laden). */
    rundeFertig?: () => void;
    /** Was zu sehen ist, wenn es keine Karten gibt. */
    leer: Snippet;
  } = $props();

  type Taste = { klasse: Klasse; name: string; symbol: SymbolName; taste: string };
  const HAUPT: Taste[] = [
    { klasse: "positiv", name: "Lob", symbol: "lob", taste: "1" },
    { klasse: "neutral", name: "Neutral", symbol: "sachlich", taste: "2" },
    { klasse: "negativ", name: "Kritik", symbol: "kritik", taste: "3" },
  ];
  /** Namen der Antworten auf den Karten (wie `kartenname` im Kern). */
  const KARTENNAME: Record<Klasse, string> = { positiv: "Lob", neutral: "Neutral", negativ: "Kritik", gemischt: "Beides", nicht_beurteilbar: "Nicht einzuordnen" };
  const ART: Record<KartenArt, { name: string; hinweis: string }> = {
    entscheiden: { name: "Strittige Stelle", hinweis: "Die Modelle waren sich uneinig. Deine Antwort entscheidet." },
    pruefen: { name: "Abgleich", hinweis: "Die App hat hier schon geurteilt. Wie klingt es für dich?" },
    lernen: { name: "Übungskarte", hinweis: "Ein ausgedachter Satz zum Einüben der Regeln." },
  };
  const ruhig = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  let karten = $state<Karte[] | null>(null);
  let nr = $state(0);
  /** Die Auflösung der aktuellen Karte, bis „Weiter“. */
  let gezeigt = $state<Aufloesung | null>(null);
  /** Antworten dieser Runde (für die Zusammenfassung). */
  let ergebnisse = $state<Aufloesung[]>([]);
  let letzter = $state<Spielfortschritt | null>(null);
  /** Die neue Stufe, wenn diese Antwort aufsteigen ließ. */
  let aufstieg = $state<Spielstufe | null>(null);
  /** Die Stufe nach der letzten Antwort dieser Runde; vorher gilt `stufe` (kommt womöglich erst nach den Karten an). */
  let stufeJetzt: number | null = null;
  let sendet = $state(false);
  /** Der Knopf, der als Nächstes dran ist („Weiter“ oder „Noch eine Runde“): bekommt den Fokus. */
  let naechster = $state<HTMLButtonElement | null>(null);
  let fehler = $state("");

  const karte = $derived<Karte | null>(karten && nr < karten.length ? karten[nr] : null);
  const vorbei = $derived(!!karten && karten.length > 0 && nr >= karten.length);

  async function rundeLaden() {
    fehler = "";
    gezeigt = null;
    ergebnisse = [];
    aufstieg = null;
    nr = 0;
    karten = null;
    try {
      karten = await api.checkRunde(nur);
    } catch (e) {
      fehler = fehlertext(e);
      karten = [];
    }
  }

  onMount(() => {
    rundeLaden();
  });

  async function antworten(klasse: Klasse | null) {
    if (!karte || gezeigt || sendet) return;
    sendet = true;
    fehler = "";
    try {
      const [a, p, f] = await api.checkAntworten(karte, klasse);
      const vorher = stufeJetzt ?? stufe;
      if (p) geaendert(p);
      fortschritt(f);
      aufstieg = vorher !== null && f.stufe.nr > vorher ? f.stufe : null;
      stufeJetzt = f.stufe.nr;
      letzter = f;
      gezeigt = a;
      ergebnisse = [...ergebnisse, a];
    } catch (e) {
      fehler = fehlertext(e);
    } finally {
      sendet = false;
    }
  }

  async function rueckgaengig() {
    if (!karte || !gezeigt || sendet) return;
    sendet = true;
    fehler = "";
    try {
      const [p, f] = await api.checkZuruecknehmen(karte);
      if (p) geaendert(p);
      fortschritt(f);
      stufeJetzt = f.stufe.nr;
      letzter = f;
      aufstieg = null;
      gezeigt = null;
      ergebnisse = ergebnisse.slice(0, -1);
    } catch (e) {
      fehler = fehlertext(e);
    } finally {
      sendet = false;
    }
  }

  function weiter() {
    if (!karten) return;
    gezeigt = null;
    aufstieg = null;
    fehler = "";
    nr += 1;
    if (nr >= karten.length) rundeFertig?.();
  }

  // Nach einer Antwort und am Ende der Runde liegt der Fokus auf dem nächsten Schritt, damit
  // Enter genau ihn auslöst und nicht einen Knopf, der zuvor den Fokus hatte (etwa in der
  // Seitenleiste).
  $effect(() => {
    if ((gezeigt || vorbei) && naechster) naechster.focus({ preventScroll: true });
  });

  function taste(e: KeyboardEvent) {
    const ziel = e.target as HTMLElement | null;
    if (ziel && ["INPUT", "TEXTAREA", "SELECT"].includes(ziel.tagName)) return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    // Über einem offenen Fenster oder Menü (Hilfe, Rückfrage …) gelten die Tasten dort.
    if (fensterOffen()) return;
    if (!karte) return;
    // Ein Knopf mit Fokus reagiert selbst auf Eingabe- und Leertaste.
    const aufKnopf = ziel?.tagName === "BUTTON" && (e.key === "Enter" || e.key === " ");
    if (gezeigt) {
      if (aufKnopf) return;
      if (e.key === "Enter" || e.key === " " || e.key === "ArrowRight") (e.preventDefault(), weiter());
      else if (e.key === "Backspace" || e.key.toLowerCase() === "z") (e.preventDefault(), rueckgaengig());
      return;
    }
    const n = Number(e.key);
    if (n >= 1 && n <= 3) (e.preventDefault(), antworten(HAUPT[n - 1].klasse));
    else if (e.key === "4") (e.preventDefault(), antworten("gemischt"));
    else if (e.key === "5") (e.preventDefault(), antworten(null));
  }

  /** Überschrift der Auflösung; `haken`: entschieden oder gleicher Meinung. */
  function titel(a: Aufloesung): { text: string; haken: boolean } {
    if (a.du === null) return { text: a.art === "entscheiden" ? "Bleibt offen" : "Übersprungen", haken: false };
    if (a.art === "entscheiden") return { text: "Entschieden", haken: true };
    if (a.art === "lernen") return { text: a.gleich ? "Richtig" : "Nicht ganz", haken: !!a.gleich };
    return { text: a.gleich ? "Gleiche Meinung" : "Ihr seht es verschieden", haken: !!a.gleich };
  }

  /** Zusammenfassung der Runde, etwa „3 Stellen entschieden“. */
  const bilanz = $derived.by(() => {
    const zeilen: string[] = [];
    const entschieden = ergebnisse.filter((a) => a.art === "entscheiden" && a.du !== null).length;
    const abgleiche = ergebnisse.filter((a) => a.art === "pruefen" && a.du !== null);
    const uebungen = ergebnisse.filter((a) => a.art === "lernen" && a.du !== null);
    if (entschieden) zeilen.push(`${mehrzahl(entschieden, "strittige Stelle", "strittige Stellen")} entschieden`);
    if (abgleiche.length) zeilen.push(`${abgleiche.filter((a) => a.gleich).length} von ${abgleiche.length} ${abgleiche.length === 1 ? "Abgleich" : "Abgleichen"} mit gleicher Meinung`);
    if (uebungen.length) zeilen.push(`${uebungen.filter((a) => a.gleich).length} von ${uebungen.length} ${uebungen.length === 1 ? "Übungskarte" : "Übungskarten"} richtig`);
    const offen = ergebnisse.filter((a) => a.du === null).length;
    if (offen) zeilen.push(`${offen}× „Weiß nicht“`);
    return zeilen;
  });
</script>

<svelte:window onkeydown={taste} />

{#if karten === null}
  <p class="leise-text klein">Karten werden gemischt …</p>
{:else if karten.length === 0}
  {#if fehler}<p class="fehler klein" role="alert">{fehler}</p>{/if}
  {@render leer()}
{:else if vorbei}
  <section class="karte bilanz" in:fade={{ duration: ruhig ? 0 : 200 }} aria-live="polite">
    <p class="ueberzeile">Runde geschafft</p>
    {#if letzter}
      <h2>{letzter.heute >= letzter.tagesziel ? "Tagesziel erreicht" : `Noch ${mehrzahl(letzter.tagesziel - letzter.heute, "Karte", "Karten")} bis zum Tagesziel`}</h2>
    {/if}
    {#if bilanz.length}
      <ul>
        {#each bilanz as z (z)}<li>{z}</li>{/each}
      </ul>
    {/if}
    {#if ergebnisse.some((a) => a.art === "entscheiden" && a.du !== null)}
      <p class="klein leise-text">Deine Entscheidungen stehen schon in den Analysen. Speichere den Bericht neu, damit sie auch dort erscheinen.</p>
    {/if}
    <div class="knoepfe">
      <button class="haupt" bind:this={naechster} onclick={rundeLaden}>Noch eine Runde</button>
    </div>
  </section>
{:else if karte}
  <div class="buehne">
    <div class="punkte" role="img" aria-label="Karte {nr + 1} von {karten.length}">
      {#each karten as _, i (i)}
        <span class="punkt-karte" class:fertig={i < nr || (i === nr && !!gezeigt)} class:jetzt={i === nr}></span>
      {/each}
    </div>

    {#key nr}
      <section class="karte spielkarte" in:fly={{ x: ruhig ? 0 : 24, duration: ruhig ? 0 : 220 }} aria-labelledby="karten-art">
        <div class="kopfzeile">
          <span class="ueberzeile" id="karten-art">{ART[karte.art].name}</span>
          <span class="mini leise-text">{ART[karte.art].hinweis}</span>
        </div>
        <div class="text">
          {#if karte.davor}<p class="umfeld">{karte.davor}</p>{/if}
          <p class="stelle">
            {#if gezeigt && gezeigt.belege.length}
              {#each stuecke(karte.text, gezeigt.belege) as s, j (j)}{#if s.beleg}<mark style:text-decoration-color={FARBE[s.beleg.richtung]}>{s.text}</mark>{:else}{s.text}{/if}{/each}
            {:else}
              {karte.text}
            {/if}
          </p>
          {#if karte.danach}<p class="umfeld">{karte.danach}</p>{/if}
        </div>
        {#if karte.projektName && !nur}
          <p class="mini leise-text herkunft">Aus „{karte.projektName}“{karte.quelle ? ` · ${karte.quelle}` : ""}</p>
        {:else if karte.quelle}
          <p class="mini leise-text herkunft">Aus „{karte.quelle}“</p>
        {/if}
      </section>
    {/key}

    <!-- Nach einem Fehler bleibt die Karte stehen: noch einmal antworten oder überspringen. -->
    {#if fehler}
      <div class="missglueckt" role="alert">
        <p class="fehler klein">{fehler}</p>
        {#if !gezeigt}<button class="klein" onclick={weiter} disabled={sendet}>Karte überspringen</button>{/if}
      </div>
    {/if}
    {#if gezeigt}
      {@const t = titel(gezeigt)}
      <div class="aufloesung" aria-live="polite" in:fade={{ duration: ruhig ? 0 : 160 }}>
        <p class="ergebnis" class:ruhig={gezeigt.du === null}>{#if t.haken}<Symbol name="haken" groesse={20} />{/if}{t.text}</p>
        {#if gezeigt.du || gezeigt.app}
          <div class="vergleich">
            {#if gezeigt.du}<span><span class="leise-text">Du</span> <span class="punkt" style:background={FARBE[gezeigt.du]}></span>{KARTENNAME[gezeigt.du]}</span>{/if}
            {#if gezeigt.app}<span><span class="leise-text">{gezeigt.von === "regeln" ? "Regeln der App" : "App"}</span> <span class="punkt" style:background={FARBE[gezeigt.app]}></span>{KARTENNAME[gezeigt.app]}</span>{/if}
          </div>
        {/if}
        <p class="klein erklaerung">{gezeigt.erklaerung}</p>
        {#if aufstieg}
          <p class="aufstieg klein"><strong>Neue Stufe: {aufstieg.name}.</strong> {aufstieg.naechste !== null ? `Die nächste gibt es ab ${aufstieg.naechste} Karten.` : "Das ist die höchste Stufe."}</p>
        {/if}
        <div class="knoepfe">
          <button class="leise" onclick={rueckgaengig} disabled={sendet}><Symbol name="rueckgaengig" groesse={16} /> Rückgängig <kbd>Z</kbd></button>
          <button class="haupt" bind:this={naechster} onclick={weiter}>{nr + 1 < karten.length ? "Weiter" : "Zur Bilanz"} <kbd>Enter</kbd></button>
        </div>
      </div>
    {:else}
      <div class="antworten" role="group" aria-label="Wie klingt die Stelle?">
        {#each HAUPT as h (h.klasse)}
          <button class="antwort {h.klasse}" onclick={() => antworten(h.klasse)} disabled={sendet}>
            <Symbol name={h.symbol} groesse={28} />
            <span>{h.name}</span>
            <kbd>{h.taste}</kbd>
          </button>
        {/each}
      </div>
      <div class="neben">
        <button class="leise" onclick={() => antworten("gemischt")} disabled={sendet}><Symbol name="beides" groesse={16} /> Beides <kbd>4</kbd></button>
        <button class="leise" onclick={() => antworten(null)} disabled={sendet}>Weiß nicht <kbd>5</kbd></button>
      </div>
      <p class="mini leise-text regel">Bewerte, wie die Stelle über etwas spricht, nicht die Person, die schreibt. „Beides“ heißt: Lob und Kritik zugleich.</p>
    {/if}
  </div>
{/if}

<style>
  .buehne { display: flex; flex-direction: column; gap: var(--a4); }
  .punkte { display: flex; gap: 6px; align-items: center; }
  .punkt-karte { width: 8px; height: 8px; border-radius: 50%; background: var(--linie); transition: background 0.2s, transform 0.2s; }
  .punkt-karte.jetzt { transform: scale(1.35); background: var(--text-3); }
  .punkt-karte.fertig { background: var(--akzent); }
  .spielkarte { display: flex; flex-direction: column; gap: var(--a4); padding: var(--a5) var(--a6); }
  .kopfzeile { display: flex; flex-wrap: wrap; align-items: baseline; gap: var(--a1) var(--a3); }
  .text { display: flex; flex-direction: column; gap: var(--a2); }
  .stelle { font-size: var(--gr-h2); line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; }
  .umfeld { font-size: var(--gr-klein); color: var(--text-3); line-height: 1.5; }
  .herkunft { border-top: 1px solid var(--linie); padding-top: var(--a3); }
  mark { background: none; color: inherit; font-weight: var(--halb); text-decoration: underline 2.5px; text-underline-offset: 4px; }

  .antworten { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--a3); }
  .antwort {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--a2);
    min-height: 96px;
    padding: var(--a4) var(--a3);
    border-radius: var(--rund);
    font-size: var(--gr-h3);
    font-weight: var(--halb);
  }
  .antwort kbd { position: absolute; top: var(--a2); right: var(--a2); margin: 0; }
  .antwort.positiv { color: var(--positiv); }
  .antwort.negativ { color: var(--negativ); }
  .antwort.neutral { color: var(--text-2); }
  .antwort span { color: var(--text); }
  .antwort.positiv:hover:not(:disabled) { border-color: var(--positiv); background: var(--positiv-hauch); }
  .antwort.negativ:hover:not(:disabled) { border-color: var(--negativ); background: var(--negativ-hauch); }
  .antwort.neutral:hover:not(:disabled) { border-color: var(--neutral); background: var(--markiert); }
  .neben { display: flex; justify-content: center; flex-wrap: wrap; gap: var(--a2); }
  .neben button { display: inline-flex; align-items: center; gap: 6px; }
  .regel { text-align: center; }

  .aufloesung { display: flex; flex-direction: column; gap: var(--a3); padding: 0 var(--a1); }
  .ergebnis { display: flex; align-items: center; gap: var(--a2); font-size: var(--gr-h2); font-weight: var(--dick); }
  .ergebnis.ruhig { color: var(--text-2); }
  .vergleich { display: flex; flex-wrap: wrap; gap: var(--a2) var(--a5); font-size: var(--gr-h3); }
  .vergleich > span { display: inline-flex; align-items: center; gap: 6px; }
  .erklaerung { max-width: 64ch; line-height: 1.55; }
  .aufstieg { padding: var(--a2) var(--a3); border-radius: var(--rund-k); background: var(--markiert); }
  .knoepfe { display: flex; flex-wrap: wrap; gap: var(--a2); }
  .knoepfe button { display: inline-flex; align-items: center; gap: 6px; }

  .bilanz { display: flex; flex-direction: column; gap: var(--a3); }
  .bilanz ul { margin: 0; padding-left: 1.2em; display: flex; flex-direction: column; gap: 2px; }
  kbd { font-family: inherit; font-size: var(--gr-zeile); color: var(--text-3); border: 1px solid var(--linie); border-radius: 4px; padding: 0 4px; margin-left: 2px; font-weight: 400; }
  .haupt kbd { color: inherit; border-color: currentColor; opacity: 0.6; }
  .fehler { color: var(--fehler); white-space: pre-line; }
  .missglueckt { display: flex; flex-wrap: wrap; align-items: center; gap: var(--a2) var(--a4); }

  @media (max-width: 560px) {
    .spielkarte { padding: var(--a4); }
    .antwort { min-height: 80px; }
    .antwort kbd { display: none; }
  }
</style>

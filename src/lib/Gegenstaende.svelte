<script lang="ts">
  import { hierarchy, pack } from "d3";
  import type { Analyse, Gegenstand } from "./typen";
  import { FARBE, NAME, mehrzahl, saldo, saldoGegenstand, stuecke } from "./format";
  import Symbol from "./Symbol.svelte";
  import { zeigen, verbergen } from "./tippzustand.svelte";

  let { analyse }: { analyse: Analyse } = $props();
  let breite = $state(720);
  let alle = $state(false);

  // Einzelne Nennungen sagen wenig aus. Gibt es genug mehrfach genannte Themen (im Code:
  // Gegenstände), zeigt die Karte zunächst nur diese.
  const mehrfach = $derived(analyse.gegenstaende.filter((g) => g.nennungen >= 2));
  const filterSinnvoll = $derived(mehrfach.length >= 5 && mehrfach.length < analyse.gegenstaende.length);
  const gezeigt = $derived(filterSinnvoll && !alle ? mehrfach : analyse.gegenstaende);
  const hoehe = $derived(Math.max(380, Math.min(640, breite * 0.72)));
  /** Nennt das Modell zu jeder Wertung ihren Gegenstand? (Bei Analysen vor 0.7 nicht immer.) */
  const genannt = $derived(analyse.verfahren.gegenstaendeGenannt ?? false);
  const nennungen = (n: number) => mehrzahl(n, "Nennung", "Nennungen");

  // Ein Klick auf eine Blase zeigt darunter die Textstellen zu diesem Thema.
  const HOECHSTENS = 8;
  let wahl = $state("");
  let alleStellen = $state(false);
  const gewaehlt = $derived(gezeigt.find((g) => g.name === wahl) ?? null);
  function waehlen(g: Gegenstand) {
    verbergen();
    wahl = wahl === g.name ? "" : g.name;
    alleStellen = false;
  }
  const stellen = $derived.by(() => {
    if (!gewaehlt) return [];
    const formen = new Set([gewaehlt.name, ...(gewaehlt.formen ?? [])].map((f) => f.toLowerCase()));
    // Wie der Kern zählt: nach den Belegen, sonst nach Wörtern ohne das erste im Satz.
    const imText = (t: string) => t.split(/[^\p{L}\p{N}-]+/u).filter(Boolean).slice(1).some((w) => formen.has(w.toLowerCase()));
    return analyse.abschnitte.filter((a) => (genannt ? a.belege.some((b) => b.gegenstand && formen.has(b.gegenstand.toLowerCase())) : imText(a.text)));
  });
  /** Die Textstellen stehen unter dem Bild; so sieht man, dass sich dort etwas geöffnet hat. */
  function insBild(el: HTMLElement, _name: string) {
    const holen = () => el.scrollIntoView({ block: "nearest", behavior: "smooth" });
    holen();
    return { update: holen };
  }
  const titelVon = (id: string) => analyse.jeQuelle.find((q) => q.quelleId === id)?.titel ?? "";

  type Knoten = { name: string; g?: Gegenstand; children?: Knoten[] };

  const blasen = $derived.by(() => {
    const wurzel = hierarchy<Knoten>({ name: "", children: gezeigt.map((g) => ({ name: g.name, g })) })
      .sum((d) => d.g?.nennungen ?? 0)
      .sort((a, b) => (b.value ?? 0) - (a.value ?? 0));
    return pack<Knoten>().size([breite, hoehe]).padding(4)(wurzel).leaves();
  });
  /** Nur so hoch, wie die Blasen reichen. */
  const oben = $derived(Math.min(...blasen.map((b) => b.y - b.r)) - 4);
  const bildhoehe = $derived(Math.max(...blasen.map((b) => b.y + b.r)) + 4 - oben);

  /** Divergierend mit grauer Mitte: −1 Kritik, 0 ausgeglichen, +1 Lob. */
  function farbe(s: number): string {
    const pol = s >= 0 ? "var(--positiv)" : "var(--negativ)";
    return `color-mix(in oklab, ${pol} ${Math.round(Math.abs(s) * 100)}%, var(--neutral))`;
  }

  // Beschriftung passend zur Blase, mit der echten Breite der Schrift gemessen und nie kleiner als
  // lesbare 10 px: erst in einer Zeile, sonst an einem Leerzeichen in zwei Zeilen. Was auch so nicht
  // passt, wird gekürzt; Name und Zahlen zeigen Hinweis und Tabelle.
  const MINDESTENS = 10;
  const KNAPP = 9;
  let messer: CanvasRenderingContext2D | null = null;
  function breiteVon(text: string, groesse: number): number {
    messer ??= document.createElement("canvas").getContext("2d");
    if (!messer) return text.length * groesse * 0.58;
    messer.font = `600 ${groesse}px "Open Sans", sans-serif`;
    return messer.measureText(text).width;
  }
  /** Breite einer Zeile im Kreis mit Radius r, deren Mitte dy über oder unter dem Mittelpunkt liegt. */
  const sehne = (r: number, dy: number, groesse: number) => 2 * Math.sqrt(Math.max(0, r * r - (Math.abs(dy) + groesse * 0.55) ** 2)) - 8;
  function beschriftung(r: number, name: string): { zeilen: string[]; groesse: number } | null {
    if (r < 16) return null;
    // Größte Schrift in einer Zeile und in zwei Zeilen (geteilt am Leerzeichen nahe der Mitte).
    let eine: { zeilen: string[]; groesse: number } | null = null;
    for (let groesse = Math.min(16, Math.floor(r / 2.6)); groesse >= MINDESTENS; groesse -= 0.5) {
      if (breiteVon(name, groesse) <= sehne(r, 0, groesse)) {
        eine = { zeilen: [name], groesse };
        break;
      }
    }
    let zwei: { zeilen: string[]; groesse: number } | null = null;
    const luecken = [...name.matchAll(/ /g)].map((m) => m.index ?? 0);
    if (luecken.length) {
      const mitte = luecken.reduce((a, b) => (Math.abs(b - name.length / 2) < Math.abs(a - name.length / 2) ? b : a));
      const zeilen = [name.slice(0, mitte), name.slice(mitte + 1)];
      for (let groesse = Math.min(15, Math.floor(r / 3)); groesse >= MINDESTENS; groesse -= 0.5) {
        if (zeilen.every((z) => breiteVon(z, groesse) <= sehne(r, groesse * 0.6, groesse))) {
          zwei = { zeilen, groesse };
          break;
        }
      }
    }
    // Zwei Zeilen nur, wenn die Schrift dadurch spürbar größer wird.
    if (zwei && (!eine || zwei.groesse >= eine.groesse + 2)) return zwei;
    if (eine) return eine;
    // Einzelne lange Wörter dürfen etwas kleiner werden, bevor sie gekürzt werden.
    if (breiteVon(name, KNAPP) <= sehne(r, 0, KNAPP)) return { zeilen: [name], groesse: KNAPP };
    for (let n = name.length - 1; n >= 5; n--) {
      const text = name.slice(0, n).trimEnd() + "…";
      if (breiteVon(text, KNAPP) <= sehne(r, 0, KNAPP)) return { zeilen: [text], groesse: KNAPP };
    }
    return null;
  }

  function tipp(e: MouseEvent | FocusEvent, g: Gegenstand) {
    zeigen(e, [g.name, nennungen(g.nennungen), `${NAME.positiv} ${g.positiv} · ${NAME.negativ} ${g.negativ}`, `${NAME.neutral} ${g.neutral} · ${NAME.gemischt} ${g.gemischt}`, `Saldo ${saldoGegenstand(g)}`]);
  }
</script>

<section class="karte">
  <h2>Was gelobt und kritisiert wird</h2>
  <div class="kopf">
    <p class="leise-text klein lesehilfe">
      {genannt ? "Jede Blase ist ein Thema, über das geurteilt wird. Je größer, desto öfter;" : "Jede Blase ist ein Thema. Je größer, desto öfter kommt es vor;"} je grüner, desto mehr Lob, je röter, desto mehr Kritik. Ein Klick zeigt die Textstellen dazu.
    </p>
    {#if filterSinnvoll}
      <label class="klein"><input type="checkbox" bind:checked={alle} /> Auch einmal genannte zeigen ({analyse.gegenstaende.length - mehrfach.length})</label>
    {/if}
  </div>

  {#if analyse.gegenstaende.length === 0}
    <p class="leer leise-text">
      {genannt ? "Keine Wertung nennt ein Thema." : "Noch keine Themen erkannt. Als Thema gelten großgeschriebene Wörter mitten im Satz, etwa Namen von Produkten oder Orten."}
    </p>
  {:else}
    <div class="feld" bind:clientWidth={breite}>
      <svg width={breite} height={bildhoehe} viewBox="0 {oben} {breite} {bildhoehe}" role="group" aria-label="Themen als Blasen">
        {#each blasen as b, i (b.data.name)}
          {@const g = b.data.g!}
          {@const s = beschriftung(b.r, g.name)}
          <g class="blase" transform="translate({b.x},{b.y})" style:animation-delay="{Math.min(i, 30) * 18}ms">
            <circle
              r={b.r}
              fill={farbe(g.saldo)}
              stroke="var(--karte)"
              stroke-width="2"
              role="button"
              tabindex="0"
              class:gewaehlt={wahl === g.name}
              aria-pressed={wahl === g.name}
              onclick={() => waehlen(g)}
              onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), waehlen(g))}
              aria-label="{g.name}: {nennungen(g.nennungen)}, Lob minus Kritik {saldo(g.saldo)}"
              onmousemove={(e) => tipp(e, g)}
              onfocus={(e) => tipp(e, g)}
              onmouseleave={verbergen}
              onblur={verbergen}
            />
            {#if s}
              <text text-anchor="middle" font-size={s.groesse}>
                {#each s.zeilen as z, j (j)}
                  <tspan x="0" dy={j === 0 ? `${0.35 - (s.zeilen.length - 1) * 0.6}em` : "1.2em"}>{z}</tspan>
                {/each}
              </text>
            {/if}
          </g>
        {/each}
      </svg>
    </div>

    {#if gewaehlt}
      <div class="stellen" aria-live="polite" use:insBild={gewaehlt.name}>
        <div class="stellen-kopf">
          <h3>„{gewaehlt.name}“ in {mehrzahl(stellen.length, "Textstelle", "Textstellen")}</h3>
          <button class="symbol" onclick={() => (wahl = "")} aria-label="Textstellen schließen"><Symbol name="schliessen" groesse={16} /></button>
        </div>
        <ul>
          {#each alleStellen ? stellen : stellen.slice(0, HOECHSTENS) as a (a.quelleId + a.nr)}
            <li>
              <span class="punkt" style:background={FARBE[a.klasse]}></span>
              <div>
                <p>{#each stuecke(a.text.trim(), a.belege) as s, i (i)}{#if s.beleg}<mark style:text-decoration-color={FARBE[s.beleg.richtung]}>{s.text}</mark>{:else}{s.text}{/if}{/each}</p>
                <p class="mini leise-text">{NAME[a.klasse]} · {titelVon(a.quelleId)}</p>
              </div>
            </li>
          {/each}
        </ul>
        {#if stellen.length > HOECHSTENS && !alleStellen}<button class="leise klein" onclick={() => (alleStellen = true)}>Alle {stellen.length} zeigen</button>{/if}
      </div>
    {/if}

    <div class="skala">
      <span class="klein leise-text">Farbe</span>
      <div class="verlauf-skala" aria-hidden="true"></div>
      <div class="marken klein leise-text"><span>nur Kritik</span><span>gleich viel</span><span>nur Lob</span></div>
    </div>
    <p class="leise-text klein">
      Themen mit nur ein oder zwei Nennungen sind unsicher.
      {genannt ? "Das Modell soll Personen nur als „Person“ nennen; sicher ist das nicht, Namen hier stammen dann aus dem Text." : "Die Erkennung ist eine Näherung (großgeschriebene Wörter ohne Füll- und Wertungswörter)."}
    </p>

    <details class="tabellenansicht">
      <summary>Als Tabelle</summary>
      <table class="tabelle">
        <thead><tr><th>Thema</th><th class="r">Nennungen</th><th class="r">Lob</th><th class="r">Kritik</th><th class="r">neutral</th><th class="r">gemischt</th><th class="r">Saldo (95 %)</th></tr></thead>
        <tbody>
          {#each analyse.gegenstaende as g (g.name)}
            <tr><td>{g.name}</td><td class="r">{g.nennungen}</td><td class="r">{g.positiv}</td><td class="r">{g.negativ}</td><td class="r">{g.neutral}</td><td class="r">{g.gemischt}</td><td class="r">{saldoGegenstand(g)}</td></tr>
          {/each}
        </tbody>
      </table>
      <p class="leise-text klein">Saldo: Anteil Lob minus Anteil Kritik, von −1 (nur Kritik) bis +1 (nur Lob). In Klammern das 95-%-Intervall.</p>
    </details>
  {/if}
</section>

<style>
  .kopf { display: flex; justify-content: space-between; align-items: center; gap: var(--a4); flex-wrap: wrap; margin: var(--a1) 0 var(--a3); }
  .lesehilfe { max-width: 72ch; }
  .kopf label { display: flex; align-items: center; gap: 6px; color: var(--text-2); cursor: pointer; }
  .kopf input { width: auto; margin: 0; }
  .feld { width: 100%; }
  svg { display: block; }
  .blase { transform-box: fill-box; transform-origin: center; animation: auf 0.45s cubic-bezier(0.2, 0.9, 0.3, 1.2) both; }
  .blase circle { cursor: pointer; }
  /* Kein eckiger Fokusrahmen um runde Blasen: der Rand der Blase selbst zeigt Zeiger und Fokus. */
  .blase circle:focus { outline: none; }
  .blase circle:hover, .blase circle:focus-visible, .blase circle.gewaehlt { stroke: var(--text); }
  /* Dunkle Schrift in beiden Modi: Die Blasen haben immer mittlere Töne. */
  text { fill: #10151c; font-weight: var(--halb); pointer-events: none; }
  @keyframes auf { from { opacity: 0; scale: 0.2; } }
  @media (prefers-reduced-motion: reduce) { .blase { animation: none; } }
  .stellen { margin: var(--a3) 0 var(--a4); padding: var(--a4) var(--a5); border-radius: var(--rund); background: var(--flaeche); }
  .stellen-kopf { display: flex; align-items: center; justify-content: space-between; gap: var(--a3); }
  .stellen ul { list-style: none; margin: var(--a2) 0 0; padding: 0; display: flex; flex-direction: column; gap: var(--a3); }
  .stellen li { display: flex; gap: var(--a1); align-items: baseline; }
  .stellen li p:first-child { font-size: var(--gr-h3); line-height: 1.55; max-width: 72ch; }
  .stellen mark { background: none; color: inherit; font-weight: var(--halb); text-decoration: underline 2px; text-underline-offset: 3px; }
  .stellen > button { margin-top: var(--a2); }
  .skala { display: grid; justify-content: start; grid-template-columns: auto minmax(160px, 280px); gap: var(--a1) var(--a3); align-items: center; margin: var(--a3) 0 var(--a2); }
  .verlauf-skala {
    height: 10px;
    border-radius: 5px;
    background: linear-gradient(90deg, var(--negativ), var(--neutral), var(--positiv));
  }
  .marken { grid-column: 2; display: flex; justify-content: space-between; }
  .leer { margin-top: var(--a2); }
</style>

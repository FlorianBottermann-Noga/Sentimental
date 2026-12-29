<script lang="ts">
  import type { Abschnitt, Analyse, Klasse } from "./typen";
  import { FARBE, NAME, KLASSEN_BEWERTBAR, istSorgfalt, istStrittig, stuecke, zeitangabe } from "./format";

  let { analyse }: { analyse: Analyse } = $props();

  let wahl = $state("");
  // Gewählte Quelle, sonst die erste (auch nach einer neuen Analyse gültig).
  const quelleId = $derived(analyse.jeQuelle.some((q) => q.quelleId === wahl) ? wahl : (analyse.jeQuelle[0]?.quelleId ?? ""));
  let gewaehlt: Abschnitt | null = $state(null);

  const abschnitte = $derived(analyse.abschnitte.filter((a) => a.quelleId === quelleId));
  /** Der Sorgfaltsmodus lässt Textstellen offen, bei denen die Modelle uneinig bleiben. */
  const mitStrittigen = $derived(istSorgfalt(analyse.verfahren));
  const ENTSCHIEDEN = { du: "von dir entschieden", beispiele: "mit deinen Beispielen entschieden" } as const;
  const klassenName = (a: Abschnitt) => (istStrittig(a) ? "strittig" : a.entscheid ? `${NAME[a.klasse]}, ${ENTSCHIEDEN[a.entscheid.von]}` : NAME[a.klasse]);
  const mitEntscheidungen = $derived(analyse.abschnitte.some((a) => a.entscheid));

  const HAUCH: Partial<Record<Klasse, string>> = {
    positiv: "var(--positiv-hauch)",
    negativ: "var(--negativ-hauch)",
    gemischt: "var(--gemischt-hauch)",
  };

  /** Die Einordnung für Screenreader: Einträge der Legende, damit der Text der Stelle vorgelesen wird. */
  const beschreibung = (a: Abschnitt) => (a.entscheid ? `legende-${a.klasse} legende-entschieden` : `legende-${a.klasse}`);

  function waehlen(a: Abschnitt) {
    gewaehlt = gewaehlt === a ? null : a;
  }
</script>

<div class="ansicht">
  <div class="karte text-karte">
    {#if analyse.jeQuelle.length > 1}
      <div class="chips" role="group" aria-label="Quelle">
        {#each analyse.jeQuelle as q (q.quelleId)}
          <button aria-pressed={q.quelleId === quelleId} class:an={q.quelleId === quelleId} onclick={() => ((wahl = q.quelleId), (gewaehlt = null))}>{q.titel}</button>
        {/each}
      </div>
    {/if}
    <ul class="legende oben">
      {#each KLASSEN_BEWERTBAR as kl (kl)}
        <li id="legende-{kl}"><span class="punkt" style:background={FARBE[kl]}></span>{NAME[kl]}</li>
      {/each}
      <li id="legende-nicht_beurteilbar"><span class="punktlinie"></span>{mitStrittigen ? "strittig oder nicht einordenbar" : "nicht einordenbar"}</li>
      {#if mitEntscheidungen}<li id="legende-entschieden"><span class="haken-probe"></span>von dir oder mit deinen Beispielen entschieden</li>{/if}
      <li class="leise-text">Unterstrichen: Beleg einer Wertung · Textstelle anklicken für Einzelheiten</li>
    </ul>
    <div class="fliesstext">
      {#each abschnitte as a (a.nr)}<span
          class="abschnitt"
          class:nb={a.klasse === "nicht_beurteilbar"}
          class:entschieden={!!a.entscheid}
          class:gewaehlt={gewaehlt === a}
          style:background={HAUCH[a.klasse] ?? "transparent"}
          role="button"
          tabindex="0"
          aria-pressed={gewaehlt === a}
          aria-describedby={beschreibung(a)}
          onclick={() => waehlen(a)}
          onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), waehlen(a))}
          >{#each stuecke(a.text, a.belege) as s, i (i)}{#if s.beleg}<mark style:text-decoration-color={FARBE[s.beleg.richtung]}>{s.text}</mark>{:else}{s.text}{/if}{/each}</span
        >{/each}
    </div>
  </div>

  <aside class="karte detail" aria-live="polite">
    {#if gewaehlt}
      <p class="klein leise-text">Textstelle {gewaehlt.nr}{#if gewaehlt.zeit !== undefined}{' · in der Aufnahme bei '}<span class="zahl">{zeitangabe(gewaehlt.zeit)}</span>{/if}</p>
      <p class="bewertung"><span class="punkt gross" style:background={FARBE[gewaehlt.klasse]}></span>{klassenName(gewaehlt)}</p>
      {#if gewaehlt.belege.length}
        <h3>Belege</h3>
        <ul class="belege">
          {#each gewaehlt.belege as b, i (i)}
            <li>
              <span class="punkt" style:background={FARBE[b.richtung]}></span>{#if b.gegenstand}<strong>{b.gegenstand}:</strong>&nbsp;{/if}„{b.wort}“
              <span class="leise-text">{NAME[b.richtung]}{b.verneint ? ", durch Verneinung umgedreht" : ""}</span>
            </li>
          {/each}
        </ul>
      {:else if gewaehlt.entscheid?.von === "du"}
        <p class="leise-text klein">Ohne Beleg: Du hast die Stelle im Training selbst eingeordnet.</p>
      {:else if gewaehlt.entscheid && gewaehlt.klasse !== "neutral"}
        <p class="leise-text klein">Ohne Beleg.</p>
      {:else if !istStrittig(gewaehlt)}
        <p class="leise-text klein">Keine Wertung gefunden.</p>
      {/if}
      {#if gewaehlt.hinweise.length}
        <h3>Hinweise</h3>
        <p class="klein">{gewaehlt.hinweise.join(" · ")}</p>
      {/if}
    {:else}
      <p class="leise-text klein">Wähle eine Textstelle, um zu sehen, warum sie so eingeordnet wurde.</p>
    {/if}
  </aside>
</div>

<style>
  .ansicht { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: var(--a4); align-items: start; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: var(--a3); }
  .chips .an { border-color: var(--text); font-weight: var(--halb); }
  .oben { margin: 0 0 var(--a4); }
  .fliesstext { white-space: pre-wrap; font-size: var(--gr-lesen); line-height: 1.85; max-width: 72ch; }
  .abschnitt { border-radius: 4px; padding: 2px 0; cursor: pointer; box-decoration-break: clone; -webkit-box-decoration-break: clone; }
  .abschnitt:hover { outline: 1px solid var(--linie); }
  .abschnitt.nb { text-decoration: underline dotted var(--text-3); text-underline-offset: 5px; }
  /* Strittige Stellen, die du oder deine Beispiele entschieden haben: Farbe ihres Urteils und ein
     kleines Häkchen dahinter (gepunktet bleibt allein „strittig oder nicht einordenbar“). */
  .abschnitt.entschieden::after,
  .haken-probe {
    content: "";
    display: inline-block;
    width: 0.6em;
    height: 0.6em;
    background: var(--text-3);
    -webkit-mask: var(--haken) center / contain no-repeat;
    mask: var(--haken) center / contain no-repeat;
  }
  .abschnitt.entschieden::after { margin-left: 3px; vertical-align: 0.4em; }
  .haken-probe { width: 10px; height: 10px; margin-right: 6px; }
  .ansicht { --haken: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath d='M2.5 8.5l3.5 3.5L13.5 4' fill='none' stroke='black' stroke-width='2.6' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E"); }
  .abschnitt.gewaehlt { outline: 2px solid var(--text); }
  mark { background: none; color: inherit; font-weight: var(--halb); text-decoration: underline 2.5px; text-underline-offset: 4px; }
  /* Wie im Text: gepunktet unterstrichen, ohne Farbe. */
  .punktlinie { display: inline-block; width: 16px; height: 9px; margin-right: 6px; vertical-align: 0; border-bottom: 2px dotted var(--text-3); }
  /* unter der Reiterleiste, die oben stehen bleibt */
  .detail { position: sticky; top: calc(42px + var(--a4)); display: flex; flex-direction: column; gap: var(--a2); }
  .bewertung { font-size: var(--gr-h2); font-weight: var(--dick); display: flex; align-items: center; }
  .punkt.gross { width: 14px; height: 14px; border-radius: 4px; margin-right: var(--a2); }
  .belege { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: var(--a1); font-size: var(--gr-text); }
  h3 { margin-top: var(--a2); }
  /* Schmales Fenster: der Text in voller Breite, die Einzelheiten darunter. Sie bleiben am
     unteren Rand sichtbar, damit sie bei langen Texten nicht weit unten verschwinden. */
  @media (max-width: 899px) {
    .ansicht { grid-template-columns: minmax(0, 1fr); }
    .detail { top: auto; bottom: var(--a3); max-height: 40vh; overflow-y: auto; padding: var(--a4); box-shadow: var(--schatten-hoch); }
  }
</style>

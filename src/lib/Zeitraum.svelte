<script lang="ts">
  // Aus welcher Zeit die Quellen stammen, und der Stichtag, der sie in davor und danach teilt.
  import { fokus } from "./fokus";
  import type { Projekt, Quellenzeit } from "./typen";
  import { api } from "./api";
  import { datumLang, mehrzahl } from "./format";

  let {
    projekt,
    gesperrt,
    stichtagSetzen,
  }: {
    projekt: Projekt;
    gesperrt: boolean;
    /** Beides leer entfernt den Stichtag. */
    stichtagSetzen: (name: string, datum: string) => Promise<boolean>;
  } = $props();

  const st = $derived(projekt.stichtag ?? null);

  let zeit: Quellenzeit | null = $state(null);
  /** Solange der Kern nicht geantwortet hat, steht nichts da (statt kurz „Noch ohne Datum“). */
  let bekannt = $state(false);
  // Neu fragen nur, wenn sich an den Quellen oder ihren Daten etwas ändert.
  const stand = $derived([projekt.id, ...projekt.quellen.map((q) => `${q.id}:${q.datum ?? ""}`)].join("|"));
  $effect(() => {
    const id = stand.split("|")[0];
    let gueltig = true;
    api.quellenzeit(id).then(
      (z) => {
        if (!gueltig) return;
        zeit = z;
        bekannt = true;
      },
      () => gueltig && (bekannt = false),
    );
    return () => {
      gueltig = false;
    };
  });

  let offen = $state(false);
  let name = $state("");
  let datum = $state("");

  function oeffnen() {
    name = st?.name ?? "";
    datum = st ? datumLang(st.datum) : "";
    offen = true;
  }
  async function speichern(e: SubmitEvent) {
    e.preventDefault();
    if (await stichtagSetzen(name.trim(), datum.trim())) offen = false;
  }
  const schliessen = (e: KeyboardEvent) => {
    if (e.key === "Escape") offen = false;
  };
</script>

<section class="karte">
  <div class="spalten">
    <div>
      <p class="ueberzeile">Zeitraum der Quellen</p>
      <p class="gross">
        {#if zeit}{zeit.kurz}{#if zeit.dauer}<span class="dauer">{zeit.dauer}</span>{/if}{:else if bekannt}Noch ohne Datum{:else}&nbsp;{/if}
      </p>
      <p class="klein leise-text">
        Gemeint ist, von wann die Texte stammen, nicht wovon sie handeln: Ein Artikel von 2024 über 1863 zählt zu 2024.
        {#if zeit?.quellenOhne}Bei {mehrzahl(zeit.quellenOhne, "Quelle", "Quellen")} fehlt das Datum noch.{:else if bekannt && !zeit}Gib bei jeder Quelle an, von wann sie stammt; ein Jahr genügt.{/if}
      </p>
    </div>
    <div>
      <p class="ueberzeile">Stichtag <span class="frei">freiwillig</span></p>
      {#if offen}
        <form onsubmit={speichern}>
          <div class="felder">
            <input bind:value={name} maxlength="60" placeholder="Ereignis, etwa Spieltag" aria-label="Name des Stichtags" use:fokus onkeydown={schliessen} />
            <input bind:value={datum} maxlength="40" placeholder="Datum, etwa 16.5.2026" aria-label="Datum des Stichtags" onkeydown={schliessen} />
          </div>
          <div class="zeile">
            <button type="submit" class="haupt" disabled={gesperrt || !name.trim() || !datum.trim()}>Speichern</button>
            <button type="button" class="leise" onclick={() => (offen = false)}>Abbrechen</button>
          </div>
        </form>
      {:else if st}
        <p class="gross">{st.name}<span class="dauer">{datumLang(st.datum)}</span></p>
        <p class="klein leise-text">Der Bericht vergleicht die Texte davor mit denen ab diesem Tag.</p>
        <div class="zeile">
          <button onclick={oeffnen} disabled={gesperrt}>Ändern</button>
          <button class="leise" onclick={() => stichtagSetzen("", "")} disabled={gesperrt}>Entfernen</button>
        </div>
      {:else}
        <p class="klein leise-text">Gab es ein Ereignis, nach dem sich der Ton geändert haben könnte, etwa ein Spiel, eine Eröffnung oder ein Gesetz? Der Bericht vergleicht dann davor und danach.</p>
        <div class="zeile"><button onclick={oeffnen} disabled={gesperrt}>Stichtag setzen</button></div>
      {/if}
    </div>
  </div>
</section>

<style>
  .spalten { display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: var(--a5) var(--a6); }
  .spalten > div { display: flex; flex-direction: column; gap: var(--a1); min-width: 0; }
  .gross { font-size: var(--gr-h2); font-weight: var(--dick); letter-spacing: -0.01em; line-height: 1.35; overflow-wrap: anywhere; }
  .dauer { margin-left: var(--a2); font-size: var(--gr-klein); font-weight: 400; letter-spacing: 0; color: var(--text-2); }
  .frei { text-transform: none; letter-spacing: 0; font-weight: 400; }
  form { display: flex; flex-direction: column; gap: var(--a2); }
  .felder { display: grid; grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr); gap: 6px; }
  .zeile { display: flex; gap: 6px; margin-top: var(--a1); }
</style>

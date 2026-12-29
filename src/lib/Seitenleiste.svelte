<script lang="ts">
  import type { CheckUebersicht, Ordner, ProjektKurz, SeitenleisteDaten } from "./typen";
  import { datum, mehrzahl } from "./format";
  import { hinweis } from "./tippzustand.svelte";
  import Menue, { type Eintrag } from "./Menue.svelte";
  import Symbol from "./Symbol.svelte";
  import Fortschrittsring from "./Fortschrittsring.svelte";

  let {
    daten,
    aktiv,
    offen,
    schwebend,
    umschalten,
    waehlen,
    neueAnalyse,
    ordnerAnlegen,
    ordnerUmbenennen,
    ordnerLoeschen,
    analyseUmbenennen,
    analyseLoeschen,
    verschieben,
    einstellungen,
    einstellungenOffen,
    stimmungscheck,
    checkOffen,
    check = null,
    laeuft = null,
  }: {
    daten: SeitenleisteDaten;
    /** Die offene Analyse. */
    aktiv: string | null;
    /** Aufgeklappt (breit) oder als schmale Leiste mit Symbolen. */
    offen: boolean;
    /** Liegt aufgeklappt über dem Inhalt (schmale Fenster). */
    schwebend: boolean;
    umschalten: () => void;
    waehlen: (id: string) => void;
    /** Neue Analyse, auf Wunsch gleich in einem Projekt. */
    neueAnalyse: (ordner: string | null) => void;
    ordnerAnlegen: (name: string) => Promise<boolean>;
    ordnerUmbenennen: (id: string, name: string) => Promise<boolean>;
    ordnerLoeschen: (o: Ordner) => void;
    analyseUmbenennen: (id: string, name: string) => Promise<boolean>;
    analyseLoeschen: (p: ProjektKurz) => void;
    /** Legt eine Analyse in ein Projekt (`null`: ohne Projekt). */
    verschieben: (id: string, ordner: string | null) => void;
    /** Öffnet oder schließt die Einstellungen (Modelle, Abschrift, Hilfe, Über die App). */
    einstellungen: () => void;
    einstellungenOffen: boolean;
    /** Öffnet oder schließt das Training (im Code: Stimmungs-Check). */
    stimmungscheck: () => void;
    checkOffen: boolean;
    /** Tagesziel und offene strittige Stellen; leer, solange nicht geladen. */
    check?: CheckUebersicht | null;
    /** Die Analyse, die gerade im Hintergrund rechnet. */
    laeuft?: string | null;
  } = $props();

  // Zugeklappte Projekte merkt sich die App auf diesem Rechner.
  const ZU = "seitenleiste-zu";
  let zu: string[] = $state(JSON.parse(localStorage.getItem(ZU) ?? "[]"));
  function umklappen(id: string) {
    zu = zu.includes(id) ? zu.filter((z) => z !== id) : [...zu, id];
    localStorage.setItem(ZU, JSON.stringify(zu));
  }

  const nachId = $derived(new Map(daten.analysen.map((p) => [p.id, p])));
  const ordnerVon = $derived(new Map(daten.ordner.flatMap((o) => o.analysen.map((a) => [a, o.id] as const))));
  const ohneOrdner = $derived(daten.analysen.filter((p) => !ordnerVon.has(p.id)));

  type Bearbeitung = { art: "analyse" | "ordner" | "neu"; id: string; wert: string; /** Bisheriger Name. */ alt: string };
  /** Was gerade umbenannt wird (oder ein neues Projekt). */
  let bearbeiten: Bearbeitung | null = $state(null);
  /** Diese Eingabe wird gerade gespeichert: Enter und das Verlassen des Felds melden beide, gespeichert wird einmal. */
  let speichert: Bearbeitung | null = null;
  /** Mit diesem Namen ist das Speichern schon gescheitert. */
  let gescheitert: string | null = null;

  function beginnen(art: Bearbeitung["art"], id = "", name = "") {
    gescheitert = null;
    bearbeiten = { art, id, wert: name, alt: name };
  }

  async function bearbeitenFertig(wie: "speichern" | "verlassen" | "verwerfen") {
    const b = bearbeiten;
    if (!b || speichert === b) return;
    const wert = b.wert.trim();
    // Wer das Feld nach einem Fehler unverändert verlässt, soll denselben Fehler nicht noch einmal sehen.
    if (wie === "verwerfen" || !wert || wert === b.alt || (wie === "verlassen" && wert === gescheitert)) {
      bearbeiten = null;
      return;
    }
    speichert = b;
    const ok = b.art === "neu" ? await ordnerAnlegen(wert) : b.art === "ordner" ? await ordnerUmbenennen(b.id, wert) : await analyseUmbenennen(b.id, wert);
    if (speichert === b) speichert = null;
    if (!ok) gescheitert = wert;
    else if (bearbeiten === b) bearbeiten = null;
  }

  function feldTasten(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      bearbeitenFertig("speichern");
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      bearbeitenFertig("verwerfen");
    }
  }

  function fokus(el: HTMLInputElement) {
    el.focus();
    el.select();
  }

  function analyseMenue(p: ProjektKurz): Eintrag[] {
    const hier = ordnerVon.get(p.id) ?? null;
    const ziele: Eintrag[] = daten.ordner.map((o) => ({ text: o.name, symbol: "ordner", gewaehlt: o.id === hier, aktion: () => o.id !== hier && verschieben(p.id, o.id) }));
    return [
      { text: "Umbenennen", symbol: "stift", aktion: () => beginnen("analyse", p.id, p.name) },
      ...(daten.ordner.length ? [{ art: "titel", text: "Verschieben nach" } as Eintrag, ...ziele] : []),
      ...(hier ? [{ text: "Aus dem Projekt nehmen", symbol: "hinaus", aktion: () => verschieben(p.id, null) } as Eintrag] : []),
      { art: "trenner" },
      { text: "Löschen …", symbol: "papierkorb", gefahr: true, aktion: () => analyseLoeschen(p) },
    ];
  }

  function ordnerMenue(o: Ordner): Eintrag[] {
    return [
      { text: "Neue Analyse hier", symbol: "plus", aktion: () => neueAnalyse(o.id) },
      { text: "Umbenennen", symbol: "stift", aktion: () => beginnen("ordner", o.id, o.name) },
      { art: "trenner" },
      { text: "Projekt löschen …", symbol: "papierkorb", gefahr: true, aktion: () => ordnerLoeschen(o) },
    ];
  }

  // Ziehen und Ablegen mit Zeigerereignissen: HTML-Ziehen ist unter Windows gesperrt, solange
  // die App Dateien aus dem Explorer annimmt. Mit der Tastatur geht es über „Verschieben nach“.
  let zug: { id: string; name: string; x: number; y: number; start: [number, number]; aktiv: boolean } | null = $state(null);
  /** Ablageziel unter dem Zeiger: Projekt, `null` für „ohne Projekt“, `undefined` für keins. */
  let ziel: string | null | undefined = $state(undefined);
  let klickSperre = false;

  function ziehenStart(e: PointerEvent, p: ProjektKurz) {
    if (e.button !== 0 || bearbeiten) return;
    zug = { id: p.id, name: p.name, x: e.clientX, y: e.clientY, start: [e.clientX, e.clientY], aktiv: false };
    window.addEventListener("pointermove", ziehenBewegen);
    window.addEventListener("pointerup", ziehenEnde);
    window.addEventListener("pointercancel", aufraeumen);
    window.addEventListener("keydown", ziehenTaste);
  }

  function ziehenBewegen(e: PointerEvent) {
    if (!zug) return;
    if (!zug.aktiv && Math.hypot(e.clientX - zug.start[0], e.clientY - zug.start[1]) < 6) return;
    zug = { ...zug, aktiv: true, x: e.clientX, y: e.clientY };
    const el = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-ziel]");
    ziel = el ? el.dataset.ziel || null : undefined;
  }

  function aufraeumen() {
    window.removeEventListener("pointermove", ziehenBewegen);
    window.removeEventListener("pointerup", ziehenEnde);
    window.removeEventListener("pointercancel", aufraeumen);
    window.removeEventListener("keydown", ziehenTaste);
    zug = null;
    ziel = undefined;
  }

  function ziehenEnde() {
    if (zug?.aktiv) {
      // Der Klick nach dem Loslassen soll die Analyse nicht öffnen.
      klickSperre = true;
      setTimeout(() => (klickSperre = false), 0);
      if (ziel !== undefined && ziel !== (ordnerVon.get(zug.id) ?? null)) verschieben(zug.id, ziel);
    }
    aufraeumen();
  }

  function ziehenTaste(e: KeyboardEvent) {
    if (e.key === "Escape") aufraeumen();
  }

  function oeffnen(id: string) {
    if (!klickSperre) waehlen(id);
  }

  /** Stand des Trainings: Zeilen für den Hinweis, in einem Satz für Screenreader. */
  const checkInfo = $derived([
    "Training: Modell verbessern",
    ...(check ? [check.heute >= check.tagesziel ? `Tagesziel erreicht (heute ${mehrzahl(check.heute, "Karte", "Karten")})` : `Heute ${check.heute} von ${mehrzahl(check.tagesziel, "Karte", "Karten")}`] : []),
    ...(check?.offen ? [mehrzahl(check.offen, "strittige Stelle wartet", "strittige Stellen warten")] : []),
  ]);

  function info(p: ProjektKurz) {
    return [p.name, `${mehrzahl(p.quellen, "Quelle", "Quellen")} · geändert am ${datum(p.geaendert)}`, p.id === laeuft ? "Wird gerade analysiert" : p.analysiert ? "" : "Noch nicht analysiert"];
  }
</script>

{#snippet analyseZeile(p: ProjektKurz, eingerueckt: boolean)}
  <div class="zeile analyse" class:aktiv={p.id === aktiv} class:eingerueckt class:gezogen={zug?.aktiv && zug.id === p.id}>
    {#if bearbeiten?.art === "analyse" && bearbeiten.id === p.id}
      <input class="feld" bind:value={bearbeiten.wert} maxlength="120" aria-label="Neuer Name der Analyse" use:fokus onkeydown={feldTasten} onblur={() => bearbeitenFertig("verlassen")} />
    {:else}
      <button class="name" use:hinweis={info(p)} aria-current={p.id === aktiv ? "page" : undefined} onclick={() => oeffnen(p.id)} onpointerdown={(e) => ziehenStart(e, p)}>
        <span class="text">{p.name}</span>
        {#if p.id === laeuft}<span class="rechnet" role="img" aria-label="wird gerade analysiert"></span>
        {:else if !p.analysiert}<span class="unfertig" role="img" aria-label="noch nicht analysiert"></span>{/if}
      </button>
      <div class="mehr"><Menue beschriftung="Mehr zu „{p.name}“" titel="Mehr" eintraege={analyseMenue(p)} /></div>
    {/if}
  </div>
{/snippet}

{#snippet neuesProjekt()}
  <button class="symbol klein-symbol" onclick={() => beginnen("neu")} aria-label="Neues Projekt" use:hinweis={"Neues Projekt: bündelt Analysen"}><Symbol name="ordnerplus" groesse={16} /></button>
{/snippet}

<aside class:offen class:schwebend aria-label="Seitenleiste">
  <div class="kopf">
    {#if offen}
      <div class="marke">
        <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true">
          <rect x="3" y="5" width="15" height="3.2" rx="1.6" fill="var(--positiv)" />
          <rect x="3" y="10.4" width="10" height="3.2" rx="1.6" fill="var(--neutral)" />
          <rect x="3" y="15.8" width="6" height="3.2" rx="1.6" fill="var(--negativ)" />
        </svg>
        <span>Sentimental</span>
      </div>
    {/if}
    <button class="symbol" onclick={umschalten} aria-expanded={offen} aria-label={offen ? "Seitenleiste einklappen" : "Seitenleiste ausklappen"} use:hinweis={offen ? "Einklappen" : "Ausklappen"}>
      <Symbol name="leiste" />
    </button>
  </div>

  {#if offen}
    <button class="neu" onclick={() => neueAnalyse(null)}><Symbol name="plus" groesse={16} /> Neue Analyse</button>

    <nav aria-label="Projekte und Analysen">
      <!-- Der Block „Projekte“ erscheint mit dem ersten Projekt; bis dahin genügt das Symbol neben „Analysen“. -->
      {#if daten.ordner.length || bearbeiten?.art === "neu"}
        <div class="abschnitt">
          <div class="ueber">
            <span class="ueberzeile">Projekte</span>
            {@render neuesProjekt()}
          </div>
          {#if bearbeiten?.art === "neu"}
            <div class="zeile">
              <input class="feld" bind:value={bearbeiten.wert} maxlength="120" placeholder="Name des Projekts" aria-label="Name des neuen Projekts" use:fokus onkeydown={feldTasten} onblur={() => bearbeitenFertig("verlassen")} />
            </div>
          {/if}
          {#each daten.ordner as o (o.id)}
            {@const auf = !zu.includes(o.id)}
            <div class="ordner" class:ziel={zug?.aktiv && ziel === o.id} data-ziel={o.id}>
              <div class="zeile">
                {#if bearbeiten?.art === "ordner" && bearbeiten.id === o.id}
                  <input class="feld" bind:value={bearbeiten.wert} maxlength="120" aria-label="Neuer Name des Projekts" use:fokus onkeydown={feldTasten} onblur={() => bearbeitenFertig("verlassen")} />
                {:else}
                  <button class="name" aria-expanded={auf} onclick={() => umklappen(o.id)} use:hinweis={o.name}>
                    <span class="pfeil" class:auf><Symbol name="pfeil" groesse={14} /></span>
                    <span class="text">{o.name}</span>
                    <span class="anzahl zahl">{o.analysen.length}</span>
                  </button>
                  <div class="mehr"><Menue beschriftung="Mehr zum Projekt „{o.name}“" titel="Mehr" eintraege={ordnerMenue(o)} /></div>
                {/if}
              </div>
              {#if auf}
                {#each o.analysen as id (id)}
                  {@const p = nachId.get(id)}
                  {#if p}{@render analyseZeile(p, true)}{/if}
                {:else}
                  <p class="hinweis eingerueckt">Leer. Zieh Analysen hierher.</p>
                {/each}
              {/if}
            </div>
          {/each}
        </div>
      {/if}

      <div class="abschnitt" class:ziel={zug?.aktiv && ziel === null} data-ziel="">
        <div class="ueber">
          <span class="ueberzeile">Analysen</span>
          {#if !daten.ordner.length && bearbeiten?.art !== "neu"}{@render neuesProjekt()}{/if}
        </div>
        {#each ohneOrdner as p (p.id)}
          {@render analyseZeile(p, false)}
        {:else}
          <p class="hinweis">
            {#if daten.analysen.length}Alle Analysen liegen in Projekten.{:else}Noch keine Analysen. Leg los mit „Neue Analyse“.{/if}
          </p>
        {/each}
      </div>
    </nav>

    <!-- Eine Zeile: das Zahnrad links, daneben die Karte „Training“ mit dem
         Tagesring als Symbol. In der schmalen Leiste stehen beide übereinander. -->
    <div class="fuss">
      <button class="symbol zahnrad" class:an={einstellungenOffen} onclick={einstellungen} aria-label="Einstellungen" use:hinweis={["Einstellungen", "Sprachmodelle, Abschrift, Hilfe und Lizenzen"]} aria-current={einstellungenOffen ? "page" : undefined}>
        <Symbol name="zahnrad" groesse={20} />
      </button>
      <button class="training" class:an={checkOffen} onclick={stimmungscheck} aria-label={checkInfo.join(" · ")} use:hinweis={checkInfo} aria-current={checkOffen ? "page" : undefined}>
        <span class="kachel"><Fortschrittsring wert={check?.heute ?? 0} ziel={check?.tagesziel ?? 5} /></span>
        <span class="beschriftung" aria-hidden="true">
          <span class="titel">Training</span>
          <span class="unter">Modell verbessern</span>
        </span>
        {#if check?.offen}<span class="wartet zahl" aria-hidden="true">{check.offen}</span>{/if}
      </button>
    </div>
  {:else}
    <div class="leiste">
      <button class="symbol" onclick={() => neueAnalyse(null)} aria-label="Neue Analyse" use:hinweis={"Neue Analyse"}><Symbol name="plus" /></button>
      <button class="symbol" onclick={() => (umschalten(), beginnen("neu"))} aria-label="Neues Projekt" use:hinweis={"Neues Projekt"}><Symbol name="ordnerplus" /></button>
      <span class="luecke"></span>
      <button class="symbol" class:an={checkOffen} onclick={stimmungscheck} aria-label={checkInfo.join(" · ")} use:hinweis={checkInfo} aria-current={checkOffen ? "page" : undefined}>
        <span class="ringfeld">
          <Fortschrittsring wert={check?.heute ?? 0} ziel={check?.tagesziel ?? 5} />
          {#if check?.offen}<span class="punkt" aria-hidden="true"></span>{/if}
        </span>
      </button>
      <button class="symbol" class:an={einstellungenOffen} onclick={einstellungen} aria-label="Einstellungen" use:hinweis={"Einstellungen"} aria-current={einstellungenOffen ? "page" : undefined}><Symbol name="zahnrad" /></button>
    </div>
  {/if}
</aside>

{#if zug?.aktiv}
  <div class="geist" style:left="{zug.x + 12}px" style:top="{zug.y + 10}px" aria-hidden="true">{zug.name}</div>
{/if}

<style>
  aside {
    display: flex;
    flex-direction: column;
    gap: var(--a2);
    height: 100vh;
    min-height: 0;
    padding: var(--a3) var(--a2);
    border-right: 1px solid var(--linie);
    background: var(--leiste);
    width: 60px;
    user-select: none;
  }
  aside.offen { width: 296px; padding: var(--a3); }
  aside.schwebend.offen {
    position: fixed;
    inset: 0 auto 0 0;
    z-index: 30;
    box-shadow: var(--schatten-hoch);
  }
  .kopf { display: flex; align-items: center; justify-content: space-between; gap: var(--a2); min-height: 36px; padding-left: 4px; }
  aside:not(.offen) .kopf { justify-content: center; padding-left: 0; }
  .marke { display: flex; align-items: center; gap: var(--a2); font-weight: 800; font-size: var(--gr-h3); letter-spacing: -0.01em; }
  .neu { display: flex; align-items: center; gap: var(--a2); justify-content: flex-start; font-weight: var(--halb); margin: var(--a1) 0 var(--a2); padding: 6px 12px; }
  nav { display: flex; flex-direction: column; gap: var(--a4); overflow-y: auto; flex: 1; min-height: 0; margin: 0 calc(-1 * var(--a2)); padding: 0 var(--a2) var(--a3); }
  .abschnitt { display: flex; flex-direction: column; gap: 1px; border-radius: var(--rund-k); }
  .ueber { display: flex; align-items: center; justify-content: space-between; padding: 0 2px 2px 8px; min-height: 28px; }
  .klein-symbol { width: 28px; height: 28px; }
  .zeile { position: relative; display: flex; align-items: center; border-radius: var(--rund-k); min-height: 34px; }
  .zeile:hover { background: var(--markiert); }
  .zeile.aktiv { background: var(--markiert); }
  .zeile.aktiv .name { font-weight: var(--halb); color: var(--text); }
  .zeile.gezogen { opacity: 0.45; }
  .name {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    border: none;
    background: transparent;
    padding: 6px 8px;
    min-height: 34px;
    text-align: left;
    color: var(--text);
    border-radius: var(--rund-k);
  }
  .name:hover:not(:disabled) { border-color: transparent; }
  .analyse .name { color: var(--text-2); }
  .analyse .name:hover { color: var(--text); }
  .eingerueckt .name, p.eingerueckt { padding-left: 30px; }
  .text { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .unfertig { width: 6px; height: 6px; border-radius: 50%; background: var(--text-3); opacity: 0.6; flex: none; }
  /* Rechnet gerade: ein ruhig pulsierender Punkt (ohne Bewegung, wenn das System sie abgestellt hat). */
  .rechnet { width: 7px; height: 7px; border-radius: 50%; background: var(--text); flex: none; animation: puls 1.6s ease-in-out infinite; }
  @keyframes puls { 50% { opacity: 0.25; } }
  @media (prefers-reduced-motion: reduce) { .rechnet { animation: none; } }
  .pfeil { display: inline-flex; color: var(--text-3); transition: transform 0.15s; flex: none; }
  .pfeil.auf { transform: rotate(90deg); }
  .anzahl { font-size: var(--gr-mini); color: var(--text-3); }
  .mehr { position: absolute; right: 2px; opacity: 0; }
  /* Das Menü erscheint beim Zeigen und bei Bedienung per Tastatur, nicht dauerhaft nach einem Mausklick. */
  .zeile:hover .mehr,
  .zeile:has(:focus-visible) .mehr,
  .mehr:has(:global([aria-expanded="true"])) { opacity: 1; }
  .zeile:hover .anzahl, .zeile:has(:focus-visible) .anzahl, .zeile:has(:global([aria-expanded="true"])) .anzahl { visibility: hidden; }
  .zeile:hover .name, .zeile:has(:focus-visible) .name { padding-right: 36px; }
  .mehr :global(button.symbol) { width: 28px; height: 28px; }
  .feld { margin: 2px 0; padding: 5px 8px; }
  .ordner { border-radius: var(--rund-k); transition: background 0.12s, box-shadow 0.12s; }
  /* Ablageziel beim Ziehen, ohne Grün: Grün heißt in der App „Lob“. */
  .ziel { background: var(--markiert); box-shadow: inset 0 0 0 1.5px var(--akzent); }
  .hinweis { font-size: var(--gr-mini); color: var(--text-3); padding: 4px 8px 6px; line-height: 1.45; }
  .fuss { display: flex; align-items: center; gap: 6px; border-top: 1px solid var(--linie); padding-top: var(--a2); }
  .zahnrad { width: 36px; height: 36px; flex: none; }
  .zahnrad :global(svg) { width: 20px; height: 20px; }
  .zahnrad.an { color: var(--text); background: var(--markiert); }
  /* Die Karte: Kachel mit dem Tagesring, Name und ein Satzteil, wozu sie da ist. Nur Grautöne. */
  .training {
    display: flex;
    align-items: center;
    gap: var(--a2);
    flex: 1;
    min-width: 0;
    min-height: 44px;
    padding: 4px 8px 4px 5px;
    border: 1px solid var(--linie);
    border-radius: var(--rund-k);
    background: var(--karte);
    color: var(--text);
    text-align: left;
  }
  .training:hover:not(:disabled) { border-color: var(--text-3); background: var(--karte); }
  .training.an, .training.an:hover:not(:disabled) { border-color: var(--text-3); background: var(--markiert); }
  .kachel {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: 6px;
    background: var(--flaeche);
    box-shadow: inset 0 0 0 1px var(--linie);
  }
  .beschriftung { display: flex; flex-direction: column; flex: 1; min-width: 0; line-height: 1.3; }
  .titel, .unter { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .titel { font-size: var(--gr-klein); font-weight: var(--halb); }
  .unter { font-size: var(--gr-mini); color: var(--text-3); }
  /* Wie viele strittige Stellen warten: eine ruhige Marke ohne Farbe (Farben heißen Lob und Kritik). */
  .wartet {
    display: grid;
    place-items: center;
    min-width: 22px;
    height: 22px;
    padding: 0 6px;
    flex: none;
    border-radius: 11px;
    background: var(--markiert);
    color: var(--text-2);
    font-size: var(--gr-mini);
    font-weight: var(--halb);
  }
  /* Ring und Punkt in einem eigenen Feld: WebKit setzt absolut gelegte Kinder eines Buttons sonst falsch. */
  .ringfeld { position: relative; display: block; width: 18px; height: 18px; }
  .punkt { position: absolute; top: -4px; right: -5px; width: 6px; height: 6px; border-radius: 50%; background: var(--text-2); }
  .leiste .symbol.an { color: var(--text); background: var(--markiert); }
  .leiste { display: flex; flex-direction: column; align-items: center; gap: var(--a1); flex: 1; padding-top: var(--a2); }
  .luecke { flex: 1; }
  .geist {
    position: fixed;
    z-index: 70;
    pointer-events: none;
    max-width: 240px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 6px 12px;
    border-radius: var(--rund-k);
    background: var(--karte);
    border: 1px solid var(--linie);
    box-shadow: var(--schatten-hoch);
    font-weight: var(--halb);
  }
</style>

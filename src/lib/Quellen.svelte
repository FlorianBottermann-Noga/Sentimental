<script lang="ts">
  import { fokus } from "./fokus";
  import { open } from "@tauri-apps/plugin-dialog";
  import type { Projekt, Quelle, QuellenKarte, Teil } from "./typen";
  import { BILDENDUNGEN, DATEIENDUNGEN, DOKUMENTENDUNGEN, FARBE, MEDIENENDUNGEN, TABELLENENDUNGEN, mehrzahl, datum, datumLang, quellenArt, quellenSymbol, zahl } from "./format";
  import { hinweis } from "./tippzustand.svelte";
  import Bestaetigen from "./Bestaetigen.svelte";
  import Symbol from "./Symbol.svelte";
  import ZeitraumKarte from "./Zeitraum.svelte";

  let {
    projekt,
    beschaeftigt,
    textHinzufuegen,
    dateienHinzufuegen,
    adresseHinzufuegen,
    entfernen,
    datumSetzen,
    stichtagSetzen,
    teil = null,
  }: {
    /** Bei einer neuen, noch nicht gespeicherten Analyse ohne Quellen. */
    projekt: Projekt | Pick<Projekt, "quellen" | "analyse">;
    beschaeftigt: boolean;
    textHinzufuegen: (titel: string, text: string, datum: string) => Promise<boolean>;
    dateienHinzufuegen: (pfade: string[]) => void;
    adresseHinzufuegen: (adresse: string) => Promise<boolean>;
    entfernen: (quelleId: string) => void;
    /** Gibt an, von wann eine Quelle stammt; leer entfernt die Angabe. */
    datumSetzen: (quelleId: string, eingabe: string) => Promise<boolean>;
    stichtagSetzen: (name: string, datum: string) => Promise<boolean>;
    /** Quellenteil der aktuellen Analyse: Lesehilfe und je Quelle die Verteilung (nur, wenn sie zu den Quellen passt). */
    teil?: (Teil & { karten: QuellenKarte[] }) | null;
  } = $props();

  /** Die Karte der Analyse zu einer Quelle, falls es sie gibt. */
  const karte = (id: string) => teil?.karten.find((k) => k.id === id) ?? null;

  /** Woher die Quelle stammt, wenn es nicht schon im Titel steht: Adresse oder Dateiname. */
  // „Stadtführer.txt“ unter „Stadtführer“ sagt nichts Neues.
  const herkunft = (q: Quelle) => (q.herkunft && q.herkunft !== q.titel && q.herkunft.replace(/\.[^.]*$/, "") !== q.titel ? q.herkunft : null);

  /** Die Angaben unter dem Titel, in der Reihenfolge des Berichts. */
  function angaben(q: Quelle): string[] {
    const liste: string[] = [];
    if (q.art === "adresse") liste.push(`abgerufen am ${datum(q.hinzugefuegt)}`);
    if (q.tabelle) {
      const t = q.tabelle;
      liste.push(mehrzahl(q.zeilen?.length ?? 0, "Zeile", "Zeilen"));
      liste.push(`Text aus „${t.textspalte}“` + (t.datumsspalte ? `, Datum aus „${t.datumsspalte}“` : "") + (t.gruppenspalte ? `, Gruppe aus „${t.gruppenspalte}“` : ""));
    } else {
      liste.push(`${zahl(q.zeichen)} Zeichen`);
    }
    if (q.erkennung?.art === "texterkennung") liste.push("Text per Texterkennung gelesen");
    if (q.erkennung?.art === "abschrift") liste.push("Aufnahme abgeschrieben");
    return liste;
  }

  /** Hat jede Zeile ein eigenes Datum? Dann gibt es für die Quelle keins anzugeben. */
  const jeZeile = (q: Quelle) => !!q.tabelle?.datumsspalte;
  /** Von wann die Quelle stammt und woher die App das weiß; `null` ohne Datum. */
  function zeit(q: Quelle): { text: string; art: string } | null {
    const k = karte(q.id);
    if (k?.datum) return { text: k.datum, art: k.datumArt ?? "" };
    if (jeZeile(q)) return { text: "Datum je Zeile", art: `aus „${q.tabelle?.datumsspalte}“` };
    return q.datum ? { text: datumLang(q.datum), art: q.datumVonHand ? "von Hand datiert" : "veröffentlicht" } : null;
  }

  /** Quelle, deren Datum gerade eingegeben wird. */
  let datiert: string | null = $state(null);
  let datumEingabe = $state("");
  function datumOeffnen(q: Quelle) {
    datumEingabe = q.datum ? datumLang(q.datum) : "";
    datiert = q.id;
  }
  async function datumSpeichern(e: SubmitEvent, id: string) {
    e.preventDefault();
    if (await datumSetzen(id, datumEingabe.trim())) datiert = null;
  }

  /** Lesehilfe über den Karten. */
  const lesehilfe = $derived(
    (projekt.quellen.length === 1 ? "Diese Quelle liegt der Analyse zugrunde." : `Diese ${projekt.quellen.length} Quellen liegen der Analyse zugrunde.`) +
      (projekt.quellen.some((q) => q.art === "adresse") ? " Seiten aus dem Netz wurden nur übernommen, wenn sie Textanalyse nicht untersagen (§ 44b UrhG)." : ""),
  );

  /** Breite eines Stücks der Verteilung in Prozent. */
  const breite = (k: QuellenKarte, n: number) => {
    const summe = k.verteilung.reduce((s, x) => s + x.anzahl, 0);
    return summe ? (n / summe) * 100 : 0;
  };

  type Weg = "text" | "adresse" | null;
  let weg: Weg = $state(null);
  let titel = $state("");
  let text = $state("");
  let textDatum = $state("");
  let adresse = $state("");
  let holt = $state(false);
  /** Quelle, deren Entfernen gerade bestätigt werden soll (die Analyse wird danach neu nötig). */
  let bestaetigen = $state<{ id: string; titel: string } | null>(null);
  /** Escape schließt das offene Eingabefeld, wie „Abbrechen“. */
  const schliessen = (e: KeyboardEvent) => {
    if (e.key === "Escape") weg = null;
  };

  async function dateienWaehlen() {
    const auswahl = await open({
      multiple: true,
      title: "Dateien hinzufügen",
      filters: [
        { name: "Alles Lesbare (Dokumente, Tabellen, Bilder, Audio, Video)", extensions: DATEIENDUNGEN },
        { name: "Dokumente (PDF, Word, ODT, HTML, Text)", extensions: DOKUMENTENDUNGEN },
        { name: "Tabellen (CSV, Excel, ODS)", extensions: TABELLENENDUNGEN },
        { name: "Bilder (PNG, JPEG, WebP, TIFF, GIF, BMP)", extensions: BILDENDUNGEN },
        { name: "Audio und Video (MP3, M4A, WAV, FLAC, Ogg, MP4, MOV, MKV, WebM)", extensions: MEDIENENDUNGEN },
        { name: "Alle Dateien", extensions: ["*"] },
      ],
    });
    if (auswahl === null) return;
    dateienHinzufuegen(Array.isArray(auswahl) ? auswahl : [auswahl]);
  }

  async function textAbsenden(e: SubmitEvent) {
    e.preventDefault();
    if (await textHinzufuegen(titel.trim(), text, textDatum.trim())) {
      titel = "";
      text = "";
      textDatum = "";
      weg = null;
    }
  }

  async function adresseAbsenden(e: SubmitEvent) {
    e.preventDefault();
    holt = true;
    try {
      if (await adresseHinzufuegen(adresse.trim())) {
        adresse = "";
        weg = null;
      }
    } finally {
      holt = false;
    }
  }
</script>

<section class="karte">
  <div class="kopf">
    <h2>Quellen {#if projekt.quellen.length}<span class="anzahl zahl">{projekt.quellen.length}</span>{/if}</h2>
    <!-- Ohne Quellen stehen dieselben drei Wege groß darunter. -->
    {#if projekt.quellen.length}
      <div class="wege" role="group" aria-label="Quelle hinzufügen">
        <button class:an={weg === "text"} aria-pressed={weg === "text"} onclick={() => (weg = weg === "text" ? null : "text")} disabled={beschaeftigt && weg !== "text"}>Text einfügen</button>
        <button onclick={dateienWaehlen} disabled={beschaeftigt}>Dateien wählen …</button>
        <button class:an={weg === "adresse"} aria-pressed={weg === "adresse"} onclick={() => (weg = weg === "adresse" ? null : "adresse")} disabled={beschaeftigt && weg !== "adresse"}>Webseite holen</button>
      </div>
    {/if}
  </div>
  {#if teil && projekt.quellen.length && weg === null}
    <p class="lesehilfe leise-text klein">{lesehilfe}</p>
  {/if}

  {#if weg === "text"}
    <form class="eingabe" onsubmit={textAbsenden}>
      <div class="felder">
        <input bind:value={titel} placeholder="Titel (freiwillig)" maxlength="120" aria-label="Titel" use:fokus onkeydown={schliessen} />
        <input bind:value={textDatum} placeholder="Von wann? Etwa 14.5.2026 oder 1863" maxlength="40" aria-label="Von wann der Text stammt (freiwillig)" onkeydown={schliessen} />
      </div>
      <textarea bind:value={text} placeholder="Text hier einfügen …" aria-label="Text" onkeydown={schliessen}></textarea>
      <div class="zeile">
        <button type="submit" class="haupt" disabled={!text.trim() || beschaeftigt}>Hinzufügen</button>
        <button type="button" class="leise" onclick={() => (weg = null)}>Abbrechen</button>
      </div>
    </form>
  {:else if weg === "adresse"}
    <form class="eingabe" onsubmit={adresseAbsenden}>
      <div class="zeile">
        <input class="adresse" bind:value={adresse} placeholder="https://…" inputmode="url" autocomplete="off" spellcheck="false" aria-label="Adresse der Webseite oder Datei" use:fokus onkeydown={schliessen} />
        <button type="submit" class="haupt" disabled={!adresse.trim() || beschaeftigt}>{holt ? "Wird geholt …" : "Holen"}</button>
        <button type="button" class="leise" onclick={() => (weg = null)} disabled={holt}>Abbrechen</button>
      </div>
      <p class="leise-text klein formhilfe">
        Webseiten öffnen im Lesemodus ohne Menüs und Werbung; du siehst vor dem Übernehmen, was analysiert wird. Dateien aus dem Netz gehen auch (PDF, Word, Tabellen, Bilder, Aufnahmen). Hat der Anbieter die Textanalyse untersagt (§ 44b UrhG), holt die App nichts.
      </p>
    </form>
  {/if}

  {#if projekt.quellen.length}
    <ul class="raster">
      {#each projekt.quellen as q (q.id)}
        {@const k = karte(q.id)}
        {@const woher = herkunft(q)}
        <li class="quelle">
          <div class="quelle-kopf">
            <span class="rahmen"><Symbol name={quellenSymbol(q)} groesse={18} /></span>
            <span class="ueberzeile">{quellenArt(q)}</span>
            <button class="symbol weg" onclick={() => (bestaetigen = { id: q.id, titel: q.titel })} disabled={beschaeftigt} aria-label="„{q.titel}“ entfernen" use:hinweis={"Entfernen"}>
              <Symbol name="papierkorb" groesse={16} />
            </button>
          </div>
          <h3 class="titel" use:hinweis={q.titel}>{q.titel}</h3>
          {#if woher}<p class="herkunft" use:hinweis={woher}>{woher}</p>{/if}
          <p class="angaben">{angaben(q).join(" · ")}</p>
          {#if datiert === q.id}
            <form class="datum-form" onsubmit={(e) => datumSpeichern(e, q.id)}>
              <input bind:value={datumEingabe} maxlength="40" placeholder="14.5.2026, Mai 2026 oder 1863" aria-label="Von wann stammt „{q.titel}“?" use:fokus onkeydown={(e) => e.key === "Escape" && (datiert = null)} />
              <button type="submit" disabled={beschaeftigt || (!datumEingabe.trim() && !q.datum)}>{datumEingabe.trim() || !q.datum ? "Speichern" : "Entfernen"}</button>
              <button type="button" class="symbol" onclick={() => (datiert = null)} aria-label="Abbrechen"><Symbol name="schliessen" groesse={14} /></button>
            </form>
          {:else}
            {@const z = zeit(q)}
            {#if jeZeile(q)}
              <p class="zeit"><strong>{z?.text}</strong> · {z?.art}</p>
            {:else}
              <button class="zeit" class:fehlt={!z} onclick={() => datumOeffnen(q)} disabled={beschaeftigt} use:hinweis={z ? "Datum ändern" : "Von wann stammt der Text? Ein Jahr genügt."}>
                {#if z}<strong>{z.text}</strong> · {z.art}{:else}+ Datum angeben{/if}
              </button>
            {/if}
          {/if}
          {#each q.hinweise as h, i (i)}
            <p class="hinweis">{h}</p>
          {/each}
          {#if k}
            <div class="fuss">
              <div class="verteilung" role="img" aria-label={k.zusammenfassung}>
                {#each k.verteilung.filter((x) => x.anzahl > 0) as x (x.klasse)}
                  <span style:width="{breite(k, x.anzahl)}%" style:background={FARBE[x.klasse]} use:hinweis={`${x.bezeichnung}: ${zahl(x.anzahl)}`}></span>
                {/each}
              </div>
              <span>{k.zusammenfassung}</span>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
    <details class="tabellenansicht">
      <summary>Prüfsummen</summary>
      <p class="leise-text klein lesehilfe">Deine Quellen bleiben unverändert gespeichert. Die Prüfsumme (SHA-256) zeigt, ob ein Text genau derselbe ist.</p>
      <table class="tabelle">
        <thead><tr><th>Quelle</th><th>Prüfsumme (SHA-256)</th></tr></thead>
        <tbody>
          {#each projekt.quellen as q (q.id)}
            <tr><td>{q.titel}</td><td class="pruefsumme">{q.sha256}</td></tr>
          {/each}
        </tbody>
      </table>
    </details>
  {:else if weg === null}
    <p class="leise-text klein lesehilfe">Was soll analysiert werden? Du kannst mehrere Quellen verbinden.</p>
    <div class="kacheln" role="group" aria-label="Quelle hinzufügen">
      <button class="kachel" onclick={() => (weg = "text")} disabled={beschaeftigt}>
        <span class="rahmen"><Symbol name="text" groesse={20} /></span>
        <strong>Text einfügen</strong>
        <span class="leise-text klein">Aus der Zwischenablage oder selbst geschrieben</span>
      </button>
      <button class="kachel" onclick={dateienWaehlen} disabled={beschaeftigt}>
        <span class="rahmen"><Symbol name="dokument" groesse={20} /></span>
        <strong>Dateien wählen …</strong>
        <span class="leise-text klein">Oder zieh sie einfach ins Fenster</span>
      </button>
      <button class="kachel" onclick={() => (weg = "adresse")} disabled={beschaeftigt}>
        <span class="rahmen"><Symbol name="webseite" groesse={20} /></span>
        <strong>Webseite holen</strong>
        <span class="leise-text klein">Ohne Menüs und Werbung, du prüfst sie vorher</span>
      </button>
    </div>
    <p class="leise-text mini formate">
      <span>Dokumente (PDF, Word, ODT, HTML, Text)</span> · <span>Tabellen (CSV, Excel, ODS)</span> · <span>Bilder und Scans</span> · <span>Audio und Video</span>
    </p>
    <p class="leise-text mini">Deine Quellen bleiben unverändert gespeichert. So lässt sich jedes Ergebnis nachprüfen.</p>
  {/if}
</section>

{#if "id" in projekt && projekt.quellen.length}
  <ZeitraumKarte {projekt} gesperrt={beschaeftigt} {stichtagSetzen} />
{/if}

{#if bestaetigen}
  <Bestaetigen
    titel="Quelle „{bestaetigen.titel}“ entfernen?"
    text={`Sie und ihr Original werden aus dieser Analyse entfernt.${projekt.analyse ? " Das Ergebnis passt dann nicht mehr zu den Quellen: Du musst danach neu analysieren." : ""}`}
    ja="Entfernen"
    fertig={(ja) => {
      const id = bestaetigen?.id;
      bestaetigen = null;
      if (ja && id) entfernen(id);
    }} />
{/if}

<style>
  .kopf { display: flex; align-items: center; justify-content: space-between; gap: var(--a3); flex-wrap: wrap; }
  .anzahl { font-size: var(--gr-klein); font-weight: var(--halb); color: var(--text-3); margin-left: var(--a1); }
  .wege { display: flex; gap: 6px; flex-wrap: wrap; }
  .wege .an { border-color: var(--text); background: var(--markiert); }
  .eingabe { display: flex; flex-direction: column; gap: var(--a2); margin-top: var(--a4); }
  .eingabe p { max-width: 72ch; }
  .zeile { display: flex; gap: 6px; }
  .felder { display: grid; grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr); gap: 6px; }
  .zeit { align-self: flex-start; margin-top: var(--a1); padding: 0; min-height: 0; border: none; background: none; text-align: left; font-size: var(--gr-mini); color: var(--text-2); }
  .zeit strong { font-weight: var(--halb); color: var(--text); }
  button.zeit:hover:not(:disabled) { text-decoration: underline; text-underline-offset: 3px; }
  .zeit.fehlt { color: var(--text-3); }
  .datum-form { display: flex; gap: var(--a1); align-items: center; margin-top: var(--a1); }
  .datum-form input { min-width: 0; flex: 1; padding: 4px 8px; font-size: var(--gr-klein); }
  .datum-form button { min-height: 28px; padding: 2px 10px; font-size: var(--gr-klein); }
  .datum-form button.symbol { width: 28px; height: 28px; padding: 0; }
  .adresse { flex: 1; min-width: 0; }
  .lesehilfe { margin-top: var(--a1); max-width: 72ch; }
  .raster { list-style: none; padding: 0; margin: var(--a4) 0 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: var(--a3); }
  .quelle { display: flex; flex-direction: column; gap: 2px; min-width: 0; padding: var(--a4) var(--a4) var(--a4) var(--a5); border: 1px solid var(--linie); border-radius: var(--rund); background: var(--karte); }
  .quelle-kopf { display: flex; align-items: center; gap: var(--a2); margin-bottom: var(--a2); }
  .rahmen { display: inline-grid; place-items: center; width: 32px; height: 32px; flex: none; border-radius: var(--rund-k); background: var(--markiert); color: var(--text-2); }
  .quelle-kopf .ueberzeile { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .titel { font-size: var(--gr-h3); font-weight: var(--dick); line-height: 1.35; overflow-wrap: anywhere; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .herkunft { font-size: var(--gr-mini); color: var(--text-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .angaben { font-size: var(--gr-mini); color: var(--text-3); overflow-wrap: anywhere; }
  .hinweis { margin-top: var(--a2); padding: 6px 10px; border-radius: var(--rund-k); background: var(--warn-grund); color: var(--warn-text); font-size: var(--gr-mini); line-height: 1.45; }
  .fuss { margin-top: auto; padding-top: var(--a3); display: flex; flex-direction: column; gap: 6px; font-size: var(--gr-mini); color: var(--text-2); }
  .verteilung { display: flex; gap: 2px; height: 8px; }
  .verteilung span { min-width: 3px; height: 100%; border-radius: 2px; }
  .verteilung span:first-child { border-top-left-radius: 4px; border-bottom-left-radius: 4px; }
  .verteilung span:last-child { border-top-right-radius: 4px; border-bottom-right-radius: 4px; }
  .pruefsumme { font-size: var(--gr-mini); color: var(--text-2); overflow-wrap: anywhere; user-select: text; -webkit-user-select: text; }
  .tabellenansicht .lesehilfe { margin: var(--a2) 0; }
  .weg { opacity: 0; width: 28px; height: 28px; flex: none; margin: -4px -6px -4px 0; }
  .quelle:hover .weg, .weg:focus-visible { opacity: 1; }
  @media (hover: none) { .weg { opacity: 1; } }
  .kacheln { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: var(--a3); margin: var(--a4) 0; }
  .kachel { display: flex; flex-direction: column; align-items: flex-start; gap: var(--a1); padding: var(--a5); text-align: left; border-radius: var(--rund); }
  .kachel .rahmen { margin-bottom: var(--a2); }
  .kachel strong { font-size: var(--gr-h3); font-weight: var(--dick); }
  .kachel:hover:not(:disabled) { background: var(--markiert); }
  .kachel:hover:not(:disabled) .rahmen { background: var(--karte); }
  .formate + p { margin-top: var(--a1); }
  .formate span { white-space: nowrap; }
</style>

<script lang="ts">
  import { onMount } from "svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { listen } from "@tauri-apps/api/event";
  import { api, fehlertext } from "./lib/api";
  import type { Exportformat } from "./lib/api";
  import type { AbschriftStand, AnalyseFortschritt, AnalyseSchritt, CheckUebersicht, EinleseFortschritt, Grafiken, Leseseite, OffeneTabelle, Ordner, Projekt, SeitenleisteDaten, Spielfortschritt } from "./lib/typen";
  import { analyseAktuell, datum, dauer, fortschreiben, groesse, dateiname as nameAusPfad, imSatz, istMedien, istSorgfalt, istStrittig, istTabelle, mehrzahl, prozent, zahl } from "./lib/format";
  import { hinweis } from "./lib/tippzustand.svelte";
  import Seitenleiste from "./lib/Seitenleiste.svelte";
  import Bericht from "./lib/Bericht.svelte";
  import Quellen from "./lib/Quellen.svelte";
  import Textansicht from "./lib/Textansicht.svelte";
  import Gegenstaende from "./lib/Gegenstaende.svelte";
  import Tipp from "./lib/Tipp.svelte";
  import Tabellendialog from "./lib/Tabellendialog.svelte";
  import Lesemodus from "./lib/Lesemodus.svelte";
  import Modellwahl from "./lib/Modellwahl.svelte";
  import Einstellungen from "./lib/Einstellungen.svelte";
  import { modelle, stand as modelleLesen, beobachten as modelleBeobachten, meldungen as modellMeldungen, aktivesVerfahren, aktivieren as modellAktivieren, laden as modellLaden } from "./lib/modelle.svelte";
  import Abschriftdialog from "./lib/Abschriftdialog.svelte";
  import Hilfe from "./lib/Hilfe.svelte";
  import Ueber from "./lib/Ueber.svelte";
  import Pruefen from "./lib/Pruefen.svelte";
  import Stimmungscheck from "./lib/Stimmungscheck.svelte";
  import Wortwolke from "./lib/Wortwolke.svelte";
  import Menue, { type Eintrag } from "./lib/Menue.svelte";
  import Bestaetigen from "./lib/Bestaetigen.svelte";
  import Symbol from "./lib/Symbol.svelte";

  /** „training“ hat keinen eigenen Reiter: Es öffnet sich aus dem Bericht und dem Menü und führt dorthin zurück. */
  type Ansicht = "bericht" | "themen" | "textstellen" | "quellen" | "training";
  const ANSICHTEN: { id: Ansicht; name: string }[] = [
    { id: "bericht", name: "Bericht" },
    { id: "themen", name: "Themen" },
    { id: "textstellen", name: "Textstellen" },
    { id: "quellen", name: "Quellen" },
  ];

  let programm = $state("Sentimental");
  let leiste: SeitenleisteDaten = $state({ ordner: [], analysen: [] });
  let projekt: Projekt | null = $state(null);
  let ansicht: Ansicht = $state("bericht");
  /** Eine neue Analyse im Formular. Gespeichert wird sie erst mit „Anlegen“ oder der ersten Quelle; `zurueck` ist die Analyse, die vorher offen war. */
  type Entwurf = { ordner: string | null; zurueck: string | null };
  let entwurf: Entwurf | null = $state(null);
  const NAME_NEU = "Neue Analyse";
  /** Von der ersten Quelle angelegt: Kommt die Quelle nicht zustande, wird daraus wieder der Entwurf. */
  let frisch: { id: string; entwurf: Entwurf } | null = null;
  /** Zählt die geöffneten Analysen und Entwürfe. Wird ein Entwurf angelegt, bleibt die Zahl und damit, was gerade eingegeben wird. */
  let offenNr = $state(0);
  /** So viele Arbeiten laufen gerade. Gezählt, weil sie sich überschneiden: Umbenennen in der Seitenleiste beendet kein laufendes Einlesen. */
  let arbeiten = $state(0);
  const beschaeftigt = $derived(arbeiten > 0);
  let meldung: { art: "fehler" | "info"; text: string } | null = $state(null);
  let meldungsuhr: ReturnType<typeof setTimeout> | undefined;
  /** Name und Frage der offenen Analyse werden bearbeitet. */
  let kopfBearbeiten = $state(false);
  let neuerName = $state("");
  let neueFrage = $state("");
  /** Rückfrage vor dem Löschen. */
  let rueckfrage: { titel: string; text: string; ja: string; weiter: () => void } | null = $state(null);

  // Seitenleiste: aufgeklappt oder schmal; in kleinen Fenstern liegt sie aufgeklappt über dem Inhalt.
  const SCHMAL = window.matchMedia("(max-width: 899px)");
  let schmal = $state(SCHMAL.matches);
  let leisteOffen = $state(localStorage.getItem("seitenleiste-offen") !== "nein");
  let leisteSchwebt = $state(false);
  const leisteAuf = $derived(schmal ? leisteSchwebt : leisteOffen);
  function leisteUmschalten() {
    if (schmal) leisteSchwebt = !leisteSchwebt;
    else {
      leisteOffen = !leisteOffen;
      localStorage.setItem("seitenleiste-offen", leisteOffen ? "ja" : "nein");
    }
  }
  /** Das Projekt (Ordner), in dem die offene Analyse liegt (oder die neue liegen wird). */
  const ordnerDerAnalyse = $derived.by(() => {
    const id = projekt?.id;
    const ziel = entwurf?.ordner;
    return leiste.ordner.find((o) => (id ? o.analysen.includes(id) : o.id === ziel)) ?? null;
  });
  /** Bericht und Wortwolke zur aktuellen Analyse (aus dem Kern). */
  let grafiken: Grafiken | null = $state(null);
  /** Warum die Grafiken fehlen, falls der Kern sie nicht liefern konnte; `grafikVersuch` stößt sie neu an. */
  let grafikFehler = $state("");
  let grafikVersuch = $state(0);
  /** Zu welcher Analyse `grafiken` gehört. */
  let grafikenVon: string | null = null;
  const grafikenErneut = () => (grafikVersuch += 1);
  // Neu schreiben nur, wenn sich etwas ändert, das im Bericht steht: Analyse, Zählung (etwa durch
  // Entscheidungen im Training), Name, Frage, Stichtag, ein Datum oder die Zusammenfassung.
  const grafikStand = $derived.by(() => {
    const p: Projekt | null = projekt;
    const worum = p?.zusammenfassung?.ueberschrift ?? "";
    // Vor der ersten Analyse gibt es höchstens „Worum es geht“ zu lesen.
    if (p && !p.analyse && p.zusammenfassung) return [p.id, worum, ...p.quellen.map((q) => q.id)].join("|");
    if (!p?.analyse) return null;
    const a = p.analyse;
    const zaehlung = a.kennzahlen.anteile.map((x) => x.anzahl).join(",");
    const entschieden = a.abschnitte.filter((x) => x.entscheid).length;
    const zeit = [p.stichtag?.name, p.stichtag?.datum, ...p.quellen.map((q) => q.datum)].join(",");
    return [p.id, a.erstellt, a.beispiele, zaehlung, entschieden, p.name, p.frage, zeit, worum].join("|");
  });
  $effect(() => {
    const stand = grafikStand;
    void grafikVersuch;
    grafikFehler = "";
    const id = stand?.split("|")[0] ?? null;
    // Ändert sich nur etwas an derselben Analyse, bleibt der alte Bericht stehen, bis der neue da ist.
    if (id !== grafikenVon) grafiken = null;
    grafikenVon = id;
    if (!id) return;
    let gueltig = true;
    api.grafiken(id).then(
      (g) => gueltig && (grafiken = g),
      (e) => {
        if (!gueltig) return;
        grafiken = null;
        grafikFehler = fehlertext(e);
      },
    );
    return () => {
      gueltig = false;
    };
  });
  /** „Worum es geht“ zur offenen Analyse, solange ihre erste Auswertung noch aussteht. */
  const vorab = $derived.by(() => {
    const [p, g]: [Projekt | null, Grafiken | null] = [projekt, grafiken];
    return p && !p.analyse ? (g?.bericht ?? null) : null;
  });
  /** Dateien werden gerade über das Fenster gezogen. */
  let ziehen = $state(false);
  /** Tabellen, deren Spalten noch zu wählen sind (eine nach der anderen). */
  let offeneTabellen: OffeneTabelle[] = $state([]);
  /** Zählt die Tabellen, damit auch dieselbe Datei zweimal nacheinander gewählt werden kann. */
  let tabellenNr = 0;
  /** Eine geholte Webseite, die im Lesemodus auf das Übernehmen wartet. */
  let offeneSeite: { projektId: string; seite: Leseseite } | null = $state(null);
  /** Die Einstellungen stehen statt der Analyse im Hauptbereich. */
  let einstellungenOffen = $state(false);
  /** Das Training über alle Analysen steht statt der Analyse im Hauptbereich. */
  let checkOffen = $state(false);
  /** Tagesziel, Serie, Stufe und offene strittige Stellen für die Seitenleiste. */
  let check: CheckUebersicht | null = $state(null);
  /** Das aktive Verfahren; ohne ist Analysieren nicht möglich. */
  const modellAktiv = $derived(aktivesVerfahren(modelle.stand));
  /** Fehlt ein aktives Verfahren (und könnte es eines geben)? */
  const modellFehlt = $derived(!!modelle.stand && !modellAktiv);
  /** Der Weg zum ersten Bericht auf der Startseite. Fehlt das Sprachmodell, beginnt er damit. */
  const schritte: [string, string][] = $derived([
    ...(modellFehlt ? [[modelle.stand?.sorgfalt.bereit ? "Sorgfaltsmodus aktivieren" : "Sorgfaltsmodus laden", "einmalig; er bewertet deine Texte nur auf diesem Rechner"] as [string, string]] : []),
    ["Analyse anlegen", "und die Frage notieren, die dich interessiert"],
    ["Quellen hinzufügen", "Texte einfügen, Dateien hineinziehen oder Webseiten holen"],
    ["Analysieren und teilen", "als PDF, HTML oder Bild für Blog und soziale Netze"],
  ]);
  /** Die Analyse, die gerade im Hintergrund läuft (es läuft immer nur eine). */
  let laufend: { id: string; name: string } | null = $state(null);
  /** Fortschritt der laufenden Analyse; im Sorgfaltsmodus dazu der Schritt. */
  let analyse: AnalyseFortschritt | null = $state(null);
  let gemeldet = $state<{ schritt: AnalyseSchritt; um: number } | null>(null);
  let jetzt = $state(Date.now());
  /** Der zuletzt gemeldete Schritt, bis zur nächsten Meldung fortgeschrieben. */
  const schritt = $derived(gemeldet ? fortschreiben(gemeldet.schritt, (jetzt - gemeldet.um) / 1000) : null);
  $effect(() => {
    if (!laufend) return;
    const uhr = setInterval(() => (jetzt = Date.now()), 10_000);
    return () => clearInterval(uhr);
  });
  /** Analysen mit gesicherten Antworten eines abgebrochenen Laufs. */
  let unterbrochen: string[] = $state([]);
  /** „Anhalten“ ist gedrückt: für die Analyse und für das Einlesen getrennt, denn beides kann gleichzeitig laufen. */
  let analyseHaeltAn = $state(false);
  let einlesenAbbricht = $state(false);
  /** Läuft die Analyse, die gerade offen ist? Dann bleiben ihre Quellen gesperrt. */
  const hierLaeuft = $derived(offeneLaeuft());
  // In einer Funktion, weil TypeScript die Zustände oben sonst für immer `null` hält.
  function offeneLaeuft(): boolean {
    return !!projekt && laufend?.id === projekt.id;
  }
  const gesperrt = $derived(beschaeftigt || hierLaeuft);
  /** Abschriftmodelle für Audio und Video. */
  let abschrift: AbschriftStand | null = $state(null);
  let abschriftOffen = $state(false);
  /** Handbuch oder „Über die App“ geöffnet. */
  let fenster: "hilfe" | "ueber" | null = $state(null);
  /** Aufnahmen, die auf ein Abschriftmodell warten. */
  let wartendeMedien: string[] = $state([]);
  /** Stand des Einlesens (Texterkennung, Abschrift). */
  let einlesen: EinleseFortschritt | null = $state(null);

  const aktuell = $derived(projekt ? analyseAktuell(projekt) : false);
  /** Wartet zur offenen Analyse ein angehaltener Lauf? */
  const fortsetzbar = $derived.by(() => {
    const p: Projekt | null = projekt;
    return !!p && unterbrochen.includes(p.id);
  });

  /** Pfeiltasten, Pos1 und Ende in der Reiterleiste. */
  function reiterTasten(e: KeyboardEvent) {
    const i = ANSICHTEN.findIndex((v) => v.id === ansicht);
    const n = ANSICHTEN.length;
    const ziele: Record<string, number> = { ArrowRight: (i + 1) % n, ArrowLeft: (i + n - 1) % n, Home: 0, End: n - 1 };
    const ziel = ANSICHTEN[ziele[e.key] ?? -1];
    if (!ziel) return;
    e.preventDefault();
    ansicht = ziel.id;
    document.getElementById(`reiter-${ziel.id}`)?.focus();
  }

  // Beim Wechsel der Ansicht nicht mitten in der neuen landen: Sie beginnt unter der Reiterleiste.
  $effect(() => {
    void ansicht;
    const blatt = document.querySelector("main");
    const beginn = document.getElementById("ansicht");
    if (blatt && beginn) blatt.scrollTop = Math.min(blatt.scrollTop, beginn.offsetTop - 60);
  });

  // Eine andere Seite (Analyse, Einstellungen, Training) beginnt oben.
  const seite = $derived.by(() => (einstellungenOffen ? "einstellungen" : checkOffen ? "training" : (projekt?.id ?? "start")));
  $effect(() => {
    void seite;
    const blatt = document.querySelector("main");
    if (blatt) blatt.scrollTop = 0;
  });

  /** Vor der ersten Quelle eines Entwurfs. */
  const OHNE_QUELLEN: Pick<Projekt, "quellen" | "analyse"> = { quellen: [], analyse: null };

  function melden(art: "fehler" | "info", text: string) {
    meldung = { art, text };
    clearTimeout(meldungsuhr);
    // Lang genug, um auch Dateiname und Ordner zu lesen. Fehler bleiben stehen, bis man sie schließt.
    if (art === "info") meldungsuhr = setTimeout(() => (meldung = null), 7000);
  }

  async function ausfuehren<T>(arbeit: () => Promise<T>): Promise<T | undefined> {
    arbeiten += 1;
    try {
      return await arbeit();
    } catch (e) {
      melden("fehler", fehlertext(e));
      return undefined;
    } finally {
      arbeiten -= 1;
    }
  }

  /** Ende der Warteschlange fürs Einlesen. */
  let eingelesen: Promise<unknown> = Promise.resolve();
  /** Liest Quellen ein, immer eine Arbeit nach der anderen (Texterkennung und Abschrift haben nur einen Prozess und einen Fortschritt). */
  function einlesenLassen<T>(arbeit: () => Promise<T>): Promise<T | undefined> {
    return ausfuehren(() => {
      const lauf = eingelesen
        .catch(() => {})
        .then(async () => {
          try {
            return await arbeit();
          } finally {
            einlesen = null;
            einlesenAbbricht = false;
          }
        });
      eingelesen = lauf;
      return lauf;
    });
  }

  /** Lädt die Seitenleiste neu, ohne laufende Arbeit als beendet zu melden. */
  async function listeLaden() {
    try {
      leiste = await api.seitenleiste();
    } catch (e) {
      melden("fehler", fehlertext(e));
    }
    checkLaden();
  }

  /** Stand des Trainings; ohne ihn bleibt die Seitenleiste einfach ohne Zahlen. */
  async function checkLaden() {
    check = await api.checkUebersicht().catch(() => check);
  }

  /** Eine Antwort im Training hat eine Analyse geändert. */
  async function ausCheck(p: Projekt) {
    if (projekt?.id === p.id) projekt = p;
    await listeLaden();
  }

  function checkFortschritt(f: Spielfortschritt) {
    if (check) check = { ...check, ...f };
  }

  function laufBeginnt(id: string, name: string) {
    laufend = { id, name };
    analyse = null;
    gemeldet = null;
    analyseHaeltAn = false;
  }

  /** Räumt nach einem Lauf auf; sagt, ob er angehalten werden sollte. */
  function laufEndet(): boolean {
    const angehalten = analyseHaeltAn;
    laufend = null;
    analyse = null;
    gemeldet = null;
    analyseHaeltAn = false;
    return angehalten;
  }

  /** Rechnet strittige Stellen einer Analyse mit deinen Beispielen nach (im Hintergrund wie eine Analyse). */
  async function nachrechnen(id: string, name: string) {
    if (laufend) return;
    laufBeginnt(id, name);
    meldung = null;
    let fehler: unknown = null;
    try {
      const p = await api.beispieleNachrechnen(id);
      if (projekt?.id === id) projekt = p;
    } catch (e) {
      fehler = e;
    }
    const angehalten = laufEndet();
    if (fehler === null) melden("info", `„${name}“ ist mit deinen Beispielen nachgerechnet.`);
    else melden(angehalten ? "info" : "fehler", `„${name}“: ${fehlertext(fehler)}`);
    await listeLaden();
  }

  /** Schreibt „Worum es geht“ für einen Bericht nach, dem es fehlt (im Hintergrund wie eine Analyse). */
  async function zusammenfassen() {
    if (!projekt || laufend) return;
    const { id, name } = projekt;
    laufBeginnt(id, name);
    meldung = null;
    let fehler: unknown = null;
    try {
      const p = await api.zusammenfassen(id);
      if (projekt?.id === id) projekt = p;
    } catch (e) {
      fehler = e;
    }
    const angehalten = laufEndet();
    if (fehler === null) melden("info", `Die Zusammenfassung zu „${name}“ steht jetzt am Anfang des Berichts.`);
    else melden(angehalten ? "info" : "fehler", `„${name}“: ${fehlertext(fehler)}`);
    await listeLaden();
  }

  /** Die Zusammenfassung ist fertig, die Auswertung läuft noch: Zu lesen gibt es sie schon jetzt. */
  async function zusammenfassungZeigen(id: string) {
    if (projekt?.id !== id) return;
    const p = await api.projektLaden(id).catch(() => null);
    if (p && projekt?.id === id) projekt = p;
  }

  /**
   * Wurde die Oberfläche neu geladen, rechnet der Kern weiter, aber niemand wartet mehr auf das
   * Ergebnis. Dann übernimmt die App den Lauf: Fortschritt und „Anhalten“ gehen wieder, das Ende
   * erkennt sie durch Nachfragen.
   */
  async function laufUebernehmen(id: string) {
    const ergebnis = (p: Projekt | null) => JSON.stringify([p?.analyse?.erstellt, p?.analyse?.beispiele, p?.zusammenfassung?.ueberschrift]);
    const lesen = () => api.projektLaden(id).catch(() => null);
    const name = leiste.analysen.find((a) => a.id === id)?.name ?? "Analyse";
    laufBeginnt(id, name);
    const vorher = ergebnis(await lesen());
    for (;;) {
      await new Promise((f) => setTimeout(f, 2000));
      const lage = await api.analyseLage().catch(() => null);
      if (!lage || lage.laeuft === id) continue;
      unterbrochen = lage.unterbrochen;
      break;
    }
    laufEndet();
    const p = await lesen();
    if (p && projekt?.id === id) projekt = p;
    await listeLaden();
    if (unterbrochen.includes(id)) melden("info", `Die Analyse „${name}“ ist angehalten. Alles bisher Gerechnete ist gesichert.`);
    else if (p && ergebnis(p) !== vorher) melden("info", `Die Analyse „${name}“ ist fertig.`);
    else melden("info", `Die Analyse „${name}“ rechnet nicht mehr; ein neues Ergebnis gibt es nicht.`);
  }

  /** Übernimmt ein geändertes Projekt, aber nur, wenn es noch das offene ist. */
  async function uebernehmen(p: Projekt | undefined) {
    if (!p) return false;
    if (projekt?.id === p.id) {
      // Neue oder entfernte Quellen zeigt der Reiter „Quellen“, sobald es schon ein Ergebnis gibt.
      if (p.analyse && p.quellen.length !== projekt.quellen.length) ansicht = "quellen";
      projekt = p;
    }
    await listeLaden();
    return true;
  }

  onMount(() => {
    let abmelden: (() => void) | undefined;
    let fortschrittAb: (() => void) | undefined;
    let schrittAb: (() => void) | undefined;
    let worumAb: (() => void) | undefined;
    let einlesenAb: (() => void) | undefined;
    let modellAb: (() => void) | undefined;
    (async () => {
      programm = (await ausfuehren(api.programm)) ?? programm;
      await modelleLesen();
      abschrift = (await api.abschriftStand().catch(() => null)) ?? null;
      await listeLaden();
      const laeuft = (await lageLesen())?.laeuft;
      if (laeuft && !laufend) laufUebernehmen(laeuft);
      const zuletzt = localStorage.getItem(ZULETZT);
      const erste = leiste.analysen.find((a) => a.id === zuletzt) ?? leiste.analysen[0];
      if (erste && !projekt && !entwurf) waehlen(erste.id);
    })();
    // Neu laden würde den Zustand der Oberfläche verwerfen, und das Menü der Webansicht gehört
    // nicht zur App. Beim Entwickeln bleibt beides nutzbar.
    if (import.meta.env.PROD) {
      window.addEventListener("keydown", neuladenSperren, true);
      window.addEventListener("contextmenu", kontextmenueSperren);
    }
    const breite = () => {
      schmal = SCHMAL.matches;
      if (!schmal) leisteSchwebt = false;
    };
    SCHMAL.addEventListener("change", breite);
    listen<AnalyseFortschritt>("analyse-fortschritt", (e) => (analyse = e.payload))
      .then((f) => (fortschrittAb = f))
      .catch(() => {});
    listen<AnalyseSchritt>("analyse-schritt", (e) => {
      jetzt = Date.now();
      gemeldet = { schritt: e.payload, um: jetzt };
    })
      .then((f) => (schrittAb = f))
      .catch(() => {});
    listen<string>("analyse-zusammenfassung", (e) => zusammenfassungZeigen(e.payload))
      .then((f) => (worumAb = f))
      .catch(() => {});
    listen<EinleseFortschritt>("einlesen-fortschritt", (e) => (einlesen = e.payload))
      .then((f) => (einlesenAb = f))
      .catch(() => {});
    modellMeldungen((t) => melden("info", t));
    modelleBeobachten()
      .then((f) => (modellAb = f))
      .catch(() => {});
    // Dateien ins Fenster ziehen: Tauri meldet die Pfade (nur in der App, nicht im Browser).
    try {
      getCurrentWebview()
        .onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === "enter" || p.type === "over") ziehen = true;
          else if (p.type === "leave") ziehen = false;
          else if (p.type === "drop") {
            ziehen = false;
            if (!projekt && !entwurf) melden("info", "Lege zuerst eine Analyse an, dann kannst du Dateien hineinziehen.");
            else if (gesperrt) melden("info", hierLaeuft ? "Diese Analyse rechnet gerade. Zieh die Dateien danach hinein oder in eine andere Analyse." : "Gerade läuft noch etwas. Zieh die Dateien danach noch einmal hinein.");
            else if (p.paths.length) dateienHinzufuegen(p.paths);
          }
        })
        .then((f) => (abmelden = f))
        .catch(() => {});
    } catch {
      // Außerhalb der App (etwa in einer Vorschau im Browser) gibt es kein Ziehen von Dateien.
    }
    return () => {
      (abmelden?.(), fortschrittAb?.(), schrittAb?.(), worumAb?.(), einlesenAb?.(), modellAb?.());
      SCHMAL.removeEventListener("change", breite);
      window.removeEventListener("keydown", neuladenSperren, true);
      window.removeEventListener("contextmenu", kontextmenueSperren);
    };
  });

  function neuladenSperren(e: KeyboardEvent) {
    if (e.key === "F5" || (e.key.toLowerCase() === "r" && (e.ctrlKey || e.metaKey) && !e.altKey)) e.preventDefault();
  }

  function kontextmenueSperren(e: MouseEvent) {
    if (!(e.target instanceof Element && e.target.closest("input, textarea"))) e.preventDefault();
  }

  async function lageLesen() {
    const l = await api.analyseLage().catch(() => null);
    if (l) unterbrochen = l.unterbrochen;
    return l;
  }

  /** Die zuletzt geöffnete Analyse merkt sich die App auf diesem Rechner. */
  const ZULETZT = "zuletzt-offen";
  $effect(() => {
    if (projekt) localStorage.setItem(ZULETZT, projekt.id);
  });

  /** Einstellungen und Training schließen: Dahinter steht die offene Analyse unverändert. */
  function zurAnalyse() {
    einstellungenOffen = false;
    checkOffen = false;
    leisteSchwebt = false;
  }

  async function waehlen(id: string) {
    // Die Analyse ist schon offen: zurück zu ihr, ohne sie neu zu laden.
    if (projekt?.id === id) return zurAnalyse();
    // Beim Einlesen bleibt die Analyse offen, zu der die Arbeit gehört. Eine laufende Analyse
    // rechnet im Hintergrund weiter; zu anderen Analysen wechseln geht.
    if (beschaeftigt) {
      melden("info", "Gerade läuft noch etwas in dieser Analyse. Wechsle danach.");
      return;
    }
    const p = await ausfuehren(() => api.projektLaden(id));
    if (p) {
      projekt = p;
      entwurf = null;
      frisch = null;
      offenNr += 1;
      ansicht = "bericht";
      kopfBearbeiten = false;
      meldung = null;
      zurAnalyse();
    }
  }

  /** Öffnet das Formular für eine neue Analyse; gespeichert ist damit noch nichts. */
  function neueAnalyse(ordner: string | null) {
    if (beschaeftigt) {
      melden("info", "Gerade läuft noch etwas in dieser Analyse. Lege die neue danach an.");
      return;
    }
    entwurf = { ordner, zurueck: projekt?.id ?? entwurf?.zurueck ?? null };
    projekt = null;
    frisch = null;
    offenNr += 1;
    neuerName = NAME_NEU;
    neueFrage = "";
    kopfBearbeiten = true;
    meldung = null;
    zurAnalyse();
  }

  /** Speichert den Entwurf als Analyse, mit Name und Frage aus dem Formular; `offenLassen` hält das Formular offen. */
  async function anlegen(offenLassen = false): Promise<Projekt | null> {
    if (!entwurf) return null;
    const { ordner } = entwurf;
    const frage = neueFrage.trim();
    const neu = await ausfuehren(() => api.projektAnlegen(neuerName.trim() || NAME_NEU, ordner));
    // Ohne Frage geht es auch: Scheitert nur sie, steht die Analyse trotzdem.
    const p = neu && frage ? ((await ausfuehren(() => api.projektFrage(neu.id, frage))) ?? neu) : neu;
    if (p) {
      projekt = p;
      entwurf = null;
      ansicht = "bericht";
      kopfBearbeiten = offenLassen;
    }
    await listeLaden();
    return p ?? null;
  }

  /** Die Analyse, zu der eine neue Quelle gehört. Im Entwurf legt die erste Quelle sie an. */
  async function analyseFuerQuelle(): Promise<string | null> {
    // Ein neuer Versuch: Der Fehler des letzten ist erledigt.
    if (meldung?.art === "fehler") meldung = null;
    if (projekt) return projekt.id;
    const vorher = entwurf;
    const p = await anlegen(true);
    if (!p || !vorher) return null;
    frisch = { id: p.id, entwurf: vorher };
    return p.id;
  }

  /**
   * Nach der ersten Quelle: Ist sie da und hat die Analyse einen Namen, schließt das Formular.
   * Kam sie nicht zustande (Fehler, abgebrochen), ist die Analyse wieder ein Entwurf.
   */
  async function ersteQuelleFertig() {
    if (!frisch || beschaeftigt || offeneTabellen.length || offeneSeite || abschriftOffen) return;
    const f = frisch;
    frisch = null;
    if (projekt?.id !== f.id) return;
    if (projekt.quellen.length) {
      // Ohne eigenen Namen oder mit ungespeicherten Änderungen bleibt es offen.
      if (projekt.name !== NAME_NEU && neuerName.trim() === projekt.name && neueFrage.trim() === (projekt.frage ?? "")) kopfBearbeiten = false;
      return;
    }
    if (!(await ausfuehren(async () => (await api.projektLoeschen(f.id), true)))) return;
    projekt = null;
    entwurf = f.entwurf;
    kopfBearbeiten = true;
    await listeLaden();
  }

  /** „Abbrechen“ im Formular: Ein Entwurf wird verworfen, davor offene Analyse kommt zurück. */
  async function kopfAbbrechen() {
    if (!entwurf) {
      kopfBearbeiten = false;
      return;
    }
    if (beschaeftigt) return;
    const { zurueck } = entwurf;
    if (zurueck && leiste.analysen.some((a) => a.id === zurueck)) await waehlen(zurueck);
    entwurf = null;
    kopfBearbeiten = false;
  }

  /** Fokus und ganzer Text markiert, damit Tippen den Vorschlag ersetzt. */
  function auswaehlen(el: HTMLInputElement) {
    requestAnimationFrame(() => {
      el.focus();
      el.select();
    });
  }

  function kopfOeffnen() {
    if (!projekt) return;
    neuerName = projekt.name;
    neueFrage = projekt.frage ?? "";
    kopfBearbeiten = true;
  }

  async function kopfSpeichern(e: SubmitEvent) {
    e.preventDefault();
    if (entwurf) {
      await anlegen();
      return;
    }
    if (!projekt) return;
    frisch = null;
    const { id, name, frage } = projekt;
    let p: Projekt | undefined = projekt;
    if (neuerName.trim() !== name) p = await ausfuehren(() => api.projektUmbenennen(id, neuerName));
    if (p && neueFrage.trim() !== (frage ?? "")) p = await ausfuehren(() => api.projektFrage(id, neueFrage));
    if (await uebernehmen(p)) kopfBearbeiten = false;
  }

  /** Erst die Aktion merken, dann den Dialog schließen (danach ist `rueckfrage` leer). */
  function rueckfrageFertig(ja: boolean) {
    const weiter = rueckfrage?.weiter;
    rueckfrage = null;
    if (ja) weiter?.();
  }

  async function analyseUmbenennen(id: string, name: string) {
    return uebernehmen(await ausfuehren(() => api.projektUmbenennen(id, name)));
  }

  function analyseLoeschen(p: { id: string; name: string }) {
    rueckfrage = {
      titel: `Analyse „${p.name}“ löschen?`,
      text: "Sie wird mit allen Quellen und Ergebnissen von diesem Rechner gelöscht. Das lässt sich nicht rückgängig machen.",
      ja: "Löschen",
      weiter: async () => {
        const ok = await ausfuehren(async () => (await api.projektLoeschen(p.id), true));
        if (!ok) return;
        const offen = projekt?.id === p.id;
        if (offen) projekt = null;
        await listeLaden();
        if (offen && leiste.analysen[0]) waehlen(leiste.analysen[0].id);
      },
    };
  }

  async function ordnerAnlegen(name: string) {
    const o = await ausfuehren(() => api.ordnerAnlegen(name));
    await listeLaden();
    return !!o;
  }

  async function ordnerUmbenennen(id: string, name: string) {
    const ok = await ausfuehren(async () => (await api.ordnerUmbenennen(id, name), true));
    await listeLaden();
    return !!ok;
  }

  function ordnerLoeschen(o: Ordner) {
    const n = o.analysen.length;
    rueckfrage = {
      titel: `Projekt „${o.name}“ löschen?`,
      text: n
        ? `Nur das Projekt wird gelöscht. ${n === 1 ? "Die Analyse darin bleibt" : `Die ${n} Analysen darin bleiben`} erhalten und ${n === 1 ? "steht" : "stehen"} danach unter „Analysen“.`
        : "Das Projekt ist leer.",
      ja: "Projekt löschen",
      weiter: async () => {
        await ausfuehren(async () => (await api.ordnerLoeschen(o.id), true));
        await listeLaden();
      },
    };
  }

  async function verschieben(id: string, ordner: string | null) {
    // Die Seitenleiste zeigt das Ergebnis sofort; eine eigene Meldung wäre doppelt.
    await ausfuehren(async () => (await api.verschieben(id, ordner), true));
    await listeLaden();
  }

  /** Menü der offenen Analyse (dieselben Einträge wie in der Seitenleiste). */
  const kopfMenue: Eintrag[] = $derived.by(() => {
    const p: Projekt | null = projekt;
    if (!p) return [];
    const hier = ordnerDerAnalyse?.id ?? null;
    return [
      // Passt das Ergebnis zu den Quellen, ist „Bericht speichern“ der Hauptknopf und das hier die Ausnahme.
      ...(aktuell && !modellFehlt && !fortsetzbar ? [{ text: "Neu analysieren", symbol: "aktualisieren", aus: gesperrt || !!laufend, aktion: analysieren } as Eintrag] : []),
      { text: "Name und Frage ändern", symbol: "stift", aktion: kopfOeffnen },
      ...(p.analyse && aktuell ? [{ text: "Selbst einschätzen", symbol: "haken", aktion: () => (ansicht = "training") } as Eintrag] : []),
      ...(leiste.ordner.length
        ? [{ art: "titel", text: "Verschieben nach" } as Eintrag, ...leiste.ordner.map((o): Eintrag => ({ text: o.name, symbol: "ordner", gewaehlt: o.id === hier, aktion: () => o.id !== hier && verschieben(p.id, o.id) }))]
        : []),
      ...(hier ? [{ text: "Aus dem Projekt nehmen", symbol: "hinaus", aktion: () => verschieben(p.id, null) } as Eintrag] : []),
      { art: "trenner" },
      { text: "Löschen …", symbol: "papierkorb", gefahr: true, aktion: () => analyseLoeschen(p) },
    ];
  });

  async function textHinzufuegen(titel: string, text: string, vom: string) {
    const id = await analyseFuerQuelle();
    if (!id) return false;
    const ok = await uebernehmen(await ausfuehren(() => api.quelleText(id, titel, text, vom || null)));
    await ersteQuelleFertig();
    return ok;
  }

  async function dateienHinzufuegen(pfade: string[]) {
    await dateienEinlesen(pfade);
    await ersteQuelleFertig();
  }

  async function dateienEinlesen(pfade: string[]) {
    const id = await analyseFuerQuelle();
    if (!id) return;
    // Tabellen gehen zuerst in die Spaltenwahl, alles andere wird gleich eingelesen.
    offeneTabellen = [...offeneTabellen, ...pfade.filter(istTabelle).map((pfad) => ({ nr: ++tabellenNr, projektId: id, pfad, name: nameAusPfad(pfad) }))];
    let andere = pfade.filter((p) => !istTabelle(p));
    // Aufnahmen brauchen ein Abschriftmodell: erst laden lassen, dann weiter.
    if (abschrift && !abschrift.gewaehlt && andere.some(istMedien)) {
      wartendeMedien = [...wartendeMedien, ...andere.filter(istMedien)];
      andere = andere.filter((p) => !istMedien(p));
      abschriftOffen = true;
    }
    if (!andere.length) return;
    const antwort = await einlesenLassen(() => api.quellenDateien(id, andere));
    if (!antwort) return;
    await uebernehmen(antwort[0]);
    if (antwort[1].length) melden("fehler", antwort[1].join("\n"));
  }

  async function abschriftFertig(s: AbschriftStand) {
    abschrift = s;
    abschriftOffen = false;
    const wartend = wartendeMedien;
    wartendeMedien = [];
    if (!wartend.length) return;
    if (s.gewaehlt) return dateienHinzufuegen(wartend);
    melden("info", `Nicht hinzugefügt (kein Abschriftmodell): ${wartend.map(nameAusPfad).join(", ")}.`);
    await ersteQuelleFertig();
  }

  async function einlesenAbbrechen() {
    einlesenAbbricht = true;
    await api.einlesenAbbrechen().catch(() => {});
  }

  async function adresseHinzufuegen(adresse: string) {
    const ok = await adresseHolen(adresse);
    await ersteQuelleFertig();
    return ok;
  }

  async function adresseHolen(adresse: string) {
    const id = await analyseFuerQuelle();
    if (!id) return false;
    const antwort = await einlesenLassen(() => api.quelleAdresse(id, adresse));
    if (!antwort) return false;
    if ("tabelle" in antwort) {
      offeneTabellen = [...offeneTabellen, { ...antwort.tabelle, nr: ++tabellenNr, projektId: id }];
      return true;
    }
    if ("lesemodus" in antwort) {
      offeneSeite = { projektId: id, seite: antwort.lesemodus };
      return true;
    }
    return uebernehmen(antwort.projekt);
  }

  async function seiteFertig(p?: Projekt) {
    offeneSeite = null;
    if (p) await uebernehmen(p);
    await ersteQuelleFertig();
  }

  async function tabelleFertig(p?: Projekt) {
    offeneTabellen = offeneTabellen.slice(1);
    if (p) await uebernehmen(p);
    await ersteQuelleFertig();
  }

  async function quelleEntfernen(quelleId: string) {
    if (!projekt) return;
    const id = projekt.id;
    await uebernehmen(await ausfuehren(() => api.quelleEntfernen(id, quelleId)));
  }

  async function datumSetzen(quelleId: string, eingabe: string) {
    if (!projekt) return false;
    const id = projekt.id;
    return uebernehmen(await ausfuehren(() => api.quelleDatum(id, quelleId, eingabe)));
  }

  async function stichtagSetzen(name: string, vom: string) {
    if (!projekt) return false;
    const id = projekt.id;
    return uebernehmen(await ausfuehren(() => api.stichtag(id, name, vom)));
  }

  /** Startet die Analyse der offenen Analyse im Hintergrund (oder setzt eine unterbrochene fort). */
  async function analysieren() {
    if (!projekt || laufend) return;
    const { id, name } = projekt;
    laufBeginnt(id, name);
    meldung = null;
    let p: Projekt | null = null;
    let fehler: unknown = null;
    try {
      p = await api.analysieren(id);
    } catch (e) {
      fehler = e;
    }
    const abgebrochen = laufEndet();
    await lageLesen();
    /** Steht die Analyse gerade im Hauptbereich? Sonst braucht es eine Meldung mit ihrem Namen. */
    const hier = projekt?.id === id && !einstellungenOffen && !checkOffen;
    if (p) {
      if (projekt?.id === id) {
        await uebernehmen(p);
        ansicht = "bericht";
      } else await listeLaden();
      // Angehalten während der Stufe mit deinen Beispielen: Die Analyse ist trotzdem fertig.
      if (abgebrochen && p.analyse && !p.analyse.beispiele && istSorgfalt(p.analyse.verfahren))
        melden("info", `${hier ? "Die Analyse" : `Die Analyse „${name}“`} ist fertig und gespeichert. Das Nachrechnen mit deinen Beispielen ist angehalten; im Training in der Seitenleiste kannst du es nachholen.`);
      else if (!hier) melden("info", `Die Analyse „${name}“ ist fertig.`);
    } else {
      // Bewusst angehalten ist kein Fehler: Neben „Fortsetzen“ steht dann schon, dass alles
      // bisher Gerechnete gesichert ist.
      const angehalten = abgebrochen && unterbrochen.includes(id);
      if (!(angehalten && hier)) melden(angehalten ? "info" : "fehler", hier ? fehlertext(fehler) : `„${name}“: ${fehlertext(fehler)}`);
    }
  }

  async function analyseAbbrechen() {
    analyseHaeltAn = true;
    await api.analyseAbbrechen().catch(() => {});
  }

  function dateiname(name: string) {
    return name.replace(/[\\/:*?"<>|]+/g, " ").replace(/\s+/g, " ").trim() || "Bericht";
  }

  const EXPORT: Record<Exportformat, { endung: string; filter: string; titel: string; zusatz: string; fertig: string }> = {
    pdf: { endung: "pdf", filter: "PDF", titel: "Bericht speichern", zusatz: "", fertig: "Bericht als PDF" },
    html: { endung: "html", filter: "Webseite", titel: "Bericht speichern", zusatz: "", fertig: "Bericht als HTML" },
    jpeg: { endung: "jpg", filter: "JPEG-Bild", titel: "Kurzfassung als Bild speichern", zusatz: " – Kurzfassung", fertig: "Kurzfassung als JPEG" },
    markdown: { endung: "md", filter: "Text (Markdown)", titel: "Bericht als Text speichern", zusatz: "", fertig: "Bericht als Text" },
    csv: { endung: "csv", filter: "Tabelle (CSV)", titel: "Ergebnis als Tabelle speichern", zusatz: " – Ergebnis", fertig: "Ergebnis als Tabelle" },
  };

  /** „Bericht speichern“: oben, was die meisten brauchen. */
  const berichtMenue: Eintrag[] = [
    { text: "PDF", erklaerung: "Zum Drucken und Weitergeben", symbol: "herunter", aktion: () => exportieren("pdf") },
    { text: "HTML", erklaerung: "Für Blog und Website", symbol: "herunter", aktion: () => exportieren("html") },
    { text: "Bild (JPEG)", erklaerung: "Kurzfassung für soziale Netze", symbol: "herunter", aktion: () => exportieren("jpeg") },
    { art: "trenner" },
    { text: "Text (Markdown)", erklaerung: "Für eigene Texte und Websites", symbol: "herunter", aktion: () => exportieren("markdown") },
    // Eine Zeile je Quelle, bei Tabellen je Tabellenzeile (`ergebnis_csv` im Kern), nicht je Textstelle.
    { text: "Tabelle (CSV)", erklaerung: "Ergebnis je Quelle oder Tabellenzeile", symbol: "herunter", aktion: () => exportieren("csv") },
    { text: "Einzelbilder (PNG)", erklaerung: "Teaserbild und jede Grafik einzeln", symbol: "herunter", aktion: () => bilderSpeichern() },
  ];

  async function exportieren(format: Exportformat) {
    if (!projekt) return;
    const id = projekt.id;
    const e = EXPORT[format];
    let pfad: string | null;
    try {
      pfad = await save({
        title: e.titel,
        defaultPath: `${dateiname(projekt.name)}${e.zusatz}.${e.endung}`,
        filters: [{ name: e.filter, extensions: [e.endung] }],
      });
    } catch (f) {
      melden("fehler", `Der Speichern-Dialog lässt sich nicht öffnen (${f}).`);
      return;
    }
    if (!pfad) return;
    const ok = await ausfuehren(async () => (await api.berichtSpeichern(id, format, pfad), true));
    if (!ok) return;
    // Wohin gespeichert wurde, gehört dazu: Der Dialog ist zu, und der Ordner ist schnell vergessen.
    const im = pfad.split(/[\\/]/).at(-2);
    melden("info", `${e.fertig} gespeichert: „${nameAusPfad(pfad)}“${im ? ` im Ordner „${im}“` : ""}.`);
  }

  /** Teaserbild und alle Diagramme als PNG in einen neuen Ordner. */
  async function bilderSpeichern() {
    if (!projekt) return;
    const { id, name } = projekt;
    let ordner: string | null;
    try {
      ordner = await open({ directory: true, title: "Ordner für die Bilder wählen" });
    } catch (f) {
      melden("fehler", `Der Ordner-Dialog lässt sich nicht öffnen (${f}).`);
      return;
    }
    if (!ordner) return;
    const ziel = ordner;
    const fertig = await ausfuehren(async () => await api.bilderSpeichern(id, ziel, `${dateiname(name)} – Bilder`));
    if (fertig) melden("info", `${mehrzahl(fertig[1], "Bild", "Bilder")} gespeichert in „${fertig[0]}“.`);
  }
</script>

{#snippet quellenOben()}
  {#key offenNr}
    <Quellen projekt={projekt ?? OHNE_QUELLEN} beschaeftigt={gesperrt} {textHinzufuegen} {dateienHinzufuegen} {adresseHinzufuegen} entfernen={quelleEntfernen} {datumSetzen} {stichtagSetzen} />
  {/key}
{/snippet}

{#snippet berichtSpeichern(klasse: string)}
  <Menue beschriftung="Bericht speichern" titel="" {klasse} buendig="links" eintraege={berichtMenue} aus={beschaeftigt}>
    {#snippet knopf()}<span class="menueknopf">Bericht speichern <Symbol name="pfeil" groesse={14} /></span>{/snippet}
  </Menue>
{/snippet}

<div class="rahmen" class:schmal>
  <Seitenleiste
    daten={leiste}
    aktiv={projekt?.id ?? null}
    laeuft={laufend?.id ?? null}
    offen={leisteAuf}
    schwebend={schmal}
    umschalten={leisteUmschalten}
    {waehlen}
    {neueAnalyse}
    {ordnerAnlegen}
    {ordnerUmbenennen}
    {ordnerLoeschen}
    {analyseUmbenennen}
    {analyseLoeschen}
    {verschieben}
    einstellungen={() => ((einstellungenOffen = !einstellungenOffen), (checkOffen = false), (leisteSchwebt = false))}
    {einstellungenOffen}
    stimmungscheck={() => ((checkOffen = !checkOffen), (einstellungenOffen = false), (leisteSchwebt = false))}
    {checkOffen}
    {check}
  />
  {#if schmal && leisteSchwebt}
    <button class="abdecken abdunklung" aria-label="Seitenleiste schließen" onclick={() => (leisteSchwebt = false)}></button>
  {/if}

  <!-- Schwebt unten über dem Inhalt: Käme und ginge die Meldung im Textfluss, verschöbe sie die
       ganze Seite, und der nächste Klick ginge daneben. -->
  {#if meldung}
    <div class="meldung" class:fehler={meldung.art === "fehler"} role={meldung.art === "fehler" ? "alert" : "status"}>
      <span>{meldung.text}</span>
      <button class="symbol" onclick={() => (meldung = null)} aria-label="Meldung schließen"><Symbol name="schliessen" groesse={16} /></button>
    </div>
  {/if}

  <main>
    <div class="inhalt">
      {#if einstellungenOffen}
        <Einstellungen
          {programm}
          {abschrift}
          abschriftOeffnen={() => (abschriftOffen = true)}
          hilfe={() => (fenster = "hilfe")}
          ueber={() => (fenster = "ueber")}
          bestaetigen={(titel, text, ja, weiter) => (rueckfrage = { titel, text, ja, weiter })}
          schliessen={() => (einstellungenOffen = false)}
        />
      {:else if checkOffen}
        <Stimmungscheck geaendert={ausCheck} fortschritt={checkFortschritt} {nachrechnen} {laufend} {schritt} zurueck={zurAnalyse} zurueckZu={projekt?.name ?? (entwurf ? NAME_NEU : null)} />
      {:else if projekt || entwurf}
        <header class="kopf">
          {#if kopfBearbeiten}
            {#key offenNr}
              <form onsubmit={kopfSpeichern} class="kopf-form">
                {#if ordnerDerAnalyse}
                  <p class="pfad ueberzeile"><Symbol name="ordner" groesse={13} /> {ordnerDerAnalyse.name}</p>
                {/if}
                <label>
                  <span class="ueberzeile">Name der Analyse</span>
                  <input class="name-feld" bind:value={neuerName} maxlength="120" use:auswaehlen onkeydown={(e) => e.key === "Escape" && kopfAbbrechen()} />
                </label>
                <label>
                  <span class="ueberzeile">Frage <span class="frei">freiwillig</span></span>
                  <input bind:value={neueFrage} maxlength="200" placeholder="Was willst du wissen? Etwa: Wie kommt die neue Stadtbibliothek an?" onkeydown={(e) => e.key === "Escape" && kopfAbbrechen()} />
                  <span class="mini leise-text">Die Frage steht als Überschrift über dem Bericht.</span>
                </label>
                <div class="zeile">
                  <button type="submit" class="haupt" disabled={!neuerName.trim() || (!!entwurf && beschaeftigt)}>{entwurf ? "Anlegen" : "Speichern"}</button>
                  <button type="button" class="leise" onclick={kopfAbbrechen} disabled={!!entwurf && beschaeftigt}>Abbrechen</button>
                </div>
              </form>
            {/key}
          {:else if projekt}
            <div class="titel">
              {#if ordnerDerAnalyse}
                <p class="pfad ueberzeile"><Symbol name="ordner" groesse={13} /> {ordnerDerAnalyse.name}</p>
              {/if}
              <h1>{projekt.name}</h1>
              <!-- Mit Bericht steht die Frage dort als Überschrift. -->
              {#if projekt.frage}
                {#if !projekt.analyse}<button class="frage" onclick={kopfOeffnen} use:hinweis={"Frage ändern"}>{projekt.frage}</button>{/if}
              {:else}
                <button class="frage leer" onclick={kopfOeffnen}>+ Frage hinzufügen</button>
              {/if}
            </div>
            <Menue beschriftung="Mehr zu dieser Analyse" titel="Mehr" eintraege={kopfMenue} />
          {/if}
        </header>

        <!-- Vor der ersten Analyse stehen die Quellen oben; danach im Reiter „Quellen“, damit das Ergebnis vorne steht. -->
        {#if !projekt?.analyse && !vorab}{@render quellenOben()}{/if}

        {#if modellFehlt && modelle.stand}
          {@const s = modelle.stand.sorgfalt}
          {@const laed = modelle.stand.arbeit?.kennung === s.kennung}
          <!-- Kann der Klick hier gleich laden oder aktivieren, oder braucht es erst einen Blick in die Einstellungen? -->
          {@const direkt = !modelle.stand.arbeit && !modelle.stand.prozessor && modelle.stand.programm}
          <section class="karte modellhinweis" aria-label="Sprachmodell">
            <Symbol name="modell" groesse={22} />
            <div>
              {#if laed}
                <p><strong>Der Sorgfaltsmodus wird geladen</strong>{modelle.fortschritt ? `: ${prozent(modelle.fortschritt.geladen / Math.max(1, s.bytes))} von ${groesse(s.bytes)}` : " …"}</p>
                <p class="klein leise-text">Quellen kannst du währenddessen schon hinzufügen.</p>
              {:else if s.bereit}
                <p><strong>Der Sorgfaltsmodus ist geladen, aber nicht aktiv.</strong></p>
                <p class="klein leise-text">Er bewertet deine Texte nur auf diesem Rechner.</p>
              {:else}
                <p><strong>Der Sorgfaltsmodus ist noch nicht {s.teil > 0 ? "ganz " : ""}geladen.</strong></p>
                <p class="klein leise-text">
                  Er bewertet deine Texte nur auf diesem Rechner. {s.teil > 0 ? `Es fehlen noch ${groesse(s.bytes - s.teil)}.` : `Der Download umfasst ${groesse(s.bytes)}.`} Quellen kannst du währenddessen schon
                  hinzufügen.
                </p>
              {/if}
              {#if modelle.fehler?.kennung === s.kennung}<p class="klein fehler" role="alert">{modelle.fehler.text}</p>{/if}
            </div>
            {#if laed}
              <button onclick={() => (einstellungenOffen = true)}>Zum Download</button>
            {:else}
              {#if !s.bereit || !direkt}<button class="leise" onclick={() => (einstellungenOffen = true)}>Einzelheiten</button>{/if}
              {#if direkt && s.bereit}
                <button class="haupt" onclick={() => modellAktivieren(s.kennung, "Der Sorgfaltsmodus")}>Sorgfaltsmodus aktivieren</button>
              {:else if direkt}
                <button class="haupt" onclick={modellLaden}>{s.teil > 0 ? "Fortsetzen" : "Sorgfaltsmodus laden"}</button>
              {/if}
            {/if}
          </section>
        {/if}

        {#if projekt}
          <div class="analyseleiste">
            {#if projekt.analyse && aktuell && !hierLaeuft}{@render berichtSpeichern("haupt")}{/if}
            {#if !modellFehlt && !hierLaeuft && (!aktuell || fortsetzbar)}
              <button class:haupt={!aktuell} onclick={analysieren} disabled={beschaeftigt || !!laufend || projekt.quellen.length === 0}>
                {fortsetzbar ? "Fortsetzen" : projekt.analyse ? "Neu analysieren" : "Analysieren"}
              </button>
            {/if}
            {#if hierLaeuft}
              <div class="lauf" role="status" aria-live="polite">
                {#if schritt}
                  <div class="lauf-kopf klein">
                    {#if schritt.von > 1}<span class="schritt">Schritt {schritt.nummer} von {schritt.von}</span>{/if}
                    <span class="lauf-text">{schritt.laedt ? `${schritt.text}: Modell wird geladen …` : schritt.gesamt > 1 ? `${schritt.text} · ${zahl(schritt.fertig)} von ${zahl(schritt.gesamt)}` : schritt.text}</span>
                  </div>
                  <progress max="1" value={schritt.anteil} aria-label="Fortschritt der Analyse"></progress>
                  <span class="leise-text mini">
                    {schritt.restSekunden === null ? "Restzeit wird geschätzt …" : schritt.restSekunden > 0 ? `Noch ${dauer(schritt.restSekunden)}.` : "Gleich fertig."}
                    {schritt.denkt && !schritt.laedt && schritt.fertig < schritt.gesamt && schritt.gesamt > 1 ? "Mehrere Stellen werden zugleich durchdacht, die Antworten kommen gesammelt. " : ""}Die Analyse läuft
                    im Hintergrund; du kannst weiterarbeiten. Anhalten sichert alles bisher Gerechnete.
                  </span>
                {:else if analyse && analyse.gesamt > 0}
                  <div class="lauf-kopf klein"><span class="lauf-text">{zahl(analyse.fertig)} von {mehrzahl(analyse.gesamt, "Textstelle", "Textstellen")}</span></div>
                  <progress max={analyse.gesamt} value={analyse.fertig} aria-label="Fortschritt der Analyse"></progress>
                {:else}
                  <div class="lauf-kopf klein"><span class="lauf-text">Die Analyse beginnt …</span></div>
                {/if}
              </div>
              <button class="leise klein" onclick={analyseAbbrechen} disabled={analyseHaeltAn}>{analyseHaeltAn ? "Wird angehalten …" : "Anhalten"}</button>
              {#if projekt.analyse && aktuell}{@render berichtSpeichern("")}{/if}
            {:else if beschaeftigt && einlesen}
              <span class="fortschritt klein" role="status">
                {#if einlesen.anteil !== null}<progress max="1" value={einlesen.anteil}></progress>{/if}
                <span class="einlesen">
                  {einlesen.datei}{einlesen.gesamt > 1 ? ` (${einlesen.nr} von ${einlesen.gesamt})` : ""}{einlesen.text ? ` · ${einlesen.text}` : " wird gelesen …"}
                  {#if einlesen.anteil !== null && !einlesen.text?.includes("%")}<span class="zahl"> {prozent(einlesen.anteil)}</span>{/if}
                </span>
                <button class="leise klein" onclick={einlesenAbbrechen} disabled={einlesenAbbricht}>{einlesenAbbricht ? "Wird abgebrochen …" : "Abbrechen"}</button>
              </span>
            {:else if beschaeftigt}
              <span class="leise-text klein">Einen Moment …</span>
            {:else if laufend}
              <span class="leise-text klein">
                Gerade rechnet die Analyse „{laufend.name}“{schritt ? ` (${prozent(schritt.anteil)})` : ""}. Es läuft immer nur eine.
                <button class="verweis" onclick={() => laufend && waehlen(laufend.id)}>Dorthin wechseln</button>
              </span>
            {:else if projekt.quellen.length === 0}
              <span class="leise-text klein">Füge zuerst eine Quelle hinzu.</span>
            {:else if modellFehlt && !modelle.stand?.prozessor && modelle.stand?.programm}
              <span class="leise-text klein">Analysieren geht, sobald der Sorgfaltsmodus {modelle.stand.sorgfalt.bereit ? "aktiv" : "geladen"} ist.</span>
            {:else if fortsetzbar}
              <span class="leise-text klein">Die letzte Analyse wurde angehalten. Alles bisher Gerechnete ist gesichert; „Fortsetzen“ macht dort weiter.</span>
            {:else if projekt.analyse && !aktuell}
              <span class="veraltet klein">Die Quellen haben sich geändert. Die Ergebnisse unten gehören zum alten Stand; analysiere neu, um einen Bericht zu speichern.</span>
            {:else if projekt.analyse}
              <span class="leise-text klein">Analysiert am {datum(projekt.analyse.erstellt)} mit {imSatz(projekt.analyse.verfahren)}. Das Ergebnis passt zu den Quellen.</span>
            {/if}
          </div>
        {/if}

        <!-- „Worum es geht“ ist lange vor der Auswertung fertig. -->
        {#if vorab}
          <Bericht html={vorab} vorab melden={(t) => melden("info", t)} />
          <p class="leise-text klein">{hierLaeuft ? "Wie darüber geschrieben wird, folgt hier, sobald die Auswertung fertig ist." : "Wie darüber geschrieben wird, zeigt die Analyse."}</p>
          {@render quellenOben()}
        {/if}

        {#if projekt?.analyse}
          {@const a = projekt.analyse}
          <div class="reiter" role="tablist" aria-label="Ansichten">
            {#each ANSICHTEN as v (v.id)}
              <button
                role="tab"
                id="reiter-{v.id}"
                aria-selected={ansicht === v.id}
                aria-controls="ansicht"
                tabindex={ansicht === v.id || (ansicht === "training" && v.id === "bericht") ? 0 : -1}
                class:an={ansicht === v.id}
                onclick={() => (ansicht = v.id)}
                onkeydown={reiterTasten}
              >
                <span class="reiter-name" data-name={v.name}>{v.name}</span>{#if v.id === "quellen"}<span class="reiter-zahl zahl">{projekt.quellen.length}</span>{/if}
              </button>
            {/each}
          </div>

          {#key projekt.analyse.erstellt}
            <div role="tabpanel" id="ansicht" class="ansicht" aria-labelledby={ansicht === "training" ? undefined : `reiter-${ansicht}`} aria-label={ansicht === "training" ? "Training" : undefined}>
              {#if ansicht === "bericht"}
                <Bericht
                  html={grafiken?.bericht ?? null}
                  fehler={grafikFehler}
                  erneut={grafikenErneut}
                  strittig={a.abschnitte.filter(istStrittig).length}
                  entscheiden={aktuell ? () => (ansicht = "training") : undefined}
                  worumFehlt={!!grafiken?.worumFehlt && !modellFehlt && !laufend}
                  {zusammenfassen}
                  melden={(t) => melden("info", t)}
                />
              {:else if ansicht === "themen"}
                <Gegenstaende analyse={a} />
                <Wortwolke {grafiken} fehler={grafikFehler} erneut={grafikenErneut} />
              {:else if ansicht === "textstellen"}
                <Textansicht analyse={a} />
              {:else if ansicht === "training"}
                <div><button class="leise zurueck" onclick={() => (ansicht = "bericht")}><Symbol name="pfeil" groesse={14} /> Zurück zum Bericht</button></div>
                <Pruefen {projekt} stufe={check?.stufe.nr ?? null} geaendert={ausCheck} fortschritt={checkFortschritt} />
              {:else}
                <Quellen
                  {projekt}
                  beschaeftigt={gesperrt}
                  {textHinzufuegen}
                  {dateienHinzufuegen}
                  {adresseHinzufuegen}
                  entfernen={quelleEntfernen}
                  {datumSetzen}
                  {stichtagSetzen}
                  teil={aktuell ? (grafiken?.erzaehlung?.quellen ?? null) : null}
                />
              {/if}
            </div>
          {/key}
        {/if}
      {:else}
        <div class="willkommen" class:breit={modellFehlt}>
          <p class="ueberzeile">Sentimental</p>
          <h1>Stimmungen in Texten sichtbar machen</h1>
          <p class="leise-text einleitung">Wie wird über etwas geschrieben: lobend, kritisch oder neutral? Die App liest deine Texte, ordnet jede Aussage mit wörtlichem Beleg ein und macht daraus einen Bericht, den alle verstehen.</p>
          <ol>
            {#each schritte as [name, dazu], i (name)}
              <li><span class="nr">{i + 1}</span><div><strong>{name}</strong><span class="leise-text">{dazu}</span></div></li>
            {/each}
          </ol>
          <!-- Fehlt das Sprachmodell, ist die Wahl eines Modells der erste Schritt. -->
          {#if modellFehlt && modelle.stand}
            <section class="erstwahl" aria-labelledby="erstwahl-titel">
              <h2 id="erstwahl-titel">{modelle.stand.sorgfalt.bereit ? "Aktiviere den Sorgfaltsmodus" : "Lade zuerst den Sorgfaltsmodus"}</h2>
              <p class="leise-text klein">
                Er läuft nur auf diesem Rechner, deine Texte verlassen ihn nicht. Ein Klick lädt, prüft und aktiviert ihn. Das dauert eine Weile; Analysen anlegen kannst du schon währenddessen.
              </p>
              <Modellwahl stand={modelle.stand} />
            </section>
          {/if}
          <div><button class:haupt={!modellFehlt} onclick={() => neueAnalyse(null)}>Neue Analyse</button></div>
          <p class="leise-text klein">Alles bleibt auf diesem Rechner. Bewertet wird, was in Texten steht, nicht Menschen.</p>
        </div>
      {/if}
    </div>
  </main>
</div>

{#if rueckfrage}
  <Bestaetigen titel={rueckfrage.titel} text={rueckfrage.text} ja={rueckfrage.ja} fertig={rueckfrageFertig} />
{/if}

{#if ziehen}
  <div class="ablegen" aria-hidden="true">
    <div class="ablegen-karte">
      <p>{projekt ? `In „${projekt.name}“ ablegen` : entwurf ? "In die neue Analyse ablegen" : "Zuerst eine Analyse anlegen"}</p>
      <p class="klein">Dokumente, Tabellen, Bilder, Audio und Video</p>
    </div>
  </div>
{/if}

{#if offeneSeite}
  {#key offeneSeite.seite.pfad}
    <Lesemodus projektId={offeneSeite.projektId} seite={offeneSeite.seite} fertig={seiteFertig} />
  {/key}
{/if}

{#if offeneTabellen[0]}
  {#key offeneTabellen[0].nr}
    <Tabellendialog projektId={offeneTabellen[0].projektId} tabelle={offeneTabellen[0]} fertig={tabelleFertig} />
  {/key}
{/if}

{#if abschriftOffen && abschrift}
  <Abschriftdialog stand={abschrift} wartend={wartendeMedien.length} fertig={abschriftFertig} />
{/if}

{#if fenster === "hilfe"}
  <Hilfe fertig={() => (fenster = null)} />
{:else if fenster === "ueber"}
  <Ueber {programm} modell={modelle.stand} {abschrift} fertig={() => (fenster = null)} />
{/if}

<svelte:window
  onkeydown={(e) => {
    if (e.key === "F1") {
      e.preventDefault();
      fenster = "hilfe";
    } else if (e.key === "Escape" && schmal) {
      leisteSchwebt = false;
    }
  }} />

<Tipp />

<style>
  .rahmen { display: grid; grid-template-columns: auto 1fr; height: 100vh; }
  .rahmen.schmal { grid-template-columns: 60px 1fr; }
  .abdecken { position: fixed; inset: 0; z-index: 25; border: none; border-radius: 0; padding: 0; cursor: default; }
  /* Bezugsrahmen für alles absolut Gesetzte darin (etwa versteckte Vorlesetexte): Es bleibt im
     Bereich, der scrollt, statt das Fenster selbst zu verlängern. */
  main { grid-column: 2; grid-row: 1; position: relative; overflow-y: auto; min-width: 0; }
  .inhalt { max-width: 1120px; margin: 0 auto; padding: var(--a6) var(--a6) var(--a7); display: flex; flex-direction: column; gap: var(--a4); }
  .kopf { display: flex; justify-content: space-between; align-items: flex-start; gap: var(--a4); }
  .titel { min-width: 0; flex: 1; display: flex; flex-direction: column; align-items: flex-start; gap: 2px; }
  .titel h1 { overflow-wrap: anywhere; }
  .pfad { display: inline-flex; align-items: center; gap: 5px; margin-bottom: 2px; }
  .frage { border: none; background: none; padding: 0; min-height: 0; text-align: left; color: var(--text-2); font-size: var(--gr-h3); }
  .frage:hover:not(:disabled) { color: var(--text); }
  .frage.leer { font-size: var(--gr-klein); color: var(--text-3); }
  .kopf-form { display: flex; flex-direction: column; gap: var(--a3); width: min(640px, 100%); }
  .kopf-form label { display: flex; flex-direction: column; gap: var(--a1); }
  .kopf-form .name-feld { font-size: var(--gr-h2); font-weight: var(--dick); }
  .frei { text-transform: none; letter-spacing: 0; font-weight: 400; }
  .zeile { display: flex; gap: var(--a2); }
  .analyseleiste { display: flex; align-items: center; gap: var(--a3) var(--a4); flex-wrap: wrap; }
  .veraltet { color: var(--warn-text); background: var(--warn-grund); padding: 4px 10px; border-radius: 6px; }
  .menueknopf { display: inline-flex; align-items: center; gap: 6px; }
  .menueknopf :global(svg) { transform: rotate(90deg); }
  .fortschritt { display: inline-flex; align-items: center; gap: 10px; color: var(--text-2); }
  /* Laufende Analyse: Schritt, Balken und Restzeit untereinander, „Anhalten“ daneben. */
  .lauf { flex: 1 1 320px; display: flex; flex-direction: column; gap: 6px; min-width: 0; max-width: 640px; }
  .lauf-kopf { display: flex; align-items: baseline; gap: var(--a2); flex-wrap: wrap; }
  .schritt { font-weight: var(--halb); color: var(--text); white-space: nowrap; }
  .lauf-text { color: var(--text-2); }
  .lauf progress { width: 100%; }
  .lauf .mini { text-wrap: pretty; }
  .fortschritt progress { width: 160px; }
  .einlesen { max-width: 56ch; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ansicht { display: flex; flex-direction: column; gap: var(--a4); }
  .zurueck { display: inline-flex; align-items: center; gap: 6px; margin-left: calc(-1 * var(--a3)); }
  .zurueck :global(svg) { transform: rotate(180deg); }
  /* Bleibt oben stehen: Vom Ende eines langen Berichts ist jeder Reiter einen Klick entfernt. */
  .reiter { position: sticky; top: 0; z-index: 10; background: var(--flaeche); display: flex; gap: 2px; border-bottom: 1px solid var(--linie); overflow-x: auto; scrollbar-width: none; }
  .reiter button { border: none; background: none; border-radius: 0; padding: 10px 14px; color: var(--text-2); box-shadow: inset 0 -2px 0 transparent; white-space: nowrap; }
  .reiter button:hover:not(:disabled) { color: var(--text); }
  .reiter button.an { color: var(--text); font-weight: var(--halb); box-shadow: inset 0 -2px 0 var(--text); }
  /* Jeder Reiter hält die Breite seiner fetten Fassung frei: Beim Umschalten springt nichts. */
  .reiter-name { display: inline-flex; flex-direction: column; align-items: center; }
  .reiter-name::after { content: attr(data-name); font-weight: var(--halb); height: 0; overflow: hidden; visibility: hidden; user-select: none; pointer-events: none; }
  .reiter-zahl { margin-left: 6px; font-size: var(--gr-zeile); font-weight: var(--halb); color: var(--text-3); background: var(--markiert); border-radius: 999px; padding: 1px 7px; }
  /* Bleibt beim Scrollen oben sichtbar, auch wenn der auslösende Knopf weit unten steht. */
  .meldung { grid-column: 2; grid-row: 1; align-self: end; justify-self: center; max-width: min(720px, calc(100% - 2 * var(--a4))); margin-bottom: var(--a5); z-index: 15; max-height: 40vh; overflow-y: auto; display: flex; flex-shrink: 0; justify-content: space-between; align-items: center; gap: var(--a3); padding: 6px 6px 6px 14px; border-radius: var(--rund-k); background: var(--karte); border: 1px solid var(--linie); box-shadow: var(--schatten-hoch); }
  .meldung.fehler { border-color: var(--fehler); }
  .meldung span { white-space: pre-line; }
  .ablegen { position: fixed; inset: 12px; border: 2px dashed var(--text-2); border-radius: var(--rund-g); background: color-mix(in srgb, var(--flaeche) 80%, transparent); display: flex; align-items: center; justify-content: center; pointer-events: none; z-index: 20; }
  .ablegen-karte { background: var(--karte); border: 1px solid var(--linie); border-radius: var(--rund); padding: 22px 32px; text-align: center; box-shadow: var(--schatten-hoch); }
  .ablegen p { margin: 0; font-size: var(--gr-h2); font-weight: var(--dick); }
  .ablegen p.klein { margin-top: 4px; font-size: var(--gr-klein); font-weight: 400; color: var(--text-2); }
  .willkommen { margin: 10vh auto 0; max-width: 560px; display: flex; flex-direction: column; gap: var(--a5); }
  /* Mit der Wahl des Sprachmodells darunter: Die Schritte stehen nebeneinander, damit der Knopf ohne Scrollen zu sehen ist. */
  .willkommen.breit { max-width: 720px; margin-top: 2vh; }
  .willkommen.breit > :is(p, h1) { max-width: 600px; }
  .erstwahl { display: flex; flex-direction: column; gap: var(--a3); }
  .erstwahl h2 { margin: 0; font-size: var(--gr-h2); }
  .erstwahl > p { margin: 0; max-width: 72ch; text-wrap: pretty; }
  .modellhinweis { display: flex; align-items: center; gap: var(--a4); padding: var(--a4); flex-wrap: wrap; }
  .modellhinweis > :global(svg) { color: var(--text-2); flex: none; }
  .modellhinweis div { flex: 1; min-width: 240px; }
  .modellhinweis p { margin: 0; text-wrap: pretty; }
  .modellhinweis .fehler { color: var(--fehler); white-space: pre-line; }
  .willkommen h1 { font-size: var(--gr-gross); font-weight: 800; letter-spacing: -0.02em; margin-top: calc(-1 * var(--a3)); text-wrap: balance; }
  .einleitung { font-size: var(--gr-h3); text-wrap: pretty; }
  .willkommen ol { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: var(--a3); }
  .willkommen.breit ol { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: var(--a4); }
  .willkommen.breit li { flex-direction: column; gap: var(--a2); }
  .willkommen.breit li .leise-text { font-size: var(--gr-klein); }
  .willkommen li { display: flex; gap: var(--a3); align-items: flex-start; }
  .willkommen li div { display: flex; flex-direction: column; }
  .nr { flex: none; width: 26px; height: 26px; border-radius: 50%; background: var(--markiert); display: inline-flex; align-items: center; justify-content: center; font-weight: var(--dick); font-size: var(--gr-klein); }
  @media (max-width: 899px) {
    .inhalt { padding: var(--a5) var(--a4) var(--a6); }
  }
</style>

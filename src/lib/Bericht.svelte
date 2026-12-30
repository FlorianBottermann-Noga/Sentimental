<script lang="ts">
  // Der Bericht, Wort für Wort und Bild für Bild wie im Export: Der Kern liefert dasselbe HTML
  // (`kern::bericht::html_fuer_app`). Es steht in einem Shadow-Baum, damit sich sein Stil und der
  // der App nicht in die Quere kommen. Daneben ein Inhaltsverzeichnis, das beim Lesen mitläuft.
  import { onDestroy } from "svelte";
  import { mehrzahl } from "./format";
  import { zeigen, verbergen } from "./tippzustand.svelte";
  import Ladefehler from "./Ladefehler.svelte";

  let {
    html,
    fehler = "",
    erneut,
    strittig = 0,
    entscheiden,
    worumFehlt = false,
    zusammenfassen,
    vorab = false,
    melden,
  }: {
    /** Fehlt, solange der Bericht geladen wird oder wenn das misslang (`fehler`). */
    html: string | null;
    fehler?: string;
    erneut?: () => void;
    /** So viele Textstellen sind noch strittig. */
    strittig?: number;
    /** Öffnet das Training dieser Analyse. */
    entscheiden?: () => void;
    /** Dem Bericht fehlt noch die Zusammenfassung der Quellen; `zusammenfassen` schreibt sie. */
    worumFehlt?: boolean;
    zusammenfassen?: () => void;
    /** Nur „Worum es geht“, während die Auswertung noch läuft: ohne Inhaltsverzeichnis. */
    vorab?: boolean;
    melden: (text: string) => void;
  } = $props();

  let kapitel: { titel: string; ziel: HTMLElement }[] = $state.raw([]);
  let hier = $state(0);
  let rollt: HTMLElement | null = null;
  let rahmen = 0;
  /** Eben angeklicktes Kapitel: Es bleibt markiert, bis wieder von Hand gerollt wird. */
  let gewaehlt = -1;

  /** Eingebaute Hinweise (`<title>`) werden zu denen der App; sonst erschienen sie verspätet und in Systemoptik. */
  function hinweiseUmziehen(baum: ShadowRoot) {
    for (const t of baum.querySelectorAll("svg title")) {
      const el = t.parentElement!;
      const text = t.textContent ?? "";
      // Der Titel eines ganzen Bildes beschreibt es fürs Vorlesen und ist kein Hinweis.
      if (el.tagName.toLowerCase() === "svg") {
        if (!el.hasAttribute("aria-label")) el.setAttribute("aria-label", text);
      } else {
        el.setAttribute("data-tipp", text);
      }
      t.remove();
    }
    for (const el of baum.querySelectorAll<HTMLElement>("[title]")) {
      el.setAttribute("data-tipp", el.title);
      el.removeAttribute("title");
    }
    // Verweise innerhalb des Berichts (`#quelle-2`) behalten ihren eigenen Hinweis.
    for (const a of baum.querySelectorAll('a[href]:not([href^="#"])')) a.setAttribute("data-tipp", "Klicken kopiert die Adresse");
  }

  function bewegt(e: Event) {
    const el = e.target instanceof Element ? e.target.closest("[data-tipp]") : null;
    const text = el?.getAttribute("data-tipp");
    if (text) zeigen(e as MouseEvent, text.split("\n"));
    else verbergen();
  }

  /**
   * Verweise würden die App selbst wegnavigieren; stattdessen landet die Adresse in der
   * Zwischenablage. Verweise auf eine Quelle des Berichts rollen dorthin.
   */
  function geklickt(e: Event) {
    const a = e.target instanceof Element ? e.target.closest("a[href]") : null;
    if (!a) return;
    e.preventDefault();
    const adresse = a.getAttribute("href") ?? "";
    if (adresse.startsWith("#")) {
      const ziel = (a.getRootNode() as ShadowRoot).getElementById(adresse.slice(1));
      if (!ziel) return;
      verbergen();
      gewaehlt = -1;
      rollen(ziel, "center");
      // Wie `:target` im Export: Die gemeinte Karte bekommt einen Rahmen, bis eine andere gemeint ist.
      for (const x of ziel.parentElement?.querySelectorAll(".gemeint") ?? []) x.classList.remove("gemeint");
      ziel.classList.add("gemeint");
      return;
    }
    navigator.clipboard.writeText(adresse).then(
      () => melden("Adresse kopiert. Du kannst sie im Browser einfügen."),
      () => melden(adresse),
    );
  }

  const vonHand = () => void (gewaehlt = -1);

  function mitlesen() {
    cancelAnimationFrame(rahmen);
    rahmen = requestAnimationFrame(() => {
      if (gewaehlt >= 0) return void (hier = gewaehlt);
      const grenze = 160;
      let i = 0;
      kapitel.forEach((k, n) => {
        if (k.ziel.getBoundingClientRect().top <= grenze) i = n;
      });
      // Ganz unten gehört die Marke dem letzten Kapitel, auch wenn es kurz ist.
      if (rollt && rollt.scrollTop + rollt.clientHeight >= rollt.scrollHeight - 4 && rollt.scrollTop > 0) i = kapitel.length - 1;
      hier = Math.max(0, i);
    });
  }

  function einbetten(el: HTMLElement, inhalt: string) {
    const baum = el.attachShadow({ mode: "open" });
    baum.addEventListener("mousemove", bewegt);
    baum.addEventListener("click", geklickt);
    el.addEventListener("mouseleave", verbergen);
    rollt = el.closest("main");
    rollt?.addEventListener("scroll", mitlesen, { passive: true });
    for (const art of ["wheel", "touchmove", "keydown", "pointerdown"]) rollt?.addEventListener(art, vonHand, { passive: true });
    const fuellen = (neu: string) => {
      // Nur HTML aus dem Kern: Alle Texte darin sind maskiert, Skripte gibt es nicht.
      baum.innerHTML = neu;
      hinweiseUmziehen(baum);
      const ziele = [...baum.querySelectorAll<HTMLElement>("h2")];
      for (const z of ziele) z.style.scrollMarginTop = "72px";
      // Die Schlagzeile der Zusammenfassung ist lang; im Verzeichnis steht, was der Teil ist.
      kapitel = ziele.map((z) => ({ titel: z.dataset.inhalt ?? z.textContent ?? "", ziel: z }));
      mitlesen();
    };
    fuellen(inhalt);
    return {
      update: fuellen,
      destroy() {
        rollt?.removeEventListener("scroll", mitlesen);
        for (const art of ["wheel", "touchmove", "keydown", "pointerdown"]) rollt?.removeEventListener(art, vonHand);
        verbergen();
      },
    };
  }
  onDestroy(() => cancelAnimationFrame(rahmen));

  function rollen(ziel: HTMLElement, block: ScrollLogicalPosition) {
    const ruhig = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    ziel.scrollIntoView({ behavior: ruhig ? "auto" : "smooth", block });
  }

  function springen(ziel: HTMLElement, i: number) {
    gewaehlt = hier = i;
    rollen(ziel, "start");
  }
</script>

{#if html}
  {#if worumFehlt && zusammenfassen}
    <p class="strittig klein">
      Diesem Bericht fehlt noch, worum es in den Quellen geht.
      <button class="verweis" onclick={zusammenfassen}>Zusammenfassung schreiben</button>
    </p>
  {/if}
  {#if strittig && entscheiden}
    <p class="strittig klein">
      Bei {mehrzahl(strittig, "Textstelle", "Textstellen")} blieben die Modelle uneinig; sie {strittig === 1 ? "zählt" : "zählen"} nicht mit.
      <button class="verweis" onclick={entscheiden}>Selbst entscheiden</button>
    </p>
  {/if}
  <div class="lesen">
    <div class="papier" use:einbetten={html}></div>
    {#if !vorab}<nav class="inhalt" aria-label="Inhalt des Berichts">
      <p class="ueberzeile">Inhalt</p>
      <ol>
        {#each kapitel as k, i (i)}
          <li><button class:hier={i === hier} aria-current={i === hier ? "true" : undefined} onclick={() => springen(k.ziel, i)}>{k.titel}</button></li>
        {/each}
      </ol>
    </nav>{/if}
  </div>
{:else if fehler}
  <div class="karte"><Ladefehler text="Der Bericht lässt sich gerade nicht aufbauen." grund={fehler} {erneut} /></div>
{:else}
  <div class="karte" aria-busy="true"><p class="leise-text">Der Bericht wird geschrieben …</p></div>
{/if}

<style>
  .strittig { color: var(--text-2); margin-bottom: var(--a3); }
  .lesen { display: grid; grid-template-columns: minmax(0, 1fr) 180px; gap: var(--a6); align-items: start; }
  .papier { container: bericht / inline-size; border: 1px solid var(--linie); border-radius: var(--rund-g); box-shadow: var(--schatten); overflow: clip; }
  .inhalt { position: sticky; top: 72px; }
  .inhalt ol { list-style: none; margin: var(--a2) 0 0; padding: 0; border-left: 1px solid var(--linie); }
  .inhalt button { display: block; width: 100%; min-height: 0; margin-left: -1px; padding: 4px 0 4px var(--a3); border: none; border-left: 2px solid transparent; border-radius: 0; background: none; text-align: left; font-size: var(--gr-mini); line-height: 1.4; color: var(--text-3); }
  .inhalt button:hover { color: var(--text); }
  .inhalt button.hier { color: var(--text); font-weight: var(--halb); border-left-color: var(--text); }
  @media (max-width: 1099px) {
    .lesen { grid-template-columns: minmax(0, 1fr); }
    .inhalt { display: none; }
  }
</style>

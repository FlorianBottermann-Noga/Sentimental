<script lang="ts" module>
  /** Linien-Symbole (24 × 24, Strich 1,8). Eine Quelle für alle Symbole der App. */
  const PFADE = {
    menue: '<circle cx="5" cy="12" r="1.6" fill="currentColor" stroke="none"/><circle cx="12" cy="12" r="1.6" fill="currentColor" stroke="none"/><circle cx="19" cy="12" r="1.6" fill="currentColor" stroke="none"/>',
    leiste: '<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><path d="M9.5 4.5v15"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    ordner: '<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>',
    ordnerplus: '<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/><path d="M12 10.5v5M9.5 13h5"/>',
    pfeil: '<path d="m9 6 6 6-6 6"/>',
    hilfe: '<circle cx="12" cy="12" r="8.5"/><path d="M9.6 9.4a2.5 2.5 0 0 1 4.8.9c0 1.7-2.4 2.2-2.4 3.7"/><circle cx="12" cy="16.9" r="0.9" fill="currentColor" stroke="none"/>',
    info: '<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5.5"/><circle cx="12" cy="7.9" r="0.9" fill="currentColor" stroke="none"/>',
    mikrofon: '<rect x="9" y="3.5" width="6" height="11" rx="3"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v2.5"/>',
    schliessen: '<path d="m6.5 6.5 11 11M17.5 6.5l-11 11"/>',
    stift: '<path d="M4.5 19.5h4l10-10a2.8 2.8 0 0 0-4-4l-10 10z"/><path d="m13.5 6.5 4 4"/>',
    papierkorb: '<path d="M4.5 7h15M10 4.5h4M6.5 7l.8 11.2a1.8 1.8 0 0 0 1.8 1.8h5.8a1.8 1.8 0 0 0 1.8-1.8L17.5 7"/>',
    hinaus: '<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/><path d="M9.5 13h5"/>',
    herunter: '<path d="M12 4.5v11M7.5 11l4.5 4.5 4.5-4.5M5 19.5h14"/>',
    haken: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
    zahnrad:
      '<path d="M18.61 9.71 20.99 10.03v3.94l-2.38.32-.31.76 1.45 1.91-2.79 2.79-1.91-1.45-.76.31-.32 2.38h-3.94l-.32-2.38-.76-.31-1.91 1.45-2.79-2.79 1.45-1.91-.31-.76-2.38-.32v-3.94l2.38-.32.31-.76-1.45-1.91 2.79-2.79 1.91 1.45.76-.31.32-2.38h3.94l.32 2.38.76.31 1.91-1.45 2.79 2.79-1.45 1.91z"/><circle cx="12" cy="12" r="3"/>',
    warnung: '<path d="M12 4.5 3.2 19.5h17.6z"/><path d="M12 10.2v4.3"/><circle cx="12" cy="17" r="0.9" fill="currentColor" stroke="none"/>',
    aktualisieren: '<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3"/><path d="M19.5 4.2v4.3h-4.3"/>',
    modell: '<rect x="6.5" y="6.5" width="11" height="11" rx="2"/><path d="M9.5 3.5v3M14.5 3.5v3M9.5 17.5v3M14.5 17.5v3M3.5 9.5h3M3.5 14.5h3M17.5 9.5h3M17.5 14.5h3"/>',
    // Arten von Quellen, wie kern::grafik::symbol sie im Bericht zeichnet
    webseite: '<circle cx="12" cy="12" r="8.5"/><ellipse cx="12" cy="12" rx="3.6" ry="8.5"/><path d="M3.5 12h17M5 7.5h14M5 16.5h14"/>',
    dokument: '<path d="M6 3.5h8l4 4v13H6z"/><path d="M14 3.5v4h4M9 11.5h6M9 14.5h6M9 17.5h4"/>',
    tabelle: '<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="M3.5 9.7h17M3.5 14.3h17M9.5 5v14"/>',
    bild: '<rect x="3.5" y="5" width="17" height="14" rx="2"/><circle cx="9" cy="10" r="1.8"/><path d="M4 17.5l5-4.5 3.5 3 3-2.5 4.5 4"/>',
    audio: '<path d="M4 10v4M8 7v10M12 4v16M16 8v8M20 10.5v3"/>',
    video: '<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="M10.2 9.2v5.6l4.6-2.8z"/>',
    text: '<path d="M5 7h14M5 11h14M5 15h10M5 19h6"/>',
    // Training: die Antworten
    lob: '<path d="M7.5 10.5v9h-3v-9z"/><path d="M7.5 10.5 11 4.2a1.8 1.8 0 0 1 3.3 1.3l-.8 3.5h5a2 2 0 0 1 2 2.3l-1.1 6.3a2.2 2.2 0 0 1-2.2 1.9H7.5"/>',
    sachlich: '<circle cx="12" cy="12" r="8.5"/><path d="M8.5 14.5h7"/><circle cx="9" cy="10" r="0.9" fill="currentColor" stroke="none"/><circle cx="15" cy="10" r="0.9" fill="currentColor" stroke="none"/>',
    kritik: '<path d="M7.5 13.5v-9h-3v9z"/><path d="M7.5 13.5 11 19.8a1.8 1.8 0 0 0 3.3-1.3l-.8-3.5h5a2 2 0 0 0 2-2.3l-1.1-6.3a2.2 2.2 0 0 0-2.2-1.9H7.5"/>',
    beides: '<path d="M4.5 12h5M7 9.5v5M14.5 12h5"/><path d="M12 4.5v15"/>',
    rueckgaengig: '<path d="M9 14.5 4.5 10 9 5.5"/><path d="M4.5 10h9.5a5.5 5.5 0 0 1 0 11h-3"/>',
  } as const;
  export type SymbolName = keyof typeof PFADE;
</script>

<script lang="ts">
  let { name, groesse = 18 }: { name: SymbolName; groesse?: number } = $props();
</script>

<svg
  viewBox="0 0 24 24"
  width={groesse}
  height={groesse}
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false">{@html PFADE[name]}</svg>

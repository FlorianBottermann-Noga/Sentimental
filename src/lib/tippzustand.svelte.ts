// Ein gemeinsamer Hinweis beim Darüberfahren für alle Diagramme und Bedienelemente.
export const tipp = $state({ sichtbar: false, x: 0, y: 0, zeilen: [] as string[] });

export function zeigen(e: MouseEvent | FocusEvent, zeilen: string[]) {
  let x = 0;
  let y = 0;
  if (e instanceof MouseEvent) {
    x = e.clientX;
    y = e.clientY;
  } else if (e.target instanceof Element) {
    const r = e.target.getBoundingClientRect();
    x = r.left + r.width / 2;
    y = r.bottom - 8;
  }
  // Rechts unten am Zeiger, am Fensterrand nach innen geklappt. Die Höhe ist geschätzt: Eine
  // Zeile fasst in der größten Breite (280 px) gut 40 Zeichen.
  const hoehe = 12 + zeilen.reduce((s, z) => s + Math.max(1, Math.ceil(z.length / 40)) * 18, 0);
  tipp.x = Math.max(8, Math.min(x + 14, window.innerWidth - 296));
  tipp.y = Math.max(8, Math.min(y + 14, window.innerHeight - 8 - hoehe));
  tipp.zeilen = zeilen;
  tipp.sichtbar = true;
}

export function verbergen() {
  tipp.sichtbar = false;
}

/**
 * Hinweis an einem Bedienelement statt des eingebauten `title` (`use:hinweis={"…"}`): erscheint
 * nach kurzem Verweilen mit der Maus und bei Fokus mit der Tastatur. Für Screenreader braucht
 * das Element seinen Namen weiter selbst (Text oder `aria-label`). Leer: kein Hinweis.
 */
export function hinweis(el: HTMLElement, text: string | string[] | undefined) {
  let inhalt = text;
  let uhr: ReturnType<typeof setTimeout> | undefined;
  let gezeigt = false;
  let zuletzt: MouseEvent | FocusEvent | null = null;
  /** Nach einem Klick kein Hinweis mehr, bis der Zeiger das Element verlassen hat. */
  let geklickt = false;

  function weg() {
    clearTimeout(uhr);
    uhr = undefined;
    if (gezeigt) verbergen();
    gezeigt = false;
  }
  function bald(e: MouseEvent | FocusEvent) {
    zuletzt = e;
    if (uhr !== undefined || gezeigt || geklickt) return;
    uhr = setTimeout(() => {
      uhr = undefined;
      const zeilen = (Array.isArray(inhalt) ? inhalt : [inhalt ?? ""]).filter(Boolean);
      if (!zuletzt || !zeilen.length || !el.isConnected) return;
      zeigen(zuletzt, zeilen);
      gezeigt = true;
    }, 450);
  }
  const fokus = (e: FocusEvent) => el.matches(":focus-visible") && bald(e);
  const klick = () => {
    geklickt = true;
    weg();
  };
  const verlassen = () => {
    geklickt = false;
    weg();
  };

  el.addEventListener("pointermove", bald);
  el.addEventListener("pointerleave", verlassen);
  el.addEventListener("pointerdown", klick);
  el.addEventListener("focus", fokus);
  el.addEventListener("blur", weg);
  return {
    update(neu: string | string[] | undefined) {
      inhalt = neu;
      if (!neu || !neu.length) weg();
    },
    destroy() {
      weg();
      el.removeEventListener("pointermove", bald);
      el.removeEventListener("pointerleave", verlassen);
      el.removeEventListener("pointerdown", klick);
      el.removeEventListener("focus", fokus);
      el.removeEventListener("blur", weg);
    },
  };
}

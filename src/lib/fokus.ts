/**
 * Setzt den Fokus, sobald das Element eingeblendet ist. Das HTML-Attribut `autofocus` wirkt in
 * WebKit nur beim Laden der Seite, nicht bei Feldern, die erst später erscheinen.
 */
export function fokus(el: HTMLElement) {
  requestAnimationFrame(() => el.focus());
}

/**
 * Öffnet einen Hinweisdialog und legt den Fokus auf den Dialog selbst statt auf den ersten
 * Knopf: Nach einem Mausklick erscheint so kein Fokusrahmen am Schließen-Knopf, und Tab führt
 * trotzdem in den Dialog. Esc schließt wie gewohnt.
 */
export function oeffnen(dialog: HTMLDialogElement | undefined) {
  if (!dialog) return;
  dialog.showModal();
  dialog.tabIndex = -1;
  dialog.focus();
}

/** Liegt gerade ein Fenster, ein Menü oder die schwebende Seitenleiste über der Ansicht? Dann gelten Tasten dort, nicht dahinter. */
export const fensterOffen = () => document.querySelector("dialog[open], [role=menu], aside.schwebend.offen") !== null;

/**
 * Hält Escape zurück, solange ein Fenster speichert oder lädt. `preventDefault` im Ereignis
 * `cancel` genügt nicht: Beim zweiten Druck schließt Chromium den Dialog trotzdem.
 */
export function escapeHalten(e: KeyboardEvent, gesperrt: boolean) {
  if (gesperrt && e.key === "Escape") e.preventDefault();
}

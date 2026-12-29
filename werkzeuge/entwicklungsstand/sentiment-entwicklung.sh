#!/usr/bin/env bash
# Sentimental: neueste Entwicklung starten (Linux)
#
# Einmal im Terminal ausführen: richtet eine Verknüpfung auf dem Schreibtisch ein, installiert die
# App mit der Paketverwaltung (fragt nach dem Passwort) und startet sie. Danach holt die Verknüpfung
# bei jedem Start den neuesten erfolgreichen Bau aus GitHub (Arbeitsablauf „Bauen“, gleich welcher
# Branch). Ist er schon installiert, startet sie sofort; ohne Netz startet sie die installierte
# Fassung. Bauten bleiben 14 Tage auf GitHub; ist der neueste abgelaufen, lässt das Skript GitHub die
# App aus dem Quelltext neu bauen.
#
# Braucht die GitHub CLI (gh), einmal angemeldet. Das Skript meldet an, falls nötig; der Zugang
# bleibt im Schlüsselbund von gh und steht in keiner Datei dieses Skripts.
#
# © 2026 Florian Bottermann-Noga. PolyForm Noncommercial 1.0.0 (LICENSE.md).
# Deutsche Anführungszeichen („…“) in Meldungen sind gewollt.
# shellcheck disable=SC1111
set -uo pipefail

REPO="FlorianBottermann-Noga/Sentimental"
ARTEFAKT="Sentimental-Linux"
NAME="Sentimental (Entwicklung)"
ZIEL="${XDG_DATA_HOME:-$HOME/.local/share}/sentimental-entwicklung"
STAND="$ZIEL/stand.txt"
SKRIPT="$ZIEL/sentiment-entwicklung.sh"
WARTEN="${SENTIMENTAL_WARTEN:-60}"

melden() {
  echo "$*"
  if command -v notify-send >/dev/null 2>&1; then notify-send -a "Sentimental" "$NAME" "$*" || true; fi
}

abbrechen() {
  echo >&2
  echo "Fehler: $*" >&2
  if command -v notify-send >/dev/null 2>&1; then notify-send -u critical -a "Sentimental" "$NAME" "$*" || true; fi
  if [ -t 0 ]; then read -r -p "Eingabetaste zum Schließen …" _; fi
  exit 1
}

gh_pruefen() {
  if ! command -v gh >/dev/null 2>&1; then
    abbrechen "Die GitHub CLI (gh) fehlt. Installieren, etwa mit „sudo apt install gh“ (Debian, Ubuntu) oder „sudo dnf install gh“ (Fedora); Anleitung: https://cli.github.com"
  fi
}

zugang_pruefen() {
  gh api "repos/$REPO" --jq .name >/dev/null 2>&1
}

anmelden() {
  if zugang_pruefen; then return 0; fi
  echo "Anmelden bei GitHub, damit das Skript die Bauten herunterladen darf."
  gh auth login --hostname github.com --git-protocol https --web || abbrechen "Die Anmeldung bei GitHub hat nicht geklappt."
  zugang_pruefen || abbrechen "Nach der Anmeldung antwortet GitHub nicht für $REPO. Bitte später noch einmal versuchen."
}

# Neuester erfolgreicher Bau: „ID<TAB>Branch<TAB>Commit<TAB>Datum“, leer ohne Netz oder Zugang.
# Nur von Hand gestartete Läufe: Das kann nur, wer in diesem Repository schreiben darf. Ein Pull
# Request von außen könnte den Ablauf ändern und eigene Pakete unterschieben.
neuester_bau() {
  gh api "repos/$REPO/actions/workflows/bauen.yml/runs?event=workflow_dispatch&status=success&per_page=1" \
    --jq '.workflow_runs[0] | select(. != null) | [.id, .head_branch, .head_sha[0:7], .created_at[0:10]] | @tsv' 2>/dev/null
}

# Liegen die Pakete dieses Baus noch auf GitHub? Bei einer unklaren Antwort ja: Dann entscheidet
# der Download.
bau_vorhanden() {
  local liste
  liste="$(gh api "repos/$REPO/actions/runs/$1/artifacts" --jq '.artifacts[] | [.name, .expired] | @tsv' 2>/dev/null)" || return 0
  grep -qxF "$ARTEFAKT"$'\t'"false" <<< "$liste"
}

# Neuester Lauf von „Bauen“, gleich in welchem Zustand: „ID<TAB>Zustand<TAB>Ergebnis“.
letzter_lauf() {
  gh api "repos/$REPO/actions/workflows/bauen.yml/runs?event=workflow_dispatch&per_page=1" \
    --jq '.workflow_runs[0] | select(. != null) | [.id, .status, .conclusion // "-"] | @tsv' 2>/dev/null
}

# Lässt GitHub die App aus `main` neu bauen; ein schon laufender Bau genügt.
neu_bauen() {
  local id zustand rest
  IFS=$'\t' read -r id zustand rest <<< "$(letzter_lauf)"
  if [ -n "$id" ] && [ "$zustand" != "completed" ]; then return 0; fi
  gh api -X POST "repos/$REPO/actions/workflows/bauen.yml/dispatches" -f ref=main >/dev/null 2>&1
}

# Wartet auf einen erfolgreichen Bau nach dem mit der ID $1.
auf_bau_warten() {
  local bau id zustand ergebnis fehlt=0
  while true; do
    sleep "$WARTEN"
    bau="$(neuester_bau)"
    if [ -n "$bau" ] && [ "${bau%%$'\t'*}" != "$1" ]; then return 0; fi
    IFS=$'\t' read -r id zustand ergebnis <<< "$(letzter_lauf)"
    if [ -z "$id" ]; then
      fehlt=$((fehlt + 1))
      [ "$fehlt" -lt 10 ] || abbrechen "GitHub antwortet nicht mehr. Starte das Skript später noch einmal; der Bau läuft weiter."
      continue
    fi
    fehlt=0
    if [ "$zustand" = "completed" ] && [ "$id" != "$1" ] && [ "$ergebnis" != "success" ]; then
      abbrechen "Der Bau auf GitHub ist nicht gelungen ($ergebnis)."
    fi
    printf '.'
  done
}

installiert() {
  command -v sentimental >/dev/null 2>&1
}

app_starten() {
  if command -v setsid >/dev/null 2>&1; then
    setsid -f sentimental >/dev/null 2>&1 < /dev/null
  else
    nohup sentimental >/dev/null 2>&1 < /dev/null &
    disown || true
  fi
}

# Installiert das Paket aus dem Ordner $1. Beim ersten Mal holt die Paketverwaltung fehlende
# Bibliotheken; danach wird ersetzt, auch wenn die Fassungsnummer gleich geblieben ist.
paket_installieren() {
  local deb="$1/Sentimental-Linux.deb" rpm="$1/Sentimental-Linux.rpm"
  echo "Installiere (das System fragt eventuell nach deinem Passwort) …"
  if command -v apt-get >/dev/null 2>&1; then
    if installiert && sudo dpkg -i "$deb"; then return 0; fi
    sudo apt-get install -y "$deb"
  elif command -v dnf >/dev/null 2>&1; then
    if installiert && sudo rpm -U --force "$rpm"; then return 0; fi
    sudo dnf install -y "$rpm"
  elif command -v zypper >/dev/null 2>&1; then
    if installiert && sudo rpm -U --force "$rpm"; then return 0; fi
    sudo zypper --non-interactive install --allow-unsigned-rpm "$rpm"
  else
    abbrechen "Diese Linux-Fassung kennt weder apt noch dnf oder zypper."
  fi
}

aktualisieren_und_starten() {
  gh_pruefen
  mkdir -p "$ZIEL"
  local bau id branch commit datum ordner stand_id="" stand_text="unbekannt"
  if [ -f "$STAND" ]; then IFS=$'\t' read -r stand_id stand_text < "$STAND"; fi
  bau="$(neuester_bau)"
  if [ -z "$bau" ]; then
    if installiert && ! zugang_pruefen; then
      melden "Keine Verbindung zu GitHub. Starte die installierte Fassung ($stand_text)."
      app_starten
      return
    fi
    zugang_pruefen || abbrechen "Keine Verbindung zu GitHub oder nicht angemeldet. Bitte die Internetverbindung prüfen; zum Anmelden einmal „$SKRIPT --einrichten“ im Terminal ausführen."
    abbrechen "Es gibt noch keinen erfolgreichen Bau. Er entsteht im Arbeitsablauf „Bauen“ auf GitHub."
  fi
  IFS=$'\t' read -r id branch commit datum <<< "$bau"
  if installiert && [ "$id" = "$stand_id" ]; then
    melden "Starte $branch, Commit $commit vom $datum."
    app_starten
    return
  fi
  if ! bau_vorhanden "$id"; then
    local gestartet=ja
    neu_bauen || gestartet=nein
    if installiert; then
      if [ "$gestartet" = ja ]; then
        melden "Die neueste Fassung ist auf GitHub abgelaufen. GitHub baut sie gerade neu; in etwa einer Stunde lädt die Verknüpfung sie. Starte die installierte Fassung."
      else
        melden "Die neueste Fassung ist auf GitHub abgelaufen und lässt sich gerade nicht neu bauen. Starte die installierte Fassung."
      fi
      app_starten
      return
    fi
    [ "$gestartet" = ja ] || abbrechen "Die Installationspakete sind auf GitHub abgelaufen und ließen sich nicht neu bauen (das geht nur mit Schreibrecht). Auf GitHub unter „Actions“ den Ablauf „Bauen“ starten, dann dieses Skript erneut."
    echo "Die Installationspakete sind auf GitHub abgelaufen (nach 14 Tagen). GitHub baut die App jetzt aus dem Quelltext neu; das dauert 30 bis 60 Minuten."
    echo "Lass dieses Fenster offen, dann geht es von selbst weiter, oder starte das Skript später noch einmal."
    auf_bau_warten "$id"
    echo
    IFS=$'\t' read -r id branch commit datum <<< "$(neuester_bau)"
  fi
  melden "Lade die neueste Entwicklung: $branch, Commit $commit vom $datum …"
  ordner="$(mktemp -d)"
  # Lesbar für die Paketverwaltung, die unter einem anderen Benutzer prüft.
  chmod 755 "$ordner"
  if ! gh run download "$id" -R "$REPO" -n "$ARTEFAKT" -D "$ordner"; then
    rm -rf "$ordner"
    abbrechen "Der Bau $id ließ sich nicht laden. Bitte die Internetverbindung prüfen und noch einmal starten."
  fi
  if ! paket_installieren "$ordner"; then
    rm -rf "$ordner"
    abbrechen "Die Paketverwaltung hat abgelehnt (Meldung oben)."
  fi
  rm -rf "$ordner"
  printf '%s\t%s\n' "$id" "$branch, Commit $commit vom $datum" > "$STAND"
  melden "Starte $branch, Commit $commit vom $datum."
  app_starten
}

symbol_schreiben() {
  base64 -d > "$ZIEL/symbol.png" <<'SYMBOL'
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
Xmxfqdv+F6QwLkIXxhioAAAAAElFTkSuQmCC
SYMBOL
}

einrichten() {
  gh_pruefen
  anmelden
  mkdir -p "$ZIEL"
  if [ "$(readlink -f "$0")" != "$(readlink -f "$SKRIPT" 2>/dev/null || echo -)" ]; then
    cp "$0" "$SKRIPT"
  fi
  chmod +x "$SKRIPT"
  symbol_schreiben
  local schreibtisch eintrag
  schreibtisch="$(xdg-user-dir DESKTOP 2>/dev/null || true)"
  if [ -z "$schreibtisch" ] || [ "$schreibtisch" = "$HOME" ]; then
    if [ -d "$HOME/Schreibtisch" ]; then schreibtisch="$HOME/Schreibtisch"; else schreibtisch="$HOME/Desktop"; fi
  fi
  mkdir -p "$schreibtisch" "${XDG_DATA_HOME:-$HOME/.local/share}/applications"
  eintrag="[Desktop Entry]
Type=Application
Name=$NAME
Comment=Holt den neuesten Entwicklungsstand von GitHub und startet ihn
Exec=\"$SKRIPT\"
Icon=$ZIEL/symbol.png
Terminal=true
Categories=Office;
"
  printf '%s' "$eintrag" > "$schreibtisch/sentimental-entwicklung.desktop"
  printf '%s' "$eintrag" > "${XDG_DATA_HOME:-$HOME/.local/share}/applications/sentimental-entwicklung.desktop"
  chmod +x "$schreibtisch/sentimental-entwicklung.desktop"
  # GNOME startet Verknüpfungen auf dem Schreibtisch erst, wenn sie als vertrauenswürdig gelten.
  gio set "$schreibtisch/sentimental-entwicklung.desktop" metadata::trusted true >/dev/null 2>&1 || true
  echo "Verknüpfung angelegt: $schreibtisch/sentimental-entwicklung.desktop (auch im Anwendungsmenü)."
  aktualisieren_und_starten
}

case "${1:-}" in
  --einrichten) einrichten ;;
  --entfernen)
    rm -rf "$ZIEL"
    rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/applications/sentimental-entwicklung.desktop"
    for d in "$(xdg-user-dir DESKTOP 2>/dev/null || true)" "$HOME/Schreibtisch" "$HOME/Desktop"; do
      [ -n "$d" ] && rm -f "$d/sentimental-entwicklung.desktop"
    done
    echo "Verknüpfung entfernt. Die App selbst entfernst du mit der Paketverwaltung (Paket „sentimental“); Analysen und Modelle bleiben erhalten."
    ;;
  "")
    # Von woanders gestartet (etwa nach dem Herunterladen): erst einrichten.
    if [ "$(readlink -f "$0")" != "$(readlink -f "$SKRIPT" 2>/dev/null || echo -)" ]; then einrichten; else aktualisieren_und_starten; fi
    ;;
  *) echo "Aufruf: $0 [--einrichten | --entfernen]"; exit 2 ;;
esac

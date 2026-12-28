#!/bin/sh
# Sentimental installieren oder aktualisieren (Linux, 64 Bit)
#
#   curl -fsSL https://raw.githubusercontent.com/FlorianBottermann-Noga/Sentimental/main/installieren.sh | sh
#
# Lädt das neueste Paket von GitHub, prüft seine Prüfsumme und installiert es mit der
# Paketverwaltung des Systems. Dafür fragt das System nach dem Passwort. Analysen und Modelle
# bleiben beim Aktualisieren erhalten.
#
# © 2026 Florian Bottermann-Noga. PolyForm Noncommercial 1.0.0 (LICENSE.md).
set -eu

QUELLE="${SENTIMENTAL_QUELLE:-https://github.com/FlorianBottermann-Noga/Sentimental/releases/latest/download}"
SEITE="https://github.com/FlorianBottermann-Noga/Sentimental"

abbrechen() {
    printf '\nNicht installiert: %s\n' "$1" >&2
    exit 1
}

laden() { # Datei Ziel
    if command -v curl >/dev/null 2>&1; then
        curl -fL --retry 3 --progress-bar -o "$2" "$QUELLE/$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -q -O "$2" "$QUELLE/$1"
    else
        abbrechen "Es fehlt curl oder wget."
    fi || abbrechen "$1 ließ sich nicht laden. Prüfe die Internetverbindung und versuch es noch einmal."
}

als_admin() {
    if [ "$(id -u)" -eq 0 ]; then
        "$@" </dev/null
    elif command -v sudo >/dev/null 2>&1; then
        sudo "$@" </dev/null
    else
        abbrechen "Zum Installieren braucht es Administratorrechte (sudo)."
    fi
}

haupt() {
    [ "$(uname -s)" = Linux ] || abbrechen "Dieses Skript ist für Linux. Für Windows steht der Befehl auf $SEITE"
    [ "$(uname -m)" = x86_64 ] || abbrechen "Sentimental gibt es nur für 64-Bit-Prozessoren von Intel und AMD (x86_64)."

    if command -v apt-get >/dev/null 2>&1; then
        datei=Sentimental-Linux.deb
    elif command -v dnf >/dev/null 2>&1 || command -v zypper >/dev/null 2>&1; then
        datei=Sentimental-Linux.rpm
    else
        abbrechen "Diese Linux-Fassung kennt weder apt noch dnf oder zypper. Pakete zum Herunterladen: $SEITE/releases"
    fi

    ordner="$(mktemp -d)"
    trap 'rm -rf "$ordner"' EXIT
    trap 'exit 130' INT TERM
    chmod 755 "$ordner"

    echo "Lade Sentimental …"
    laden SHA256SUMS "$ordner/SHA256SUMS"
    laden "$datei" "$ordner/$datei"

    soll="$(grep " $datei\$" "$ordner/SHA256SUMS" | cut -d ' ' -f 1)"
    ist="$(sha256sum "$ordner/$datei" | cut -d ' ' -f 1)"
    [ -n "$soll" ] && [ "$soll" = "$ist" ] ||
        abbrechen "Die Prüfsumme stimmt nicht. Versuch es in ein paar Minuten noch einmal."

    echo "Installiere (das System fragt eventuell nach deinem Passwort) …"
    if [ "$datei" = Sentimental-Linux.deb ]; then
        als_admin apt-get update -qq || echo "Hinweis: Die Paketlisten ließen sich nicht ganz auffrischen."
        als_admin env DEBIAN_FRONTEND=noninteractive apt-get install -y "$ordner/$datei" ||
            abbrechen "Die Paketverwaltung hat abgelehnt (Meldung oben). Sentimental braucht Ubuntu 22.04, Debian 12, Linux Mint 21 oder neuer."
    elif command -v dnf >/dev/null 2>&1; then
        als_admin dnf install -y "$ordner/$datei" ||
            abbrechen "Die Paketverwaltung hat abgelehnt (Meldung oben)."
    else
        als_admin zypper --non-interactive install --allow-unsigned-rpm "$ordner/$datei" ||
            abbrechen "Die Paketverwaltung hat abgelehnt (Meldung oben)."
    fi

    echo
    echo "Fertig. Du findest Sentimental im Anwendungsmenü."
    echo "Beim ersten Start lädt die App ihre beiden Sprachmodelle (etwa 35 GB)."
}

haupt "$@"

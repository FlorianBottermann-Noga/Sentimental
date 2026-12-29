#!/bin/sh
# Prüft den Installationsbefehl auf einem frischen Linux (in einem Wegwerf-Container, als root).
set -eu
adresse=http://127.0.0.1:8123

if command -v apt-get >/dev/null; then
    apt-get update -qq && apt-get install -y -qq curl ca-certificates >/dev/null
    vorhanden() { dpkg -s sentimental 2>/dev/null | grep -q '^Status: install ok installed'; }
else
    vorhanden() { rpm -q sentimental >/dev/null 2>&1; }
fi

echo "== Falsche Prüfsumme: nichts installieren"
if curl -fsSL "$adresse/installieren.sh" | SENTIMENTAL_QUELLE="$adresse/kaputt" sh; then
    echo "Fehler: trotz falscher Prüfsumme ohne Meldung beendet"; exit 1
fi
if vorhanden; then echo "Fehler: trotz falscher Prüfsumme installiert"; exit 1; fi

echo "== Installieren"
curl -fsSL "$adresse/installieren.sh" | SENTIMENTAL_QUELLE="$adresse/download" sh
vorhanden

echo "== Alle Bibliotheken da?"
programm="$(command -v sentimental)"
if ldd "$programm" | grep 'not found'; then echo "Fehler: Bibliotheken fehlen"; exit 1; fi

echo "== Noch einmal (aktualisieren)"
curl -fsSL "$adresse/installieren.sh" | SENTIMENTAL_QUELLE="$adresse/download" sh
vorhanden
find /tmp -maxdepth 1 -name 'tmp.*' | grep . && { echo "Fehler: Reste in /tmp"; exit 1; }
echo "In Ordnung"

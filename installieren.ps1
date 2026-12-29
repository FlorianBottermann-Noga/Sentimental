# Sentimental installieren oder aktualisieren (Windows 10 und 11, 64 Bit)
#
#   irm https://raw.githubusercontent.com/FlorianBottermann-Noga/Sentimental/main/installieren.ps1 | iex
#
# Installiert die neueste Fassung von GitHub nur für dein Benutzerkonto, ohne Administratorrechte.
# Vorher wird die Prüfsumme der Datei geprüft. Analysen und Modelle bleiben beim Aktualisieren
# erhalten. Entfernen: Windows-Einstellungen, Apps, Sentimental.
#
# Für die Pflege: ohne BOM speichern (sonst scheitert iex) und in Zeichenketten weder deutsche
# Anführungszeichen noch Gedankenstriche oder ein großes A-Umlaut verwenden: Windows PowerShell 5.1
# läse sie aus einer gespeicherten Datei falsch.
#
# (c) 2026 Florian Bottermann-Noga. PolyForm Noncommercial 1.0.0 (LICENSE.md).
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'   # Die Fortschrittsanzeige bremst Windows PowerShell stark aus.
    $quelle = 'https://github.com/FlorianBottermann-Noga/Sentimental/releases/latest/download'
    if ($env:SENTIMENTAL_QUELLE) { $quelle = $env:SENTIMENTAL_QUELLE }
    $datei = 'Sentimental-Windows.exe'
    $ordner = Join-Path ([IO.Path]::GetTempPath()) ('sentimental-' + [Guid]::NewGuid().ToString('N'))

    try {
        if (-not [Environment]::Is64BitOperatingSystem -or $env:PROCESSOR_ARCHITECTURE -eq 'ARM64' -or $env:PROCESSOR_ARCHITEW6432 -eq 'ARM64') {
            throw 'Sentimental gibt es nur für 64-Bit-Prozessoren von Intel und AMD.'
        }
        if (Get-Process -Name 'sentimental' -ErrorAction SilentlyContinue) {
            throw 'Sentimental läuft gerade. Schließe die App und starte den Befehl noch einmal. Eine laufende Analyse setzt danach dort fort, wo sie war.'
        }
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        New-Item -ItemType Directory -Path $ordner | Out-Null

        Write-Host 'Lade Sentimental (etwa 32 MB) ...'
        $summen = Join-Path $ordner 'SHA256SUMS'
        $setup = Join-Path $ordner $datei
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$quelle/SHA256SUMS" -OutFile $summen
            Invoke-WebRequest -UseBasicParsing -Uri "$quelle/$datei" -OutFile $setup
        } catch {
            throw "Der Download hat nicht geklappt. Prüfe die Internetverbindung und versuch es noch einmal. ($($_.Exception.Message))"
        }

        $soll = Get-Content -LiteralPath $summen | ForEach-Object { $teile = $_ -split '\s+'; if ($teile[1] -eq $datei) { $teile[0] } }
        $ist = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash
        if (-not $soll -or $soll -ne $ist) {
            throw 'Die Prüfsumme stimmt nicht. Versuch es in ein paar Minuten noch einmal.'
        }

        Write-Host 'Installiere ...'
        $lauf = Start-Process -FilePath $setup -ArgumentList '/S' -Wait -PassThru
        if ($lauf.ExitCode -ne 0) { throw "Das Installationsprogramm meldet Fehler $($lauf.ExitCode)." }
        $eintrag = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sentimental' -ErrorAction SilentlyContinue
        if (-not $eintrag) { throw 'Windows hat das Installationsprogramm nicht ausgeführt.' }

        Write-Host ''
        Write-Host "Fertig. Sentimental $($eintrag.DisplayVersion) ist installiert, du findest es im Startmenü." -ForegroundColor Green
        Write-Host 'Beim ersten Start lädt die App ihre beiden Sprachmodelle (etwa 35 GB).'
    } catch {
        Write-Host ''
        Write-Host "Nicht installiert: $($_.Exception.Message)" -ForegroundColor Red
    } finally {
        if (Test-Path -LiteralPath $ordner) { Remove-Item -LiteralPath $ordner -Recurse -Force -ErrorAction SilentlyContinue }
    }
}

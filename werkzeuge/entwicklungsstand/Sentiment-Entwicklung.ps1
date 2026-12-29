<#
Sentimental: neueste Entwicklung starten (Windows)

Einmal ausführen (Rechtsklick > „Mit PowerShell ausführen“): richtet eine Verknüpfung auf dem
Desktop ein, installiert den neuesten Bau und startet ihn. Danach prüft die Verknüpfung bei jedem
Start, ob es auf GitHub einen neueren erfolgreichen Bau gibt (Arbeitsablauf „Bauen“, gleich
welcher Branch), installiert ihn still für dein Benutzerkonto (ohne Administratorrechte) und
startet die App. Ohne Netz startet sie die zuletzt installierte Fassung.

Bauten bleiben 14 Tage auf GitHub. Ist der neueste abgelaufen, etwa auf einem neuen Rechner, lässt
das Skript GitHub die App aus dem Quelltext neu bauen und installiert sie, sobald sie fertig ist.

Es bleibt bei dieser einen Verknüpfung: Das Installationsprogramm legt keine eigene an, und
Verknüpfungen früherer Fassungen räumt das Skript weg. Das Skript hält sich selbst aktuell: Bringt
der neueste Bau eine höhere Skriptfassung mit, ersetzt es sich damit und startet neu.

Braucht die GitHub CLI (gh), einmal angemeldet. Das Skript bietet beides an, falls nötig; der
Zugang bleibt in der Anmeldeverwaltung von gh und steht in keiner Datei dieses Skripts.

Entfernen: Sentiment-Entwicklung.ps1 -Entfernen

© 2026 Florian Bottermann-Noga. PolyForm Noncommercial 1.0.0 (LICENSE.md).
#>
param([switch]$Einrichten, [switch]$Entfernen, [switch]$Aufgefrischt)

# Bei jeder Änderung dieses Skripts erhöhen: Installierte Skripte ersetzen sich nur durch eine
# höhere Fassung, damit ältere Bauten sie nie zurückdrehen.
$SkriptFassung = 4

[Console]::OutputEncoding = [Text.Encoding]::UTF8
$Repo = 'FlorianBottermann-Noga/Sentimental'
$Artefakt = 'Sentimental-Windows'
$Name = 'Sentimental (Entwicklung)'
$Produkt = 'Sentimental'
$Prozess = 'sentimental'
$Ziel = Join-Path $env:LOCALAPPDATA 'Sentimental-Entwicklung'
$SkriptImRepo = 'werkzeuge/entwicklungsstand/Sentiment-Entwicklung.ps1'
$Skript = Join-Path $Ziel 'Sentiment-Entwicklung.ps1'
$StandDatei = Join-Path $Ziel 'stand.txt'
$WarteSekunden = 60

function Abbrechen([string]$Text) {
    Write-Host ''
    Write-Host "Fehler: $Text" -ForegroundColor Red
    Read-Host 'Eingabetaste zum Schließen' | Out-Null
    exit 1
}

function Verknuepfung-Pfad {
    Join-Path ([Environment]::GetFolderPath('Desktop')) "$Name.lnk"
}

function Desktop-Verknuepfungen {
    $orte = @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('CommonDesktopDirectory'))
    foreach ($ort in $orte) {
        if ($ort -and (Test-Path -LiteralPath $ort)) { Get-ChildItem -LiteralPath $ort -Filter '*.lnk' -ErrorAction SilentlyContinue }
    }
}

# Entfernt Verknüpfungen auf dem Desktop, die direkt eine installierte App starten statt dieses
# Skripts: Sie starten nur die zuletzt installierte Fassung und stiften Verwirrung.
function Direkte-Verknuepfungen-Entfernen([string[]]$Muster) {
    $shell = New-Object -ComObject WScript.Shell
    foreach ($datei in Desktop-Verknuepfungen) {
        if ($datei.FullName -eq (Verknuepfung-Pfad)) { continue }
        $zielPfad = ''
        try { $zielPfad = $shell.CreateShortcut($datei.FullName).TargetPath } catch { continue }
        foreach ($m in $Muster) {
            if ($zielPfad -and ($zielPfad -like $m)) {
                Remove-Item -LiteralPath $datei.FullName -Force -ErrorAction SilentlyContinue
                if (-not (Test-Path -LiteralPath $datei.FullName)) { Write-Host "Verknüpfung entfernt: $($datei.Name)" }
                break
            }
        }
    }
}

function Pfad-Auffrischen {
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
}

function Gh-Da {
    [bool](Get-Command gh -ErrorAction SilentlyContinue)
}

function Gh-Installieren {
    if (Gh-Da) { return }
    Pfad-Auffrischen
    if (Gh-Da) { return }
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
        Abbrechen 'Die GitHub CLI (gh) fehlt. Bitte von https://cli.github.com installieren und dieses Skript erneut ausführen.'
    }
    $antwort = Read-Host 'Die GitHub CLI (gh) fehlt. Jetzt mit winget installieren? (j/n)'
    if ($antwort -notmatch '^[jJyY]') { Abbrechen 'Ohne GitHub CLI lassen sich die Bauten nicht laden.' }
    & winget install --id GitHub.cli --exact --source winget --accept-package-agreements --accept-source-agreements
    Pfad-Auffrischen
    if (-not (Gh-Da)) { Abbrechen 'Die GitHub CLI ist installiert, aber noch nicht auffindbar. Bitte Windows neu anmelden und das Skript erneut ausführen.' }
}

function Zugang-Da {
    & gh api "repos/$Repo" --jq .name *> $null
    $LASTEXITCODE -eq 0
}

function Anmelden {
    if (Zugang-Da) { return }
    Write-Host 'Anmelden bei GitHub, damit das Skript die Bauten herunterladen darf.'
    & gh auth login --hostname github.com --git-protocol https --web
    if (-not (Zugang-Da)) { Abbrechen "Nach der Anmeldung antwortet GitHub nicht für $Repo. Bitte später noch einmal versuchen." }
}

# Neuester erfolgreicher Bau als Objekt (Id, Branch, Commit, Datum); $null ohne Netz oder Zugang.
# Nur von Hand gestartete Läufe: Das kann nur, wer in diesem Repository schreiben darf. Ein Pull
# Request von außen könnte den Ablauf ändern und eigene Pakete unterschieben.
function Neuester-Bau {
    $zeile = & gh api "repos/$Repo/actions/workflows/bauen.yml/runs?event=workflow_dispatch&status=success&per_page=1" --jq '.workflow_runs[0] | select(. != null) | [.id, .head_branch, .head_sha, .created_at[0:10]] | @tsv' 2> $null
    if ($LASTEXITCODE -ne 0 -or -not $zeile) { return $null }
    $teile = "$zeile".Trim() -split "`t"
    if ($teile.Count -lt 4 -or $teile[2].Length -lt 7) { return $null }
    [pscustomobject]@{ Id = $teile[0]; Branch = $teile[1]; Sha = $teile[2]; Commit = $teile[2].Substring(0, 7); Datum = $teile[3] }
}

# Liegen die Installationspakete dieses Baus noch auf GitHub? Bei einer unklaren Antwort $true:
# Dann entscheidet der Download.
function Bau-Vorhanden($bau) {
    $zeilen = & gh api "repos/$Repo/actions/runs/$($bau.Id)/artifacts" --jq '.artifacts[] | [.name, .expired] | @tsv' 2> $null
    if ($LASTEXITCODE -ne 0) { return $true }
    foreach ($z in @($zeilen)) { if ("$z".Trim() -eq "$Artefakt`tfalse") { return $true } }
    $false
}

# Neuester Lauf von „Bauen“, gleich in welchem Zustand: ID, Zustand, Ergebnis.
function Letzter-Lauf {
    $zeile = & gh api "repos/$Repo/actions/workflows/bauen.yml/runs?event=workflow_dispatch&per_page=1" --jq '.workflow_runs[0] | select(. != null) | [.id, .status, .conclusion] | @tsv' 2> $null
    if ($LASTEXITCODE -ne 0 -or -not $zeile) { return $null }
    $teile = "$zeile".TrimEnd("`r", "`n") -split "`t"
    [pscustomobject]@{ Id = $teile[0]; Fertig = ($teile[1] -eq 'completed'); Ergebnis = if ($teile.Count -gt 2) { $teile[2] } else { '' } }
}

# Lässt GitHub die App aus `main` neu bauen; ein schon laufender Bau genügt.
function Neu-Bauen {
    $lauf = Letzter-Lauf
    if ($lauf -and -not $lauf.Fertig) { return $true }
    & gh api -X POST "repos/$Repo/actions/workflows/bauen.yml/dispatches" -f ref=main *> $null
    $LASTEXITCODE -eq 0
}

# Wartet auf den Bau nach $alt und gibt ihn zurück.
function Auf-Bau-Warten($alt) {
    $fehlt = 0
    while ($true) {
        Start-Sleep -Seconds $WarteSekunden
        $bau = Neuester-Bau
        if ($bau -and $bau.Id -ne $alt.Id) { return $bau }
        $lauf = Letzter-Lauf
        if (-not $lauf) {
            $fehlt++
            if ($fehlt -ge 10) { Abbrechen 'GitHub antwortet nicht mehr. Starte das Skript später noch einmal; der Bau läuft weiter.' }
            continue
        }
        $fehlt = 0
        if ($lauf.Fertig -and $lauf.Id -ne $alt.Id -and $lauf.Ergebnis -ne 'success') { Abbrechen "Der Bau auf GitHub ist nicht gelungen ($($lauf.Ergebnis))." }
        Write-Host '.' -NoNewline
    }
}

# Holt dieses Skript aus dem Commit des neuesten Baus und ersetzt das installierte Skript, wenn
# es eine höhere Skriptfassung hat. Gibt $true zurück, wenn es ersetzt wurde.
function Skript-Auffrischen($bau) {
    $zeilen = & gh api "repos/$Repo/contents/$($SkriptImRepo)?ref=$($bau.Sha)" --jq .content 2> $null
    if ($LASTEXITCODE -ne 0 -or -not $zeilen) { return $false }
    try { $bytes = [Convert]::FromBase64String((($zeilen -join '') -replace '\s', '')) } catch { return $false }
    $text = [Text.Encoding]::UTF8.GetString($bytes)
    $treffer = [regex]::Match($text, '(?m)^\$SkriptFassung = (\d+)')
    if (-not $treffer.Success -or [int]$treffer.Groups[1].Value -le $SkriptFassung) { return $false }
    $neu = "$Skript.neu"
    try {
        [IO.File]::WriteAllBytes($neu, $bytes)
        Move-Item -LiteralPath $neu -Destination $Skript -Force
    } catch {
        Remove-Item -LiteralPath $neu -Force -ErrorAction SilentlyContinue
        return $false
    }
    Unblock-File -LiteralPath $Skript -ErrorAction SilentlyContinue
    Write-Host "Startskript aktualisiert (Fassung $($treffer.Groups[1].Value))."
    $true
}

function Bau-Text($bau) {
    "$($bau.Branch), Commit $($bau.Commit) vom $($bau.Datum)"
}

# Installierte App: zuerst laut Deinstallationseintrag, sonst am üblichen Ort.
function Exe-Finden {
    $kandidaten = @()
    foreach ($wurzel in 'HKCU:', 'HKLM:') {
        $e = Get-ItemProperty "$wurzel\Software\Microsoft\Windows\CurrentVersion\Uninstall\$Produkt" -ErrorAction SilentlyContinue
        if ($e -and $e.InstallLocation) { $kandidaten += Join-Path ($e.InstallLocation.Trim('"')) "$Prozess.exe" }
    }
    $kandidaten += Join-Path $env:LOCALAPPDATA "$Produkt\$Prozess.exe"
    $kandidaten += Join-Path $env:ProgramFiles "$Produkt\$Prozess.exe"
    foreach ($k in $kandidaten) { if (Test-Path -LiteralPath $k) { return $k } }
    $null
}

function Bau-Installieren($bau) {
    $laeuft = Get-Process -Name $Prozess -ErrorAction SilentlyContinue
    if ($laeuft) {
        $antwort = Read-Host "Neue Fassung da ($(Bau-Text $bau)). Die App läuft noch; jetzt schließen und aktualisieren? (j/n)"
        if ($antwort -notmatch '^[jJyY]') { return $false }
        $laeuft | ForEach-Object { $_.CloseMainWindow() | Out-Null }
        Start-Sleep -Seconds 3
        Get-Process -Name $Prozess -ErrorAction SilentlyContinue | Stop-Process -Force
    }
    Write-Host "Lade die neueste Entwicklung: $(Bau-Text $bau) (etwa 70 MB) …"
    $teil = Join-Path $Ziel 'download'
    if (Test-Path -LiteralPath $teil) { Remove-Item -LiteralPath $teil -Recurse -Force }
    & gh run download $bau.Id -R $Repo -n $Artefakt -D $teil
    if ($LASTEXITCODE -ne 0) {
        Abbrechen "Der Bau $($bau.Id) ließ sich nicht laden. Bitte die Internetverbindung prüfen und noch einmal starten."
    }
    $setup = Get-ChildItem -LiteralPath $teil -Recurse -Filter 'Sentimental-Windows.exe' | Select-Object -First 1
    if (-not $setup) { Abbrechen "Im Bau $($bau.Id) fehlt das Installationsprogramm." }
    Write-Host 'Installiere für dein Benutzerkonto …'
    # /NS: keine eigene Verknüpfung auf dem Desktop und im Startmenü; gestartet wird über dieses Skript.
    $p = Start-Process -FilePath $setup.FullName -ArgumentList '/S', '/NS' -Wait -PassThru
    Remove-Item -LiteralPath $teil -Recurse -Force -ErrorAction SilentlyContinue
    if ($p.ExitCode -ne 0) { Abbrechen "Die Installation ist gescheitert (Rückgabewert $($p.ExitCode))." }
    $exe = Exe-Finden
    if ($exe) { Direkte-Verknuepfungen-Entfernen @($exe) }
    Set-Content -LiteralPath $StandDatei -Value "$($bau.Id)`t$(Bau-Text $bau)" -Encoding UTF8
    $true
}

function Aktualisieren-Und-Starten([bool]$Auffrischen) {
    if (-not (Gh-Da)) { Pfad-Auffrischen }
    $bau = $null
    if (Gh-Da) { $bau = Neuester-Bau }
    if ($bau -and $Auffrischen -and (Skript-Auffrischen $bau)) {
        & (Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe') -NoProfile -ExecutionPolicy Bypass -File $Skript -Aufgefrischt
        exit $LASTEXITCODE
    }
    $stand = if (Test-Path -LiteralPath $StandDatei) { (Get-Content -LiteralPath $StandDatei -Encoding UTF8 -TotalCount 1) -split "`t" } else { @() }
    $exe = Exe-Finden
    if (-not $bau) {
        if ($exe) {
            $welche = if ($stand.Count -ge 2) { $stand[1] } else { 'unbekannt' }
            Write-Host "Keine Verbindung zu GitHub. Starte die zuletzt installierte Fassung ($welche)." -ForegroundColor Yellow
            Start-Sleep -Seconds 2
            Start-Process -FilePath $exe
            return
        }
        if (-not (Gh-Da)) { Abbrechen "Die GitHub CLI (gh) fehlt. Einmal `„$Skript -Einrichten`“ ausführen." }
        if (-not (Zugang-Da)) { Abbrechen "Keine Verbindung zu GitHub oder nicht angemeldet. Bitte die Internetverbindung prüfen; zum Anmelden einmal `„$Skript -Einrichten`“ ausführen." }
        Abbrechen 'Es gibt noch keinen erfolgreichen Bau. Er entsteht im Arbeitsablauf „Bauen“ auf GitHub.'
    }
    $neu = -not $exe -or $stand.Count -lt 1 -or $stand[0] -ne $bau.Id
    if ($neu -and -not (Bau-Vorhanden $bau)) {
        $gestartet = Neu-Bauen
        if ($exe) {
            $dazu = if ($gestartet) { 'GitHub baut sie gerade neu; in etwa einer Stunde lädt die Verknüpfung sie.' } else { 'Sie lässt sich gerade nicht neu bauen.' }
            Write-Host "Die neueste Fassung ist auf GitHub abgelaufen. $dazu Starte die installierte Fassung." -ForegroundColor Yellow
            Start-Sleep -Seconds 3
            Start-Process -FilePath $exe
            return
        }
        if (-not $gestartet) { Abbrechen 'Die Installationspakete sind auf GitHub abgelaufen und ließen sich nicht neu bauen (das geht nur mit Schreibrecht). Auf GitHub unter „Actions“ den Ablauf „Bauen“ starten, dann dieses Skript erneut.' }
        Write-Host 'Die Installationspakete sind auf GitHub abgelaufen (nach 14 Tagen). GitHub baut die App jetzt aus dem Quelltext neu; das dauert 30 bis 60 Minuten.'
        Write-Host 'Lass dieses Fenster offen, dann geht es von selbst weiter, oder starte das Skript später noch einmal.'
        $bau = Auf-Bau-Warten $bau
        Write-Host ''
    }
    if ($neu) {
        if (-not (Bau-Installieren $bau)) {
            Write-Host 'Nicht aktualisiert; die laufende App bleibt offen.'
            Start-Sleep -Seconds 2
            return
        }
        $exe = Exe-Finden
        if (-not $exe) { Abbrechen 'Die App ist installiert, aber nicht auffindbar.' }
    }
    Write-Host "Starte $(Bau-Text $bau)."
    Start-Process -FilePath $exe
}

function Einrichten {
    Direkte-Verknuepfungen-Entfernen @("*\$Produkt\$Prozess.exe")
    Gh-Installieren
    Anmelden
    New-Item -ItemType Directory -Force -Path $Ziel | Out-Null
    if ($PSCommandPath -and ($PSCommandPath -ne $Skript)) { Copy-Item -LiteralPath $PSCommandPath -Destination $Skript -Force }
    Unblock-File -LiteralPath $Skript -ErrorAction SilentlyContinue
    Aktualisieren-Und-Starten $false
    $exe = Exe-Finden
    $shell = New-Object -ComObject WScript.Shell
    $lnk = $shell.CreateShortcut((Verknuepfung-Pfad))
    $lnk.TargetPath = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $lnk.Arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$Skript`""
    $lnk.WorkingDirectory = $Ziel
    if ($exe) { $lnk.IconLocation = "$exe,0" }
    $lnk.Description = 'Holt den neuesten Entwicklungsstand von GitHub und startet ihn'
    $lnk.Save()
    Write-Host "Verknüpfung angelegt: $(Verknuepfung-Pfad)" -ForegroundColor Green
    Start-Sleep -Seconds 3
}

function Entfernen-Alles {
    Remove-Item -LiteralPath (Verknuepfung-Pfad) -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $Ziel -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host 'Verknüpfung und Skript entfernt. Die App selbst entfernst du in den Windows-Einstellungen unter „Apps“; Projekte und Modelle bleiben dabei erhalten.'
}

if ($Entfernen) {
    Entfernen-Alles
} elseif ($Einrichten -or -not $PSCommandPath -or ($PSCommandPath -ne $Skript)) {
    Einrichten
} else {
    Aktualisieren-Und-Starten (-not $Aufgefrischt)
}

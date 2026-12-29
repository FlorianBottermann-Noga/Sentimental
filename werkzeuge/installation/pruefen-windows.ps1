# Prueft den Installationsbefehl unter Windows (CI, Windows PowerShell 5.1). Ohne Umlaute, weil
# diese Datei ohne BOM gespeichert ist.
$ErrorActionPreference = 'Stop'
$adresse = 'http://127.0.0.1:8123'
$schluessel = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sentimental'
function Fehler([string]$t) { Write-Host "FEHLER: $t"; exit 1 }
function Befehl([string]$quelle) {
    $env:SENTIMENTAL_QUELLE = "$adresse/$quelle"
    (Invoke-RestMethod "$adresse/installieren.ps1" | Invoke-Expression) 6>&1 | Out-String
}

Write-Host "PowerShell $($PSVersionTable.PSVersion)"
Write-Host '== Falsche Pruefsumme: nichts installieren'
$aus = Befehl 'kaputt'; Write-Host $aus
if ($aus -notmatch ('Pr' + [char]0xFC + 'fsumme stimmt nicht')) { Fehler 'keine Meldung zur Pruefsumme (oder Umlaute falsch)' }
if (Test-Path $schluessel) { Fehler 'trotz falscher Pruefsumme installiert' }

Write-Host '== Installieren'
$aus = Befehl 'download'; Write-Host $aus
if ($aus -notmatch 'Fertig\. Sentimental \d') { Fehler 'nicht fertig' }
$exe = Join-Path ((Get-ItemProperty $schluessel).InstallLocation.Trim('"')) 'sentimental.exe'
if (-not (Test-Path $exe)) { Fehler "$exe fehlt" }

Write-Host '== Startet die App?'
$app = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 12
if ($app.HasExited) { Fehler "die App hat sich beendet (Code $($app.ExitCode))" }

Write-Host '== Bei laufender App: nur ein Hinweis'
$aus = Befehl 'download'; Write-Host $aus
if ($aus -notmatch 'gerade\. Schlie') { Fehler 'kein Hinweis auf die laufende App' }
Stop-Process -Id $app.Id
$app.WaitForExit()

Write-Host '== Noch einmal, diesmal aus einer gespeicherten Datei'
$datei = Join-Path $env:TEMP 'installieren-test.ps1'
Invoke-WebRequest -UseBasicParsing "$adresse/installieren.ps1" -OutFile $datei
$env:SENTIMENTAL_QUELLE = "$adresse/download"
$aus = powershell -NoProfile -ExecutionPolicy Bypass -File $datei | Out-String; Write-Host $aus
if ($aus -notmatch 'Fertig\. Sentimental \d') { Fehler 'aus der Datei nicht fertig' }
if (Get-ChildItem $env:TEMP -Directory -Filter 'sentimental-*') { Fehler 'Reste im Ordner fuer Temporaeres' }

Write-Host '== Entfernen'
Start-Process -FilePath (Join-Path (Split-Path $exe) 'uninstall.exe') -ArgumentList '/S' -Wait
for ($i = 0; $i -lt 20 -and (Test-Path $exe); $i++) { Start-Sleep -Seconds 1 }
if (Test-Path $exe) { Fehler 'nach dem Entfernen noch da' }
Write-Host 'In Ordnung'

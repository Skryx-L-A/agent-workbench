# dienstteil-einrichten.ps1 -- richtet in der Windows-VM den Dienstteil des Modellwegs ein (Vertrag 8, Abschnitt 17a.10, Punkt 3,
# Festlegung 4): den Dienst wb-modellweg mit `modellweg.exe --dienstteil` unter dem virtuellen Dienstkonto NT SERVICE\wb-modellweg.
#
# Aufruf als Administrator:
#   powershell -NoProfile -ExecutionPolicy Bypass -File dienstteil-einrichten.ps1 -Programm C:\...\modellweg.exe [-HalterLeseAce] [-Starten]
#   powershell -NoProfile -ExecutionPolicy Bypass -File dienstteil-einrichten.ps1 -Entfernen
#
# Was das Skript setzt, jeweils mit eigenem Aufruf und Pruefung des Exit-Codes:
#   1. sc.exe create: eigener Prozess, Start automatisch, Fehlerbehandlung normal, Abhaengigkeit wb-halter, Konto NT SERVICE\wb-modellweg
#      ohne Kennwort, Befehlszeile "<Programm>" --dienstteil.
#   2. sc.exe sidtype unrestricted: die Dienst-SID S-1-5-80-... steht im Token (Rolle bruecke beim Halter, Besitzer der Pipe).
#   3. sc.exe privs: RequiredPrivileges nur SeChangeNotifyPrivilege.
#   4. sc.exe failure und failureflag 0: Neustart nur nach einem Absturz, nach 5 s, hoechstens dreimal, Zaehler nach 86400 s zurueck.
#   5. Die Ereignisquelle wb-modellweg im Protokoll Application (TypesSupported 7, EventMessageFile wie im Paket).
#   6. LocalDumps\modellweg.exe mit DumpCount 0 (REG_DWORD); ohne ihn endet jeder Start mit Exit 5 (mw.kernabbild).
#   7. Nur mit -HalterLeseAce (Vorgabe aus): eine Lese-ACE fuer NT SERVICE\wb-modellweg auf halter.json, als eigener icacls-Aufruf
#      (nie zusammen mit /setowner: das ergab in der VM rc 87). Der Halter startet mit dieser zweiten ACE erst, wenn er halter.json
#      mit der Leserliste prueft (winsys::verwaltet_oeffnen_leser, Zug H1 des Halters); vorher lehnt seine Pruefung mit einem
#      Leser die Datei ab. Ohne den Schalter meldet der Dienstteil beim Lesen von halter.json den Fehler nach 17a.10 (Exit 78,
#      mw.halter_konfig); das ist so erwartet.
# Es legt kein Konto an, setzt kein Token und keinen Platzhalter. Die ACE des Dienstkontos auf dem Protokollordner einer Sitzung setzt der
# Starter je Sitzung (17a.9, Frage 3), nicht dieses Skript.
param(
    [string]$Programm,
    [switch]$HalterLeseAce,
    [switch]$Starten,
    [switch]$Entfernen
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$Dienst = 'wb-modellweg'
$Konto = 'NT SERVICE\wb-modellweg'
$Halter = 'wb-halter'
$Quelle = "HKLM:\SYSTEM\CurrentControlSet\Services\EventLog\Application\$Dienst"
$Meldungsdatei = '%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\EventLogMessages.dll'
$Dumps = 'HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\modellweg.exe'

function Abbruch([string]$Text, [int]$Code = 1) {
    [Console]::Error.WriteLine("dienstteil-einrichten: $Text")
    exit $Code
}

function Sc([string[]]$Argumente) {
    $aus = & sc.exe @Argumente 2>&1
    $rc = $LASTEXITCODE
    Write-Output ("sc.exe {0}: rc {1}" -f ($Argumente -join ' '), $rc)
    if ($rc -ne 0) {
        Write-Output $aus
        Abbruch "sc.exe $($Argumente[0]) scheiterte mit rc $rc" 2
    }
}

$ich = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $ich.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Abbruch 'nur als Administrator'
}

$da = Get-Service -Name $Dienst -ErrorAction SilentlyContinue
if ($Entfernen) {
    if ($da) {
        if ($da.Status -ne 'Stopped') {
            & sc.exe stop $Dienst | Out-Null
            (Get-Service -Name $Dienst).WaitForStatus('Stopped', [TimeSpan]::FromSeconds(30))
        }
        Sc @('delete', $Dienst)
    }
    Remove-Item -Path $Quelle -Recurse -ErrorAction SilentlyContinue
    Write-Output 'entfernt (LocalDumps\modellweg.exe und die ACE auf halter.json bleiben; beide gelten auch ohne den Dienst)'
    exit 0
}

if (-not $Programm) { Abbruch 'fehlt: -Programm <Pfad zu modellweg.exe>' }
$Programm = (Resolve-Path -LiteralPath $Programm).Path
if (-not (Test-Path -LiteralPath $Programm -PathType Leaf)) { Abbruch "keine Datei: $Programm" }
if ((Split-Path -Leaf $Programm) -ne 'modellweg.exe') { Abbruch 'das Programm muss modellweg.exe heissen (LocalDumps\modellweg.exe)' }
if (-not (Get-Service -Name $Halter -ErrorAction SilentlyContinue)) { Abbruch "Dienst $Halter fehlt; er ist die Abhaengigkeit" }
if ($da) { Abbruch "Dienst $Dienst besteht schon; erst mit -Entfernen entfernen" }

# 1. der Dienst
Sc @('create', $Dienst, 'type=', 'own', 'start=', 'auto', 'error=', 'normal', 'binPath=', "`"$Programm`" --dienstteil",
     'depend=', $Halter, 'obj=', $Konto, 'DisplayName=', $Dienst)
# 2. die Dienst-SID im Token
Sc @('sidtype', $Dienst, 'unrestricted')
# 3. die Rechte
Sc @('privs', $Dienst, 'SeChangeNotifyPrivilege')
# 4. Neustart nur nach einem Absturz
Sc @('failure', $Dienst, 'reset=', '86400', 'actions=', 'restart/5000/restart/5000/restart/5000')
Sc @('failureflag', $Dienst, '0')

# 5. die Ereignisquelle
New-Item -Path $Quelle -Force | Out-Null
New-ItemProperty -Path $Quelle -Name 'TypesSupported' -PropertyType DWord -Value 7 -Force | Out-Null
New-ItemProperty -Path $Quelle -Name 'EventMessageFile' -PropertyType ExpandString -Value $Meldungsdatei -Force | Out-Null
Write-Output "Ereignisquelle $Dienst: gesetzt"

# 6. LocalDumps\modellweg.exe
New-Item -Path $Dumps -Force | Out-Null
New-ItemProperty -Path $Dumps -Name 'DumpCount' -PropertyType DWord -Value 0 -Force | Out-Null
$wert = (Get-ItemProperty -Path $Dumps -Name 'DumpCount').DumpCount
if ($wert -ne 0) { Abbruch "DumpCount ist $wert, nicht 0" }
Write-Output 'LocalDumps\modellweg.exe: DumpCount 0'

# 7. die Lese-ACE auf halter.json, eigener Aufruf, nur mit -HalterLeseAce
if ($HalterLeseAce) {
    $programmdaten = [Environment]::GetFolderPath('CommonApplicationData')
    $halterJson = Join-Path $programmdaten 'agent-workbench\halter\halter.json'
    if (-not (Test-Path -LiteralPath $halterJson -PathType Leaf)) { Abbruch "halter.json fehlt: $halterJson (erst den Halter einrichten)" }
    $aus = & icacls.exe $halterJson /grant "${Konto}:(R)" 2>&1
    $rc = $LASTEXITCODE
    Write-Output "icacls /grant ${Konto}:(R): rc $rc"
    if ($rc -ne 0) { Write-Output $aus; Abbruch "icacls scheiterte mit rc $rc" 2 }
} else {
    Write-Output 'Lese-ACE auf halter.json: nicht gesetzt (ohne -HalterLeseAce); der Dienstteil endet beim Start mit Exit 78'
}

if ($Starten) {
    Sc @('start', $Dienst)
    (Get-Service -Name $Dienst).WaitForStatus('Running', [TimeSpan]::FromSeconds(30))
    Write-Output "Dienst $Dienst: laeuft"
}
Write-Output 'eingerichtet'

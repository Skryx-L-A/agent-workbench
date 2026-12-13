# dll-attrappen.ps1 -Attrappe <attrappe.dll> -Aus <ordner> [-Inst <ordner>] [-Marke <wort>] [-Waehrend <skript.ps1>] [-ProgrammFrist <s>]
# dll-attrappen.ps1 -Selbstprobe
# The attrappe block of the contract windows-einschluss (addendum "DLL-Suche im Dienstweg", point 7): no shipped program and no
# service loads a library from the folder of a program. Run as administrator or SYSTEM in a throwaway clone, on the installed
# MSI of the delivery. LIESMICH.md in this folder names the call and the expected result.
#
# Course:
#   1. The programs: every .exe below -Inst; their folders are the program folders. The services: every service whose path
#      lies below -Inst; those that run now must run again.
#   2. The names: every library a program imports (import table and delayed imports), with the imports of these libraries from
#      System32, transitively, and every module of the running services. Never a KnownDLL, an API set or ntdll.dll.
#   3. The services stop, a copy of -Attrappe lies under each name in each program folder where no file of that name lies, the
#      marks are emptied, the services start, every program runs once ("--attrappe-probe", at most -ProgrammFrist seconds),
#      and -Waehrend runs (with -Aus and -Inst) while the attrappes lie there.
#   4. Measured: the marks (one file per loaded attrappe: <dll>__<exe>__<pid>.txt), the loader aborts, the modules of every
#      service outside System32 and WinSxS, the state of every service. Then the services stop, the attrappes go, the services
#      start again.
#   A loader abort is an exit code 0xC0000135, 0xC0000139, 0xC000007B or 0xC0000142 of a program run or of an "rc=" in a line
#   W|<name>|... of -Waehrend. The loader resolves a static import from the program folder before DllMain runs, so such a load
#   leaves no mark; it counts as a hit like a mark (marken_je_exe <exe>|<n>|lader=0x...). Before each program run a line names
#   the time and the attrappes in its folder; a program still alive at -ProgrammFrist names its modules outside System32.
#   -Selbstprobe checks the reading of loader aborts on fixed cases and touches nothing (exit 0: right, 1: wrong).
# Lines ATTR|<marke>|<teil>|<schluessel>|<wert> in <Aus>\dll-attrappen-<marke>.txt. Exit code 0: green (0 marks, 0 loader
# aborts, 0 foreign modules, every service that ran before runs during and after the block, no attrappe left); 1: red.
param(
    [string]$Attrappe = "",
    [string]$Aus = "",
    [string]$Inst = "C:\Program Files\agent-workbench",
    [string]$Marke = "lauf",
    [string]$Waehrend = "",
    [int]$ProgrammFrist = 10,
    [switch]$Selbstprobe
)
$ErrorActionPreference = "Continue"
# exit codes of the loader (NTSTATUS as a signed Int32): a dll not found, an entry point not found, a bad image, a failed init
$Ladercodes = @{ "-1073741515" = "0xC0000135"; "-1073741511" = "0xC0000139"; "-1073741701" = "0xC000007B"; "-1073741502" = "0xC0000142" }
# The loader abort of an exit code as 0x..., or "" for any other exit code ("frist", "?", a normal code).
function Ladeabbruch([string]$rc) {
    if ($Ladercodes.ContainsKey($rc)) { return $Ladercodes[$rc] } else { return "" }
}
# The loader abort of a line W|<name>|...|rc=<code>|... of -Waehrend as @(<name>, 0x...), or $null.
function WaehrendAbbruch([string]$zeile) {
    if ($zeile -match '^W\|([^|]+)\|(?:.*\|)?rc=(-?\d+)(?:\||$)') {
        $code = Ladeabbruch $Matches[2]
        if ($code) { return @($Matches[1], $code) }
    }
    return $null
}
if ($Selbstprobe) {
    $falsch = 0
    $faelle = @(
        @("rc", "-1073741511", "0xC0000139"), @("rc", "-1073741515", "0xC0000135"), @("rc", "-1073741701", "0xC000007B"),
        @("rc", "-1073741502", "0xC0000142"), @("rc", "64", ""), @("rc", "0", ""), @("rc", "frist", ""), @("rc", "?", ""),
        @("rc", "-1073741510", ""),
        @("zeile", "W|fenster|rc=-1073741511|lebt_nach_60s=False", "fenster=0xC0000139"),
        @("zeile", "W|fenster|rc=frist|lebt_nach_60s=True", ""), @("zeile", "W|frage|peer|rc=0", ""),
        @("zeile", "W|frage|peer|keine_datei", ""), @("zeile", "W|fenster|rc=-10737415110|x", ""),
        @("zeile", "X|fenster|rc=-1073741511", "")
    )
    foreach ($f in $faelle) {
        if ($f[0] -eq "rc") { $ist = Ladeabbruch $f[1] } else { $w = WaehrendAbbruch $f[1]; $ist = if ($w) { $w[0] + "=" + $w[1] } else { "" } }
        $ok = $ist -eq $f[2]
        if (-not $ok) { $falsch++ }
        "SELBST|{0}|{1}|soll={2}|ist={3}|{4}" -f $f[0], $f[1], $f[2], $ist, $(if ($ok) { "ok" } else { "falsch" })
    }
    "SELBST|urteil|{0} von {1} falsch" -f $falsch, $faelle.Count
    if ($falsch -eq 0) { exit 0 } else { exit 1 }
}
if (-not $Attrappe -or -not $Aus) { "dll-attrappen.ps1: -Attrappe und -Aus fehlen"; exit 2 }
New-Item -ItemType Directory -Force -Path $Aus | Out-Null
$Abbrueche = @{}
$Protokoll = Join-Path $Aus ("dll-attrappen-{0}.txt" -f $Marke)
Set-Content -Path $Protokoll -Value "" -Encoding UTF8
function Z([string]$teil, [string]$schluessel, [string]$wert) {
    Add-Content -Path $Protokoll -Encoding UTF8 -Value ("ATTR|{0}|{1}|{2}|{3}" -f $Marke, $teil, $schluessel, $wert)
}

# The libraries a PE file imports (import table, directory 1) or imports delayed (directory 13), in lower case; empty for a file
# that is no PE file.
function Importe([string]$datei) {
    $roh = $null
    try { $roh = [IO.File]::ReadAllBytes($datei) } catch { return @() }
    if ($roh.Length -lt 64 -or $roh[0] -ne 0x4D -or $roh[1] -ne 0x5A) { return @() }
    $kopf = [BitConverter]::ToInt32($roh, 0x3C)
    if ($kopf -lt 0 -or ($kopf + 24) -gt $roh.Length -or [BitConverter]::ToUInt32($roh, $kopf) -ne 0x4550) { return @() }
    $abschnittzahl = [BitConverter]::ToUInt16($roh, $kopf + 6)
    $optlaenge = [BitConverter]::ToUInt16($roh, $kopf + 20)
    $opt = $kopf + 24
    $magie = [BitConverter]::ToUInt16($roh, $opt)
    if ($magie -eq 0x20B) {
        $bildbasis = [BitConverter]::ToUInt64($roh, $opt + 24); $verzeichnis = $opt + 112; $eintraege = [BitConverter]::ToUInt32($roh, $opt + 108)
    } elseif ($magie -eq 0x10B) {
        $bildbasis = [uint64][BitConverter]::ToUInt32($roh, $opt + 28); $verzeichnis = $opt + 96; $eintraege = [BitConverter]::ToUInt32($roh, $opt + 92)
    } else { return @() }
    $tabelle = $opt + $optlaenge
    $teile = @()
    for ($i = 0; $i -lt $abschnittzahl; $i++) {
        $at = $tabelle + 40 * $i
        if (($at + 40) -gt $roh.Length) { break }
        $vgroesse = [BitConverter]::ToUInt32($roh, $at + 8); $vadresse = [BitConverter]::ToUInt32($roh, $at + 12)
        $rgroesse = [BitConverter]::ToUInt32($roh, $at + 16); $rzeiger = [BitConverter]::ToUInt32($roh, $at + 20)
        $teile += , @([uint64]$vadresse, [uint64][Math]::Max($vgroesse, $rgroesse), [uint64]$rzeiger)
    }
    $stelle = {
        param([uint64]$rva)
        foreach ($t in $teile) { if ($rva -ge $t[0] -and $rva -lt ($t[0] + $t[1])) { return [int64]($rva - $t[0] + $t[2]) } }
        return [int64]-1
    }
    $wort = {
        param([uint64]$rva)
        $von = & $stelle $rva
        if ($von -lt 0 -or $von -ge $roh.Length) { return $null }
        $bis = $von
        while ($bis -lt $roh.Length -and $roh[$bis] -ne 0) { $bis++ }
        return [Text.Encoding]::ASCII.GetString($roh, [int]$von, [int]($bis - $von)).ToLowerInvariant()
    }
    $gefunden = [System.Collections.Generic.List[string]]::new()
    if ($eintraege -gt 1) {
        $rva = [BitConverter]::ToUInt32($roh, $verzeichnis + 8)
        if ($rva -ne 0) {
            $pos = & $stelle $rva
            while ($pos -ge 0 -and ($pos + 20) -le $roh.Length) {
                $namerva = [BitConverter]::ToUInt32($roh, [int]$pos + 12)
                if ($namerva -eq 0) { break }
                $w = & $wort $namerva
                if ($w) { $gefunden.Add($w) }
                $pos += 20
            }
        }
    }
    if ($eintraege -gt 13) {
        $rva = [BitConverter]::ToUInt32($roh, $verzeichnis + 104)
        if ($rva -ne 0) {
            $pos = & $stelle $rva
            while ($pos -ge 0 -and ($pos + 32) -le $roh.Length) {
                $namerva = [uint64][BitConverter]::ToUInt32($roh, [int]$pos + 4)
                if ($namerva -eq 0) { break }
                if ((([BitConverter]::ToUInt32($roh, [int]$pos)) -band 1) -eq 0) {
                    if ($namerva -ge $bildbasis) { $namerva = $namerva - $bildbasis } else { $namerva = 0 }
                }
                if ($namerva -ne 0) {
                    $w = & $wort $namerva
                    if ($w) { $gefunden.Add($w) }
                }
                $pos += 32
            }
        }
    }
    return , $gefunden.ToArray()
}

$System32 = [Environment]::SystemDirectory
$Bekannte = @()
try {
    $Bekannte = @((Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\KnownDLLs").PSObject.Properties |
            Where-Object { $_.Name -notlike "PS*" } | ForEach-Object { "$($_.Value)".ToLowerInvariant() })
} catch {}
Z "satz" "knowndlls" ($Bekannte -join ",")
function Ausgenommen([string]$name) {
    return ($name -like "api-ms-win-*" -or $name -like "ext-ms-win-*" -or $name -eq "ntdll.dll" -or $Bekannte -contains $name)
}
$Markenordner = @("C:\ProgramData\wb-dll-marke", "C:\Windows\Temp\wb-dll-marke")

$Programme = @(Get-ChildItem -LiteralPath $Inst -Recurse -File -Filter *.exe -ErrorAction SilentlyContinue | Sort-Object FullName)
$Programmordner = @($Programme | ForEach-Object { $_.DirectoryName } | Sort-Object -Unique)
Z "satz" "programme" ("{0}: {1}" -f $Programme.Count, (($Programme | ForEach-Object { $_.FullName.Substring($Inst.Length + 1) }) -join ","))
$Dienste = @(Get-CimInstance Win32_Service | Where-Object { $_.PathName -and $_.PathName.IndexOf($Inst, [StringComparison]::OrdinalIgnoreCase) -ge 0 } |
        ForEach-Object { $_.Name } | Sort-Object)
$Liefen = @($Dienste | Where-Object { (Get-Service -Name $_).Status -eq "Running" })
Z "grund" "dienste" ("{0}; laufen: {1}" -f ($Dienste -join ","), ($Liefen -join ","))

function Dienstpid([string]$name) {
    $s = Get-CimInstance Win32_Service -Filter "Name='$name'" -ErrorAction SilentlyContinue
    if ($s) { return [int]$s.ProcessId } else { return 0 }
}
# The modules of the process of the service; a module outside System32 and WinSxS that is no program of -Inst counts as foreign.
function Module([string]$teil, [string]$name) {
    $p = Dienstpid $name
    if ($p -le 0) { Z $teil "$name.pid" "0"; return @() }
    $liste = @()
    try { $liste = @((Get-Process -Id $p -ErrorAction Stop).Modules | ForEach-Object { $_.FileName }) } catch { Z $teil "$name.module_fehler" $_.Exception.Message }
    $fremde = @($liste | Where-Object { $_ -and -not ($_.StartsWith($System32, [StringComparison]::OrdinalIgnoreCase) -or $_ -like "*\WinSxS\*") -and
            -not ($_.StartsWith($Inst, [StringComparison]::OrdinalIgnoreCase) -and $_.EndsWith(".exe", [StringComparison]::OrdinalIgnoreCase)) })
    Z $teil "$name.module" "$($liste.Count)"
    Z $teil "$name.fremd" "$($fremde.Count)"
    foreach ($f in $fremde) { Z $teil "$name.fremd_pfad" $f }
    return $liste
}
function Stoppen() {
    foreach ($d in $Dienste) { Stop-Service -Name $d -Force -ErrorAction SilentlyContinue }
    $frist = (Get-Date).AddSeconds(60)
    while ((Get-Date) -lt $frist -and @($Dienste | Where-Object { (Get-Service -Name $_).Status -ne "Stopped" }).Count -gt 0) { Start-Sleep -Milliseconds 500 }
}
function Starten([string]$teil) {
    foreach ($d in $Liefen) { Start-Service -Name $d -ErrorAction SilentlyContinue }
    $frist = (Get-Date).AddSeconds(60)
    while ((Get-Date) -lt $frist -and @($Liefen | Where-Object { (Get-Service -Name $_).Status -ne "Running" }).Count -gt 0) { Start-Sleep -Milliseconds 500 }
    foreach ($d in $Dienste) {
        $q = (& sc.exe queryex $d) -join " "
        $w32 = if ($q -match "WIN32_EXIT_CODE\s*:\s*(\d+)") { $Matches[1] } else { "?" }
        $spez = if ($q -match "SERVICE_EXIT_CODE\s*:\s*(\d+)") { $Matches[1] } else { "?" }
        Z $teil "$d.status" ("{0} win32={1} dienst={2}" -f (Get-Service -Name $d).Status, $w32, $spez)
    }
    return @($Liefen | Where-Object { (Get-Service -Name $_).Status -eq "Running" }).Count
}

# 2. the names
$Namen = [System.Collections.Generic.SortedSet[string]]::new()
$Schlange = [System.Collections.Generic.Queue[string]]::new()
foreach ($p in $Programme) { foreach ($n in (Importe $p.FullName)) { $Schlange.Enqueue($n) } }
foreach ($d in $Liefen) { foreach ($m in (Module "grund" $d)) { $Schlange.Enqueue([IO.Path]::GetFileName($m).ToLowerInvariant()) } }
while ($Schlange.Count -gt 0) {
    $n = $Schlange.Dequeue()
    if (-not $n.EndsWith(".dll") -or (Ausgenommen $n) -or $Namen.Contains($n)) { continue }
    $null = $Namen.Add($n)
    $quelle = Join-Path $System32 $n
    if (Test-Path -LiteralPath $quelle) { foreach ($x in (Importe $quelle)) { $Schlange.Enqueue($x) } }
}
Z "satz" "namen" ("{0}: {1}" -f $Namen.Count, ($Namen -join ","))

# 3. the attrappes
Stoppen
$Gelegt = [System.Collections.Generic.List[string]]::new()
foreach ($o in $Programmordner) {
    foreach ($n in $Namen) {
        $ziel = Join-Path $o $n
        if (-not (Test-Path -LiteralPath $ziel)) { Copy-Item -LiteralPath $Attrappe -Destination $ziel; $Gelegt.Add($ziel) }
    }
}
Z "lauf" "attrappen" ("{0} in {1} Ordnern" -f $Gelegt.Count, $Programmordner.Count)
foreach ($m in $Markenordner) {
    Remove-Item -Recurse -Force -LiteralPath $m -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $m | Out-Null
    & icacls.exe $m /grant "*S-1-1-0:(OI)(CI)M" "*S-1-5-33:(OI)(CI)M" "*S-1-5-6:(OI)(CI)M" | Out-Null
}
$LaufenWaehrend = Starten "lauf"
Start-Sleep -Seconds 5
foreach ($p in $Programme) {
    $rel = $p.FullName.Substring($Inst.Length + 1)
    $ausgabe = Join-Path $Aus ("programm-{0}-{1}.out.txt" -f $Marke, $p.BaseName)
    $fehlerausgabe = Join-Path $Aus ("programm-{0}-{1}.err.txt" -f $Marke, $p.BaseName)
    $rc = "?"
    $hier = @($Gelegt | Where-Object { [IO.Path]::GetDirectoryName($_) -eq $p.DirectoryName } | ForEach-Object { [IO.Path]::GetFileName($_) })
    # Importe returns its array as one object; the parentheses unroll it before the filter
    $direkt = @((Importe $p.FullName) | Where-Object { $hier -contains $_ })
    Z "vor_start" $rel ("{0}|attrappen_im_ordner={1}|direkte_importe_als_attrappe={2}" -f (Get-Date -Format "HH:mm:ss.fff"), $hier.Count, ($direkt -join ","))
    try {
        $proz = Start-Process -FilePath $p.FullName -ArgumentList "--attrappe-probe" -PassThru -NoNewWindow -WorkingDirectory $Aus `
            -RedirectStandardOutput $ausgabe -RedirectStandardError $fehlerausgabe
        $null = $proz.Handle
        if ($proz.WaitForExit($ProgrammFrist * 1000)) { $rc = "$($proz.ExitCode)" } else {
            try {
                foreach ($m in @($proz.Modules | ForEach-Object { $_.FileName } | Where-Object { $_ -and -not ($_.StartsWith($System32, [StringComparison]::OrdinalIgnoreCase) -or $_ -like "*\WinSxS\*") })) {
                    Z "frist_modul" $rel $m
                }
            } catch { Z "frist_modul" $rel ("fehler " + $_.Exception.Message) }
            try { $proz.Kill() } catch {}
            $rc = "frist"
        }
    } catch { $rc = "startfehler " + $_.Exception.Message }
    Z "programm" $rel "rc=$rc"
    $code = Ladeabbruch $rc
    if ($code) { $Abbrueche[$p.Name] = $code }
}
if ($Waehrend) {
    $zeilen = & powershell -NoProfile -ExecutionPolicy Bypass -File $Waehrend -Aus $Aus -Inst $Inst 2>&1
    $waehrendRc = $LASTEXITCODE
    foreach ($z in $zeilen) {
        Z "waehrend" "zeile" "$z"
        $w = WaehrendAbbruch "$z"
        if ($w) { $Abbrueche["waehrend:" + $w[0]] = $w[1]; Z "waehrend" "lader" ("{0}={1}" -f $w[0], $w[1]) }
    }
    Z "waehrend" "rc" "$waehrendRc"
}

# 4. measured
foreach ($d in $Liefen) { $null = Module "lauf" $d }
$Fremd = @(Get-Content -Path $Protokoll | Where-Object { $_ -like "ATTR|$Marke|lauf|*.fremd_pfad|*" }).Count
$Laufen = @($Liefen | Where-Object { (Get-Service -Name $_).Status -eq "Running" }).Count
$Gesetzt = @($Markenordner | ForEach-Object { Get-ChildItem -File -LiteralPath $_ -ErrorAction SilentlyContinue })
Z "lauf" "marken" "$($Gesetzt.Count)"
foreach ($x in $Gesetzt) { Z "lauf" "marke" ("{0}: {1}" -f $x.Name, ((Get-Content -LiteralPath $x.FullName -Raw) -replace "`r?`n", " | ")) }
foreach ($p in $Programme) {
    $je = @($Gesetzt | Where-Object { $_.Name -like ("*__{0}__*" -f $p.Name) })
    $lader = if ($Abbrueche.ContainsKey($p.Name)) { "|lader=" + $Abbrueche[$p.Name] } else { "" }
    Z "marken_je_exe" $p.Name ("{0}{1}{2}" -f $je.Count, $(if ($je.Count) { ": " + (($je | ForEach-Object { ($_.Name -split "__")[0] }) -join ",") } else { "" }), $lader)
}
Z "lauf" "lader" "$($Abbrueche.Count)"
Stoppen
foreach ($ziel in $Gelegt) { Remove-Item -Force -LiteralPath $ziel -ErrorAction SilentlyContinue }
$Uebrig = @($Gelegt | Where-Object { Test-Path -LiteralPath $_ }).Count
Z "lauf" "attrappen_weg" "$Uebrig uebrig"
$LaufenDanach = Starten "danach"
$Gruen = ($Gesetzt.Count -eq 0) -and ($Abbrueche.Count -eq 0) -and ($Fremd -eq 0) -and ($LaufenWaehrend -eq $Liefen.Count) -and ($Laufen -eq $Liefen.Count) -and
    ($LaufenDanach -eq $Liefen.Count) -and ($Uebrig -eq 0)
Z "urteil" "werte" ("marken={0} lader={7} fremd={1} laufen_waehrend={2}/{5} laufen_am_ende={3}/{5} laufen_danach={4}/{5} uebrig={6}" -f
    $Gesetzt.Count, $Fremd, $LaufenWaehrend, $Laufen, $LaufenDanach, $Liefen.Count, $Uebrig, $Abbrueche.Count)
Z "urteil" "block" $(if ($Gruen) { "gruen" } else { "rot" })
if ($Gruen) { exit 0 } else { exit 1 }

# Check and install program of a rollback bundle on Windows (contract rust/spec/paket, "Gemeinsam: Rueckweg beim Update", A76).
# Windows PowerShell 5.1, ASCII only. Run as administrator:
#   powershell -NoProfile -ExecutionPolicy Bypass -File rueckweg.ps1 [-NurPruefen]
# Order: rights, bundle sums, installed version, long-lived files (nothing changed: exit 12, 13, 14, 10, 11); with -NurPruefen
# exit 0 after a green check; stop the running services of the product (16 if one does not stop); check the files again (15 if
# red); msiexec /i (20 if it fails). After 15, 16 and 20 the stopped services start again; after a successful install too.
# Exit 0 only after a successful install or, with -NurPruefen, after a green check. Lines name paths and numbers, never contents.
param([switch]$NurPruefen)

$WbDateiMax = 1048576
$WbTiefeMax = 4

function Write-WbZeile([string]$Text) {
    [Console]::Error.WriteLine($Text)
}

function Test-WbAdmin {
    $id = [Security.Principal.WindowsIdentity]::GetCurrent()
    $p = New-Object Security.Principal.WindowsPrincipal($id)
    return $p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Get-WbWurzeln {
    return @(Join-Path $env:ProgramData 'agent-workbench')
}

function Get-WbProduktordner {
    return (Join-Path $env:ProgramFiles 'agent-workbench')
}

function Get-WbInstalliert {
    $m = Join-Path (Get-WbProduktordner) 'manifest.json'
    if (-not (Test-Path -LiteralPath $m -PathType Leaf)) { return $null }
    try {
        $o = [IO.File]::ReadAllText($m) | ConvertFrom-Json
    } catch {
        return $null
    }
    if ($o.version -is [string]) { return $o.version }
    return $null
}

function Get-WbDienste {
    # The running services whose program lies in the product folder, as the MSI of the installed version keeps them.
    $ordner = (Get-WbProduktordner).ToLowerInvariant() + '\'
    $liste = @()
    foreach ($d in @(Get-CimInstance -ClassName Win32_Service)) {
        if ($d.State -ne 'Running' -or -not $d.PathName) { continue }
        $pfad = $d.PathName.Trim().Trim('"').ToLowerInvariant()
        if ($pfad.StartsWith($ordner)) { $liste += $d.Name }
    }
    return ($liste | Sort-Object)
}

function Stop-WbDienst([string]$Name) {
    try {
        Stop-Service -Name $Name -Force -ErrorAction Stop
        return $true
    } catch {
        return $false
    }
}

function Start-WbDienst([string]$Name) {
    try {
        Start-Service -Name $Name -ErrorAction Stop
        return $true
    } catch {
        return $false
    }
}

function Invoke-WbEinspielen([string]$Msi, [string]$Log) {
    $p = Start-Process -FilePath 'msiexec.exe' -ArgumentList @('/i', ('"' + $Msi + '"'), '/qn', '/l*v', ('"' + $Log + '"')) -Wait -PassThru
    return [int]$p.ExitCode
}

function ConvertTo-WbTupel([string]$Text) {
    if ($Text -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') { return $null }
    return @([int64]$Matches[1], [int64]$Matches[2], [int64]$Matches[3])
}

function Test-WbKleiner([string]$A, [string]$B) {
    $x = ConvertTo-WbTupel $A
    $y = ConvertTo-WbTupel $B
    if ($null -eq $x -or $null -eq $y) { return $false }
    for ($i = 0; $i -lt 3; $i++) {
        if ($x[$i] -lt $y[$i]) { return $true }
        if ($x[$i] -gt $y[$i]) { return $false }
    }
    return $false
}

function Read-WbObjekt([string]$Pfad) {
    # Returns @(state, object): fehlt, gesperrt, unlesbar or ok; never follows a link (reparse point).
    try {
        $i = Get-Item -LiteralPath $Pfad -Force -ErrorAction Stop
    } catch [System.Management.Automation.ItemNotFoundException] {
        return @('fehlt', $null)
    } catch {
        return @('gesperrt', $null)
    }
    if ($i.PSIsContainer -or ($i.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return @('gesperrt', $null) }
    if ($i.Length -gt $WbDateiMax) { return @('unlesbar', $null) }
    try {
        $roh = [IO.File]::ReadAllBytes($Pfad)
    } catch {
        return @('gesperrt', $null)
    }
    try {
        $text = (New-Object Text.UTF8Encoding($false, $true)).GetString($roh)
        $o = $text | ConvertFrom-Json -ErrorAction Stop
    } catch {
        return @('unlesbar', $null)
    }
    if ($null -eq $o -or -not ($o -is [Management.Automation.PSCustomObject])) { return @('unlesbar', $null) }
    return @('ok', $o)
}

function Find-WbDateien([string]$Wurzel, [string]$Muster, [int]$Tiefe) {
    $treffer = @()
    try {
        $eintraege = @(Get-ChildItem -LiteralPath $Wurzel -Force -ErrorAction Stop | Sort-Object Name)
    } catch {
        return
    }
    foreach ($e in $eintraege) {
        $link = [bool]($e.Attributes -band [IO.FileAttributes]::ReparsePoint)
        if ($e.PSIsContainer -and -not $link) {
            if ($Tiefe -lt $WbTiefeMax) { $treffer += @(Find-WbDateien $e.FullName $Muster ($Tiefe + 1)) }
        } elseif ($e.Name -like $Muster) {
            $treffer += $e.FullName
        }
    }
    return $treffer
}

function Find-WbOrdner([string]$Wurzel, [string]$Name, [int]$Tiefe) {
    # Folders named Name below Wurzel (depth at most 4), without following a link (reparse point).
    $treffer = @()
    try {
        $eintraege = @(Get-ChildItem -LiteralPath $Wurzel -Force -Directory -ErrorAction Stop | Sort-Object Name)
    } catch {
        return
    }
    foreach ($e in $eintraege) {
        if ($e.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
        if ($e.Name -eq $Name) { $treffer += $e.FullName }
        if ($Tiefe -lt $WbTiefeMax) { $treffer += @(Find-WbOrdner $e.FullName $Name ($Tiefe + 1)) }
    }
    return $treffer
}

function Get-WbOrte($Formen, $Wurzeln) {
    $gefunden = New-Object System.Collections.ArrayList
    $namen = @($Formen.PSObject.Properties | ForEach-Object { $_.Name } | Sort-Object)
    foreach ($form in $namen) {
        foreach ($angabe in @($Formen.$form.orte)) {
            if ($angabe.StartsWith('name:')) {
                foreach ($w in $Wurzeln) {
                    foreach ($p in @(Find-WbDateien $w $angabe.Substring(5) 0)) { [void]$gefunden.Add([pscustomobject]@{ Form = $form; Pfad = $p }) }
                }
            } elseif ($angabe.StartsWith('ordner:')) {
                $rest = $angabe.Substring(7)
                $i = $rest.IndexOf('/')
                if ($i -lt 1) { continue }
                $ordnername = $rest.Substring(0, $i)
                $muster = $rest.Substring($i + 1)
                foreach ($w in $Wurzeln) {
                    foreach ($o in @(Find-WbOrdner $w $ordnername 0)) {
                        try {
                            foreach ($e in @(Get-ChildItem -LiteralPath $o -Force -ErrorAction Stop | Where-Object { $_.Name -like $muster } | Sort-Object Name)) {
                                [void]$gefunden.Add([pscustomobject]@{ Form = $form; Pfad = $e.FullName })
                            }
                        } catch {
                        }
                    }
                }
            }
        }
    }
    $lauf = @($gefunden | Where-Object { (Split-Path -Leaf $_.Pfad) -eq 'lauf.json' } | ForEach-Object { $_.Pfad } | Sort-Object -Unique)
    foreach ($form in $namen) {
        foreach ($angabe in @($Formen.$form.orte)) {
            if (-not $angabe.StartsWith('lauf:')) { continue }
            $rest = $angabe.Substring(5)
            $i = $rest.IndexOf('/')
            $schluessel = $rest
            $name = ''
            if ($i -ge 0) {
                $schluessel = $rest.Substring(0, $i)
                $name = $rest.Substring($i + 1)
            }
            foreach ($lp in $lauf) {
                $r = Read-WbObjekt $lp
                if ($r[0] -ne 'ok') { continue }
                $wert = $r[1].$schluessel
                if (-not ($wert -is [string]) -or -not [IO.Path]::IsPathRooted($wert)) { continue }
                if ($name -eq '') {
                    [void]$gefunden.Add([pscustomobject]@{ Form = $form; Pfad = $wert })
                } elseif ($name.Contains('*')) {
                    try {
                        foreach ($e in @(Get-ChildItem -LiteralPath $wert -Force -ErrorAction Stop | Where-Object { $_.Name -like $name } | Sort-Object Name)) {
                            [void]$gefunden.Add([pscustomobject]@{ Form = $form; Pfad = $e.FullName })
                        }
                    } catch {
                    }
                } else {
                    [void]$gefunden.Add([pscustomobject]@{ Form = $form; Pfad = (Join-Path $wert $name) })
                }
            }
        }
    }
    $gesehen = @{}
    $liste = New-Object System.Collections.ArrayList
    foreach ($g in $gefunden) {
        $k = $g.Form + '|' + $g.Pfad
        if (-not $gesehen.ContainsKey($k)) {
            $gesehen[$k] = $true
            [void]$liste.Add($g)
        }
    }
    return $liste
}

function Test-WbDateien($Formen, $Wurzeln) {
    # Returns objects {Code, Zeile}; none when every file is in a form of the old state.
    $befunde = New-Object System.Collections.ArrayList
    foreach ($g in @(Get-WbOrte $Formen $Wurzeln)) {
        $form = $g.Form
        $pfad = $g.Pfad
        $liest = @($Formen.$form.liest | ForEach-Object { [int64]$_ })
        $r = Read-WbObjekt $pfad
        if ($r[0] -eq 'fehlt') { continue }
        if ($r[0] -eq 'gesperrt') {
            [void]$befunde.Add([pscustomobject]@{ Code = 11; Zeile = ('rueckweg.datei_gesperrt ' + $form + ' ' + $pfad) })
            continue
        }
        $f = $null
        if ($r[0] -eq 'ok') { $f = $r[1].fassung }
        if ($r[0] -ne 'ok' -or -not ($f -is [int] -or $f -is [long])) {
            [void]$befunde.Add([pscustomobject]@{ Code = 11; Zeile = ('rueckweg.form_unlesbar ' + $form + ' ' + $pfad) })
        } elseif ($liest -notcontains [int64]$f) {
            [void]$befunde.Add([pscustomobject]@{ Code = 10; Zeile = ('rueckweg.form_neuer ' + $form + ' ' + $pfad + ' fassung=' + $f + ' alt_liest=' + ($liest -join ',')) })
        }
    }
    return $befunde
}

function Test-WbBuendel([string]$Buendel, $Angaben) {
    $fehler = @()
    $summen = Join-Path $Buendel 'SHA256SUMS'
    $soll = @{}
    try {
        $zeilen = [IO.File]::ReadAllLines($summen)
    } catch {
        return 'SHA256SUMS'
    }
    foreach ($z in $zeilen) {
        if ($z -notmatch '^([0-9a-f]{64})  ([^/\\]+)$') { return 'SHA256SUMS' }
        $soll[$Matches[2]] = $Matches[1]
    }
    $pflicht = @($Angaben.paket, 'rueckweg.json') + @($Angaben.programme)
    $alle = @(($pflicht + @($soll.Keys)) | Sort-Object -Unique)
    foreach ($name in $alle) {
        $p = Join-Path $Buendel $name
        try {
            $ist = (Get-FileHash -LiteralPath $p -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()
        } catch {
            $fehler += $name
            continue
        }
        if ($soll[$name] -ne $ist) { $fehler += $name }
    }
    return $fehler
}

function Start-WbWieder($Gehalten) {
    $liste = @($Gehalten)
    [array]::Reverse($liste)
    foreach ($d in $liste) {
        if (-not (Start-WbDienst $d)) { Write-WbZeile ('rueckweg.dienst_start ' + $d) }
    }
}

function Invoke-WbRueckweg([string]$Buendel, [switch]$NurPruefen) {
    if (-not (Test-WbAdmin)) {
        Write-WbZeile 'rueckweg.rechte'
        return 12
    }
    try {
        $angaben = [IO.File]::ReadAllText((Join-Path $Buendel 'rueckweg.json')) | ConvertFrom-Json -ErrorAction Stop
    } catch {
        $angaben = $null
    }
    if ($null -eq $angaben -or $angaben.ziel -ne 'windows') {
        Write-WbZeile 'rueckweg.buendel rueckweg.json'
        return 13
    }
    $fehler = @(Test-WbBuendel $Buendel $angaben)
    if ($fehler.Count -gt 0) {
        foreach ($n in $fehler) { Write-WbZeile ('rueckweg.buendel ' + $n) }
        return 13
    }
    $c = [string]$angaben.version
    $ist = Get-WbInstalliert
    if ($null -eq $ist -or -not (Test-WbKleiner $ist $c)) {
        $t = 'keine'
        if ($null -ne $ist) { $t = $ist }
        Write-WbZeile ('rueckweg.fassung_installiert ' + $t)
        return 14
    }
    $wurzeln = @(Get-WbWurzeln)
    # A form unknown to the old state: it does not read such files; a note only, the code stays.
    foreach ($f in @($angaben.unbekannt)) {
        if ($null -ne $f) { Write-WbZeile ('rueckweg.form_bei_alt_unbekannt ' + $f) }
    }
    $befunde = @(Test-WbDateien $angaben.formen $wurzeln)
    if ($befunde.Count -gt 0) {
        $code = 11
        foreach ($b in $befunde) {
            Write-WbZeile $b.Zeile
            if ($b.Code -eq 10) { $code = 10 }
        }
        Write-WbZeile 'rueckweg: abgesagt, nichts geaendert'
        return $code
    }
    if ($NurPruefen) {
        Write-WbZeile ('rueckweg: ok ' + $c + ' geprueft')
        return 0
    }
    $gehalten = New-Object System.Collections.ArrayList
    foreach ($d in @(Get-WbDienste)) {
        if (-not (Stop-WbDienst $d)) {
            Write-WbZeile ('rueckweg.dienst_halt ' + $d)
            Start-WbWieder $gehalten
            Write-WbZeile 'rueckweg: abgesagt, Dienste wieder gestartet'
            return 16
        }
        [void]$gehalten.Add($d)
    }
    $befunde = @(Test-WbDateien $angaben.formen $wurzeln)
    if ($befunde.Count -gt 0) {
        foreach ($b in $befunde) {
            $z = [string]$b.Zeile
            if ($z.StartsWith('rueckweg.form_neuer ')) { $z = 'rueckweg.form_neuer_nach_halt ' + $z.Substring(20) }
            Write-WbZeile $z
        }
        Start-WbWieder $gehalten
        Write-WbZeile 'rueckweg: abgesagt, Dienste wieder gestartet'
        return 15
    }
    $log = Join-Path $Buendel ('rueckweg-' + $c + '.log')
    $rc = Invoke-WbEinspielen (Join-Path $Buendel ([string]$angaben.paket)) $log
    if ($rc -ne 0) {
        Write-WbZeile ('rueckweg.einspielen rc=' + $rc + ' log=' + $log)
        Start-WbWieder $gehalten
        return 20
    }
    Start-WbWieder $gehalten
    Write-WbZeile ('rueckweg: ok ' + $c)
    return 0
}

if ($MyInvocation.InvocationName -ne '.') {
    exit (Invoke-WbRueckweg -Buendel $PSScriptRoot -NurPruefen:$NurPruefen)
}

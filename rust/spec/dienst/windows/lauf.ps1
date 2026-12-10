# lauf.ps1 -Bin <wb-dienst.exe> [-Python <python.exe>] [-Tmp <ordner>] [-Aus <ordner>] [-Nur <praefixe>] [<fall> ...]
# Runs the outside cases of the contract `dienst` from this package under Windows (section 21d). The package folder is the folder
# of this file. Exit code of the runner: 0 all applicable cases green, 1 red cases, 2 call error.
# Only named parameters bind by name; every bare word is a case name ($Faelle). Without PositionalBinding = $false PowerShell made
# $Bin, $Python, $Tmp, $Aus and $Nur positional in this order, and "lauf.ps1 -Bin .. -Python .. -Aus .. <fall1> <fall2> ..." bound
# <fall1> to -Tmp and <fall2> to -Nur (VM run 10.12.2026: "keine Faelle", exit 2).
[CmdletBinding(PositionalBinding = $false)]
param(
    [Parameter(Mandatory = $true)][string]$Bin,
    [string]$Python = "python",
    [string]$Tmp = "C:\t",
    [string]$Aus = "",
    [string]$Nur = "",
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$Faelle = @()
)
$P = $PSScriptRoot
$env:DI_BIN = (Resolve-Path $Bin).Path
$env:DI_FAELLE = Join-Path $P "aussentests"
$env:DI_PRUEFCLIENT = Join-Path $P "pruefclient_win.py"
if (-not [IO.Path]::IsPathRooted($Tmp)) {
    Write-Error "lauf.ps1: -Tmp must be an absolute path, not $Tmp"
    exit 2
}
$env:DI_TMP = $Tmp
New-Item -ItemType Directory -Force $Tmp | Out-Null
# The throw-away folder gets a protected list of its own (Administrators, SYSTEM, the own account; nothing inherited). Otherwise it
# inherits from the drive root the right to change (DELETE) for Authenticated Users, and the check of the start file (DI1a) rates
# such a parent as unsafe. A list that cannot be set is a call error.
& icacls $Tmp /inheritance:r /grant:r "*S-1-5-32-544:(OI)(CI)F" "*S-1-5-18:(OI)(CI)F" "${env:USERNAME}:(OI)(CI)F" | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Error "lauf.ps1: icacls $Tmp exit $LASTEXITCODE"
    exit 2
}
if ($Aus) {
    New-Item -ItemType Directory -Force $Aus | Out-Null
    $env:DI_AUS = $Aus
    $env:DI_ROT = "$Aus-rot.txt"
    $env:DI_NA = "$Aus-na.txt"
}
if ($Nur) { $env:DI_NUR = $Nur } else { Remove-Item Env:DI_NUR -ErrorAction SilentlyContinue }
& $Python -I -B (Join-Path $P "test_aussen_win.py") @Faelle
exit $LASTEXITCODE

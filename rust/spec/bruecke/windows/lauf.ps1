# lauf.ps1 -Bin <wb-bruecke.exe> -Dienst <wb-dienst.exe, Pruefbau> [-Python <python.exe>] [-Tmp <ordner>] [-Aus <ordner>] [-Nur <praefixe>] [<fall> ...]
# Runs the outside cases of the contract `bruecke` from this package under Windows (section 17). The package folder is the folder
# of this file. Exit code of the runner: 0 all applicable cases green, 1 red cases, 2 call error.
param(
    [Parameter(Mandatory = $true)][string]$Bin,
    [Parameter(Mandatory = $true)][string]$Dienst,
    [string]$Python = "python",
    [string]$Tmp = "C:\t",
    [string]$Aus = "",
    [string]$Nur = "",
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$Faelle = @()
)
$P = $PSScriptRoot
$env:BR_BIN = (Resolve-Path $Bin).Path
$env:BR_DIENST = (Resolve-Path $Dienst).Path
$env:BR_FAELLE = Join-Path $P "aussentests"
$env:BR_PRUEFCLIENT = Join-Path $P "pruefclient_win.py"
$env:BR_TMP = $Tmp
New-Item -ItemType Directory -Force $Tmp | Out-Null
if ($Aus) {
    New-Item -ItemType Directory -Force $Aus | Out-Null
    $env:BR_AUS = $Aus
    $env:BR_ROT = "$Aus-rot.txt"
    $env:BR_NA = "$Aus-na.txt"
}
if ($Nur) { $env:BR_NUR = $Nur } else { Remove-Item Env:BR_NUR -ErrorAction SilentlyContinue }
& $Python -I -B (Join-Path $P "test_aussen_win.py") @Faelle
exit $LASTEXITCODE

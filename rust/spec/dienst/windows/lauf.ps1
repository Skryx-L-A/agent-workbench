# lauf.ps1 -Bin <wb-dienst.exe> [-Python <python.exe>] [-Tmp <ordner>] [-Aus <ordner>] [-Nur <praefixe>] [<fall> ...]
# Runs the outside cases of the contract `dienst` from this package under Windows (section 21d). The package folder is the folder
# of this file. Exit code of the runner: 0 all applicable cases green, 1 red cases, 2 call error.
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
$env:DI_TMP = $Tmp
New-Item -ItemType Directory -Force $Tmp | Out-Null
if ($Aus) {
    New-Item -ItemType Directory -Force $Aus | Out-Null
    $env:DI_AUS = $Aus
    $env:DI_ROT = "$Aus-rot.txt"
    $env:DI_NA = "$Aus-na.txt"
}
if ($Nur) { $env:DI_NUR = $Nur } else { Remove-Item Env:DI_NUR -ErrorAction SilentlyContinue }
& $Python -I -B (Join-Path $P "test_aussen_win.py") @Faelle
exit $LASTEXITCODE

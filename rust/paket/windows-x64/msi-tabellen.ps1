# Writes the tables of an MSI as text for the table gate (contract rust/spec/paket, part B, "MSI-Bau mit WiX 5.0.2 (Teil B1b)",
# "Tabellentor"). Runs in the clone of the Windows VM after step 7; reads the MSI over the COM object WindowsInstaller.Installer, read only.
# Form (UTF-8 without BOM, LF): first line `#msi-tabellen 1`; per table `#tabelle<TAB><name><TAB><column>...` and one line per row with the
# values separated by TAB (an empty value is NULL), or `#fehlt<TAB><name>` if the MSI has no such table; last line `#ende`.
# The gate is `python3 -I rust/paket/bau.py msi-tor --tabellen <file> ...`. Exit codes: 0 written, 3 a value holds TAB, CR or LF,
# 5 the MSI cannot be opened or read.
# Call: powershell -NoProfile -ExecutionPolicy Bypass -File msi-tabellen.ps1 -MsiDatei C:\heim\beispiel\wb.msi -Ausgabe C:\heim\beispiel\tabellen.txt
param(
    [Parameter(Mandatory = $true)][string]$MsiDatei,
    [Parameter(Mandatory = $true)][string]$Ausgabe
)
$ErrorActionPreference = 'Stop'

$spaltenJeTabelle = [ordered]@{
    'File'                 = @('File', 'Component_', 'FileName', 'FileSize', 'Version', 'Language', 'Attributes', 'Sequence')
    'Component'            = @('Component', 'ComponentId', 'Directory_', 'Attributes', 'Condition', 'KeyPath')
    'Directory'            = @('Directory', 'Directory_Parent', 'DefaultDir')
    'ModuleSignature'      = @('ModuleID', 'Language', 'Version')
    'Binary'               = @('Name')
    'CustomAction'         = @('Action', 'Type', 'Source', 'Target')
    'CreateFolder'         = @('Directory_', 'Component_')
    # the column is SDDLText in the schema of the Windows Installer (measured from _Columns of the MSI of WiX 5), not SDDL
    'MsiLockPermissionsEx' = @('MsiLockPermissionsEx', 'LockObject', 'Table', 'SDDLText', 'Condition')
    'Property'             = @('Property', 'Value')
    'Media'                = @('DiskId', 'LastSequence', 'Cabinet')
    'ServiceInstall'       = @('ServiceInstall', 'Name', 'DisplayName', 'ServiceType', 'StartType', 'ErrorControl', 'LoadOrderGroup', 'Dependencies', 'StartName', 'Password', 'Arguments', 'Component_', 'Description')
    'ServiceControl'       = @('ServiceControl', 'Name', 'Event', 'Arguments', 'Wait', 'Component_')
    'MsiServiceConfig'     = @('MsiServiceConfig', 'Name', 'Event', 'ConfigType', 'Argument', 'Component_')
    'MsiServiceConfigFailureActions' = @('MsiServiceConfigFailureActions', 'Name', 'Event', 'ResetPeriod', 'RebootMessage', 'Command', 'Actions', 'DelayActions', 'Component_')
    'Registry'             = @('Registry', 'Root', 'Key', 'Name', 'Value', 'Component_')
    # the empty product folder at the uninstall (RemoveFolder of WiX): columns of the schema of the Windows Installer
    'RemoveFile'           = @('FileKey', 'Component_', 'FileName', 'DirProperty', 'InstallMode')
    'InstallExecuteSequence' = @('Action', 'Condition', 'Sequence')
    'AppSearch'            = @('Property', 'Signature_')
    'DrLocator'            = @('Signature_', 'Parent', 'Path', 'Depth')
    'LaunchCondition'      = @('Condition', 'Description')
    'Upgrade'              = @('UpgradeCode', 'VersionMin', 'VersionMax', 'Attributes', 'ActionProperty')
}

# The column names of a table from _Columns in their order, as one line without values; for the message after a failed OpenView.
function Get-Spaltennamen($datenbank, [string]$tabelle) {
    try {
        $abfrage = 'SELECT `Number`, `Name` FROM `_Columns` WHERE `Table` = ''' + $tabelle + ''''
        $sicht = Invoke-Methode $datenbank 'OpenView' @($abfrage)
        [void](Invoke-Methode $sicht 'Execute' @())
        $paare = New-Object System.Collections.Generic.List[object]
        while ($true) {
            $satz = Invoke-Methode $sicht 'Fetch' @()
            if ($null -eq $satz) { break }
            $paare.Add([pscustomobject]@{ Nummer = [int](Get-Eigenschaft $satz 'IntegerData' @(1)); Name = [string](Get-Eigenschaft $satz 'StringData' @(2)) })
        }
        [void](Invoke-Methode $sicht 'Close' @())
        return (($paare | Sort-Object Nummer | ForEach-Object { $_.Name }) -join ',')
    } catch {
        return "nicht lesbar: $($_.Exception.Message)"
    }
}

function Invoke-Methode($objekt, [string]$methode, [object[]]$argumente) {
    return $objekt.GetType().InvokeMember($methode, [System.Reflection.BindingFlags]::InvokeMethod, $null, $objekt, $argumente)
}

function Get-Eigenschaft($objekt, [string]$eigenschaft, [object[]]$argumente) {
    return $objekt.GetType().InvokeMember($eigenschaft, [System.Reflection.BindingFlags]::GetProperty, $null, $objekt, $argumente)
}

$zeilenende = [string][char]10
$tabulator = [string][char]9
$ausgabeZeilen = New-Object System.Collections.Generic.List[string]
$ausgabeZeilen.Add('#msi-tabellen 1')

try {
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $datenbank = Invoke-Methode $installer 'OpenDatabase' @($MsiDatei, 0)
} catch {
    [Console]::Error.WriteLine("msi-tabellen: MSI nicht lesbar: $MsiDatei")
    exit 5
}

foreach ($tabelle in $spaltenJeTabelle.Keys) {
    # TablePersistent: 1 the table exists in the file, 2 it does not exist
    $zustand = Get-Eigenschaft $datenbank 'TablePersistent' @($tabelle)
    if ($zustand -ne 1) {
        $ausgabeZeilen.Add('#fehlt' + $tabulator + $tabelle)
        continue
    }
    $spalten = $spaltenJeTabelle[$tabelle]
    $ausgabeZeilen.Add('#tabelle' + $tabulator + $tabelle + $tabulator + ($spalten -join $tabulator))
    $abfrage = 'SELECT ' + (($spalten | ForEach-Object { '`' + $_ + '`' }) -join ', ') + ' FROM `' + $tabelle + '`'
    try {
        $sicht = Invoke-Methode $datenbank 'OpenView' @($abfrage)
        [void](Invoke-Methode $sicht 'Execute' @())
        while ($true) {
            $satz = Invoke-Methode $sicht 'Fetch' @()
            if ($null -eq $satz) { break }
            $werte = New-Object System.Collections.Generic.List[string]
            for ($nummer = 1; $nummer -le $spalten.Count; $nummer++) {
                $wert = [string](Get-Eigenschaft $satz 'StringData' @($nummer))
                if ($wert.Contains($tabulator) -or $wert.Contains($zeilenende) -or $wert.Contains([string][char]13)) {
                    [Console]::Error.WriteLine("msi-tabellen: Wert mit TAB, CR oder LF in $tabelle")
                    exit 3
                }
                $werte.Add($wert)
            }
            $ausgabeZeilen.Add(($werte -join $tabulator))
        }
        [void](Invoke-Methode $sicht 'Close' @())
    } catch {
        [Console]::Error.WriteLine("msi-tabellen: Tabelle $tabelle nicht lesbar: $($_.Exception.Message)")
        [Console]::Error.WriteLine("msi-tabellen: Spalten von $tabelle laut _Columns: $(Get-Spaltennamen $datenbank $tabelle)")
        exit 5
    }
}

$ausgabeZeilen.Add('#ende')
$kodierung = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($Ausgabe, (($ausgabeZeilen -join $zeilenende) + $zeilenende), $kodierung)
Write-Output "msi-tabellen: $($ausgabeZeilen.Count) Zeilen nach $Ausgabe"
exit 0

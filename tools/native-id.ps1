# Names the Rust side of the app, as tools/native-id.py does, for a PC, which has no Python:
#   powershell -ExecutionPolicy Bypass -File tools\native-id.ps1
#
# What it is built from stands in native-id.py and nowhere else. Both have to give the same name for the same files, or the
# PC would take no update: tools/nas-check-ps1.sh compares them.
#
# Written for the PowerShell that comes with Windows (5.1): plain letters only, and nothing newer.
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Words = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'native-id.py'))
if ($Words -notmatch '(?s)BUILT_FROM = \[(.*?)\]') { throw 'native-id.py does not say what the app is built from' }
$From = [regex]::Matches($Matches[1], '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value }

$Whole = (Resolve-Path $Root).Path.TrimEnd('\', '/')
$Names = New-Object 'System.Collections.Generic.List[string]'
foreach ($One in $From) {
    $At = Join-Path $Root $One
    if (Test-Path -PathType Leaf $At) { $Names.Add($One); continue }
    if (-not (Test-Path -PathType Container $At)) { throw "$One is not there" }
    foreach ($File in [IO.Directory]::GetFiles((Resolve-Path $At).Path, '*', 'AllDirectories')) {
        if (-not [IO.Path]::GetFileName($File).StartsWith('.')) { $Names.Add($File.Substring($Whole.Length + 1).Replace('\', '/')) }
    }
}
# By the numbers of the letters, and not by the language of the PC.
$Names.Sort([StringComparer]::Ordinal)
$Sha = [Security.Cryptography.SHA256]::Create()
function Sum([byte[]]$Bytes) { -join ($Sha.ComputeHash($Bytes) | ForEach-Object { $_.ToString('x2') }) }
$Lines = New-Object Text.StringBuilder
foreach ($Name in $Names) { [void]$Lines.Append($Name + ' ' + (Sum ([IO.File]::ReadAllBytes((Join-Path $Root $Name)))) + "`n") }
(Sum ([Text.Encoding]::UTF8.GetBytes($Lines.ToString()))).Substring(0, 16)

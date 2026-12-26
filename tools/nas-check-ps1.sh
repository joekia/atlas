#!/usr/bin/env bash
# Checks the scripts for Joey's PC as far as the NAS can: that PowerShell can read them, that they keep to plain letters
# (the PowerShell that comes with Windows takes others for something else), and that both ways to name the Rust side give
# the same name. Without that the PC would take no update.
#   tools/nas-check-ps1.sh
#
# In Microsoft's own PowerShell, which is newer than the one on the PC. What the scripts do on Windows is seen there only.
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
if LC_ALL=C grep -n '[^ -~]' "$HERE"/tools/*.ps1; then echo "nas-check-ps1: letters that are not plain"; exit 1; fi
pwsh() { sudo -n docker run --rm --network none -v "$1":/w:ro mcr.microsoft.com/powershell:latest pwsh -NoProfile -Command "$2"; }
theirs="$(pwsh "$HERE" '
  foreach ($file in Get-ChildItem /w/tools/*.ps1) {
    $wrong = $null
    [void][Management.Automation.Language.Parser]::ParseFile($file.FullName, [ref]$null, [ref]$wrong)
    if ($wrong) { Write-Host "$($file.Name): $($wrong[0].Message)"; exit 1 }
  }
  & /w/tools/native-id.ps1')"
ours="$(python3 "$HERE/tools/native-id.py")"
[ "$theirs" = "$ours" ] || { echo "nas-check-ps1: the PC names the Rust side $theirs, and the NAS $ours"; exit 1; }
# The last commit, as Git for Windows puts it on a disk: it turns the ends of lines into Windows' own where .gitattributes
# does not keep it from that.
there="$(mktemp -d)"
trap 'rm -rf "$there"' EXIT
git clone -q -c core.autocrlf=true "$HERE" "$there/w"
theirs="$(pwsh "$there/w" '& /w/tools/native-id.ps1')"
committed="$(python3 "$HERE/tools/native-id.py" HEAD)"
[ "$theirs" = "$committed" ] || { echo "nas-check-ps1: checked out on a PC the last commit is $theirs, and on the NAS $committed"; exit 1; }
echo "nas-check-ps1: all scripts can be read, and both name the Rust side $ours, also as Git for Windows checks it out"

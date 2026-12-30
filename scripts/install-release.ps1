# Compatibility entry point for a checked-out source tree.
[CmdletBinding()]
param(
    [string]$BinDir,
    [switch]$NoPath,
    [switch]$Force
)
$entry = Join-Path (Split-Path -Parent $PSScriptRoot) 'install.ps1'
& $entry -InstallOptions $PSBoundParameters

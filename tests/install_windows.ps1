# Use an unpacked, trusted x64 bundle. Each child modifies only a private copy.
param([Parameter(Mandatory)][string]$Bundle)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    throw 'Run the x64 tests from a Windows x64 PowerShell process.'
}
$source = (Resolve-Path -LiteralPath $Bundle).Path
$pwsh = (Get-Process -Id $PID).Path
foreach ($name in 'setup','integrity') {
    $lab = Join-Path ([IO.Path]::GetTempPath()) ('lsm-test-' + [Guid]::NewGuid().ToString('N'))
    $bundleCopy = Join-Path $lab 'distribution'
    [IO.Directory]::CreateDirectory($bundleCopy) | Out-Null
    try {
        foreach ($file in 'TARGET','lsm.exe','SHA256SUMS','install.ps1') {
            Copy-Item -LiteralPath (Join-Path $source $file) -Destination $bundleCopy
        }
        $child = Join-Path $lab 'check.ps1'
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot "windows\$name.ps1") -Destination $child
        & $pwsh -NoProfile -NonInteractive -File $child
        $exitCode = $LASTEXITCODE
        $result = Get-Content -LiteralPath (Join-Path $lab 'result.txt')
        $result
        if ($exitCode -ne 0 -or $result[-1] -ne 'ALL PASSED') { throw "$name failed" }
    } finally {
        Remove-Item -LiteralPath $lab -Recurse -Force
    }
}

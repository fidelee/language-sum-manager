# Use a trusted, unpacked Windows bundle. Each child modifies only a private copy.
param([Parameter(Mandatory)][string]$Bundle)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Run these tests from Windows PowerShell or pwsh.exe.' }
$cpu = $env:PROCESSOR_ARCHITEW6432
if (-not $cpu) { $cpu = $env:PROCESSOR_ARCHITECTURE }
$arch = switch ($cpu) {
    'AMD64' { 'x86_64' }
    'ARM64' { 'aarch64' }
    default { throw "Unsupported Windows architecture: $cpu" }
}
$source = (Resolve-Path -LiteralPath $Bundle).Path
$target = (Get-Content -LiteralPath (Join-Path $source 'TARGET') -Raw).Trim()
if ($target -notin @("$arch-pc-windows-gnullvm", "$arch-pc-windows-msvc")) {
    throw "Expected a Windows $arch bundle, got $target."
}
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
        & $pwsh -NoProfile -NonInteractive -File $child -Arch $arch
        $exitCode = $LASTEXITCODE
        $result = @(Get-Content -LiteralPath (Join-Path $lab 'result.txt'))
        $result
        if ($exitCode -ne 0 -or $result[-1] -ne 'ALL PASSED') {
            throw "$name failed on $arch (PowerShell exit $exitCode)."
        }
    } finally {
        Remove-Item -LiteralPath $lab -Recurse -Force
    }
}

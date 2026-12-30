# Online regression. Only the isolated copy is replaced by the latest GitHub release.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Run with Windows PowerShell or pwsh.exe.' }
$lab = Join-Path ([IO.Path]::GetTempPath()) ("lsm update " + [Guid]::NewGuid().ToString('N'))
$bin = Join-Path $lab 'bin'
$copy = Join-Path $bin 'lsm.exe'
$homeBefore = $env:LSM_HOME
$shellBefore = $env:LSM_POWERSHELL
[IO.Directory]::CreateDirectory($bin) | Out-Null
try {
    $env:LSM_HOME = Join-Path $lab 'store'
    $env:LSM_POWERSHELL = [Diagnostics.Process]::GetCurrentProcess().MainModule.FileName
    Copy-Item -LiteralPath $Exe -Destination $copy
    $messages = & $copy update --force
    $messages
    if ($LASTEXITCODE -ne 0) { throw 'Self-update failed.' }
    $line = $messages -join ' '
    if ($line -notmatch 'GitHub Latest v(\d+\.\d+\.\d+)') { throw 'No stable version found.' }
    $expected = $Matches[1]
    if ((& $copy --version) -ne "lsm $expected") { throw 'Updated executable has the wrong version.' }
    for ($i = 0; $i -lt 100; $i++) {
        $extra = @(Get-ChildItem -LiteralPath $bin -Force | Where-Object Name -ne 'lsm.exe')
        if (!$extra) { break }
        Start-Sleep -Milliseconds 150
    }
    if ($extra) { throw "Update left files behind: $($extra.Name)" }
    'UPDATE_CLEANUP_OK'
} finally {
    $env:LSM_POWERSHELL = $shellBefore
    $env:LSM_HOME = $homeBefore
    Remove-Item -LiteralPath $lab -Recurse -Force
}

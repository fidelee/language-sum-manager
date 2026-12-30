param([Parameter(Mandatory)][ValidateSet('x86_64','aarch64')][string]$Arch)
$ErrorActionPreference = 'Stop'
$progress = Join-Path $PSScriptRoot 'result.txt'
function Record([string]$Message) {
    [IO.File]::AppendAllText($progress, $Message + [Environment]::NewLine)
}
Record "PowerShell $($PSVersionTable.PSVersion) OS $env:OS CPU $env:PROCESSOR_ARCHITECTURE"
function Assert-Ok([bool]$OK, [string]$Detail) {
    if (-not $OK) { throw "Expected $Detail" }
    Record "PASS $Detail"
}
function Check-Error([scriptblock]$Run, [string]$Expected) {
    $Message = ''
    try { & $Run } catch { $Message = $_.Exception.Message }
    if ($Message -notlike "*$Expected*") { throw "Expected $Expected but got $Message" }
    Record "PASS reject $Expected"
}
try {
    $bundle = Join-Path $PSScriptRoot 'distribution'
    $dst = Join-Path $PSScriptRoot 'Install Dir'
    $binary = Join-Path $dst 'lsm.exe'
    $argFile = Join-Path $bundle 'install.ps1'
    $targetFile = Join-Path $bundle 'TARGET'
    $hashFile = Join-Path $bundle 'SHA256SUMS'
    $oriTarget = [IO.File]::ReadAllText($targetFile)
    $oriHash = [IO.File]::ReadAllText($hashFile)
    $beforePath = $env:Path
    $wrongArch = if ($Arch -eq 'aarch64') { 'x86_64' } else { 'aarch64' }
    [IO.File]::WriteAllText($targetFile, "$wrongArch-pc-windows-gnullvm")
    Check-Error { & $argFile -BinDir $dst -NoPath } 'Expected a distribution'
    [IO.File]::WriteAllText($targetFile, $oriTarget)
    [IO.File]::WriteAllText($hashFile, 'bad')
    Check-Error { & $argFile -BinDir $dst -NoPath } 'Invalid SHA256SUMS'
    [IO.File]::WriteAllText($hashFile, (('0' * 64) + '  lsm.exe'))
    Check-Error { & $argFile -BinDir $dst -NoPath } 'SHA-256 mismatch'
    [IO.File]::WriteAllText($hashFile, $oriHash)
    Check-Error { & $argFile -BinDir 'relativeDir' -NoPath } 'absolute'
    Check-Error { & $argFile -BinDir 'C:relativeDir' -NoPath } 'absolute'
    Assert-Ok (-not [IO.File]::Exists($binary)) 'invalid input did not install'
    & $argFile -BinDir $dst -NoPath
    Assert-Ok ([IO.File]::Exists($binary)) 'installed executable in path with spaces'
    Assert-Ok ((Get-FileHash -LiteralPath $binary).Hash -eq $oriHash.Substring(0,64)) 'installed digest'
    $version = & $binary --version
    Assert-Ok ($LASTEXITCODE -eq 0 -and $version -like 'lsm 0.*') "version $version"
    & $argFile -BinDir $dst -NoPath
    Assert-Ok ((Get-FileHash -LiteralPath $binary).Hash -eq $oriHash.Substring(0,64)) 'idempotent install'
    [IO.File]::WriteAllText($binary, 'protect me')
    Check-Error { & $argFile -BinDir $dst -NoPath } 'Use -Force'
    Assert-Ok ([IO.File]::ReadAllText($binary) -eq 'protect me') 'existing executable unchanged'
    & $argFile -BinDir $dst -NoPath -Force
    Assert-Ok ((Get-FileHash -LiteralPath $binary).Hash -eq $oriHash.Substring(0,64)) 'force replaces executable'
    Assert-Ok ($beforePath -ceq $env:Path) 'NoPath'
    Assert-Ok (@(Get-ChildItem -LiteralPath $dst -Force -Filter '.lsm-*.exe').Count -eq 0) 'no leftover staging file'
    $profileFile = Join-Path $PSScriptRoot 'private-profile\PowerShell\test.ps1'
    $PROFILE.CurrentUserCurrentHost = $profileFile
    Assert-Ok ($PROFILE.CurrentUserCurrentHost -ceq $profileFile) 'profile is isolated'
    $quotedPath = Join-Path $PSScriptRoot "test's [archive]"
    & $argFile -BinDir $quotedPath -Setup -NoPath
    & $argFile -BinDir $quotedPath -Setup -NoPath
    $lines = [IO.File]::ReadAllText($profileFile)
    Assert-Ok ([regex]::Matches($lines, '>>> language-sum-manager >>>').Count -eq 1) 'profile marker unique'
    $null = [scriptblock]::Create($lines)
    Assert-Ok ($lines.Contains("test''s [archive]")) 'literal path apostrophe escaped'
    . $profileFile
    $v2 = lsm --version
    Assert-Ok ($v2 -eq $version) 'PowerShell init and lsm function'
    Record 'ALL PASSED'
} catch {
    Record "FAIL $_ $($_.ScriptStackTrace)"
    exit 1
}

param([Parameter(Mandatory)][ValidateSet('x86_64','aarch64')][string]$Arch)
$ErrorActionPreference = 'Stop'
$log = Join-Path $PSScriptRoot 'result.txt'
function Record([string]$Message) {
    [IO.File]::AppendAllText($log, $Message + [Environment]::NewLine)
}
Record "PowerShell $($PSVersionTable.PSVersion) OS $env:OS CPU $env:PROCESSOR_ARCHITECTURE"
function Get-FileHash {
    param([string]$LiteralPath, [string]$Algorithm = 'SHA256')
    $actual = Microsoft.PowerShell.Utility\Get-FileHash -LiteralPath $LiteralPath -Algorithm $Algorithm
    if ($global:changeSource -and $LiteralPath -ceq $global:probe) {
        $global:changeSource = $false
        [IO.File]::AppendAllText($LiteralPath,'fixture')
    }
    return $actual
}
function cargo { $global:LASTEXITCODE = 0 }
try {
    $bundle = Join-Path $PSScriptRoot 'distribution'
    $setup = Join-Path $bundle 'install.ps1'
    $fixture = Join-Path $bundle 'lsm.exe'
    $project = Join-Path $PSScriptRoot 'source'
    $scriptDir = Join-Path $project 'scripts'
    $env:CARGO_TARGET_DIR = Join-Path $project 'target'
    $buildDir = Join-Path $env:CARGO_TARGET_DIR "$Arch-pc-windows-msvc\release"
    [IO.Directory]::CreateDirectory($scriptDir) | Out-Null
    [IO.Directory]::CreateDirectory($buildDir) | Out-Null
    [IO.File]::WriteAllText((Join-Path $project 'Cargo.lock'),'')
    $srcSetup = Join-Path $scriptDir 'install.ps1'
    $srcExe = Join-Path $buildDir 'lsm.exe'
    [IO.File]::Copy($fixture,$srcExe)
    [IO.File]::Copy($setup,$srcSetup)
    $clean = [IO.File]::ReadAllBytes($fixture)
    $global:changeSource = $false
    $hash = (Get-FileHash -LiteralPath $fixture).Hash
    foreach ($kind in 'bundle','source-with-stub-cargo') {
        if ($kind -eq 'bundle') { $installer = $setup; $global:probe = $fixture }
        else { $installer = $srcSetup; $global:probe = $srcExe }
        $dst = Join-Path $PSScriptRoot $kind
        $binary = Join-Path $dst 'lsm.exe'
        $global:changeSource = $true
        $msg = ''
        try { & $installer -NoPath -BinDir $dst } catch { $msg=$_.Exception.Message }
        if ($global:changeSource) { throw "Did not hash source $kind" }
        if ($msg -notlike '*SHA-256 mismatch*' -or [IO.File]::Exists($binary)) { throw "Did not reject differing staged copy $kind, message $msg" }
        if (@(Get-ChildItem -LiteralPath $dst -Force -Filter '.lsm-*.exe').Count -ne 0) { throw "Staging file remains $kind" }
        Record "PASS $kind refused altered copy and cleaned stage"
        [IO.File]::WriteAllBytes($global:probe,$clean)
        & $installer -NoPath -BinDir $dst
        if ((Get-FileHash -LiteralPath $binary).Hash -ne $hash) { throw "Invalid installed binary $kind" }
        Record "PASS $kind verified intact copy"
    }
    Record 'ALL PASSED'
} catch {
    Record "FAIL $_ $($_.ScriptStackTrace)"
    exit 1
}

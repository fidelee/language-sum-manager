[CmdletBinding()]
param(
    [string]$BinDir = (Join-Path $HOME '.local\bin'),
    [switch]$Setup,
    [switch]$NoPath,
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Use install.sh on macOS or Linux.' }
# IsPathRooted also accepts drive-relative paths such as C:bin.
if ($BinDir -notmatch '^(?:[a-zA-Z]:[\\/]|[\\/]{2}[^\\/]+[\\/][^\\/]+)' -or $BinDir -match "[;\r\n\u2018-\u201B]") {
    throw 'Choose an absolute -BinDir without semicolons or newlines.'
}
$BinDir = [IO.Path]::GetFullPath($BinDir)
$nativeCpu = $env:PROCESSOR_ARCHITEW6432
if (-not $nativeCpu) { $nativeCpu = $env:PROCESSOR_ARCHITECTURE }
switch ($nativeCpu) {
    'AMD64' { $target = 'x86_64-pc-windows-msvc' }
    'ARM64' { $target = 'aarch64-pc-windows-msvc' }
    default { throw 'A 64-bit Intel, AMD or ARM CPU is required.' }
}
$src = Join-Path $PSScriptRoot 'lsm.exe'
if (Test-Path -LiteralPath $src -PathType Leaf) {
    $declared = (Get-Content -LiteralPath (Join-Path $PSScriptRoot 'TARGET') -Raw).Trim()
    if ($declared -notin @($target, ($target -replace '-msvc$', '-gnullvm'))) { throw "Expected a distribution for $target" }
    $target = $declared
    $sum = (Get-Content -LiteralPath (Join-Path $PSScriptRoot 'SHA256SUMS') -Raw).Trim()
    if ($sum -notmatch '^([0-9A-Fa-f]{64})\s+lsm\.exe$') { throw 'Invalid SHA256SUMS file' }
    $expected = $Matches[1]
    if ((Get-FileHash -LiteralPath $src -Algorithm SHA256).Hash -ne $expected) { throw 'SHA-256 mismatch' }
} else {
    $root = Split-Path -Parent $PSScriptRoot
    if (-not (Test-Path -LiteralPath (Join-Path $root 'Cargo.lock'))) { throw 'Extract the entire source or binary archive.' }
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Install Rust from https://rustup.rs and Visual Studio C++ build tools.' }
    $build = Join-Path $root 'target'
    if ($env:CARGO_TARGET_DIR) { $build = $env:CARGO_TARGET_DIR }
    & cargo build --manifest-path (Join-Path $root 'Cargo.toml') --release --locked --bin lsm --target $target --target-dir $build
    if ($LASTEXITCODE -ne 0) { throw "Cargo failed. Check rustup target add $target, CMake and Visual Studio C++ build tools." }
    $src = Join-Path $build "$target\release\lsm.exe"
    $expected = (Get-FileHash -LiteralPath $src -Algorithm SHA256).Hash
}
[IO.Directory]::CreateDirectory($BinDir) | Out-Null
$dest = Join-Path $BinDir 'lsm.exe'
if (Test-Path -LiteralPath $dest) {
    $item = Get-Item -LiteralPath $dest -Force
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Refusing to overwrite $dest" }
    if (-not $Force -and (Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash -ne $expected) {
        throw "Existing $dest differs. Use -Force to replace it."
    }
}
$tmp = Join-Path $BinDir ('.lsm-' + [Guid]::NewGuid().ToString('N') + '.exe')
try {
    [IO.File]::Copy($src, $tmp, $false)
    if ((Get-FileHash -LiteralPath $tmp -Algorithm SHA256).Hash -ne $expected) {
        throw 'SHA-256 mismatch in staged executable'
    }
    & $tmp --version
    if ($LASTEXITCODE -ne 0) { throw 'New lsm failed to start.' }
    # PowerShell otherwise binds $null to an empty backup filename.
    if ([IO.File]::Exists($dest)) { [IO.File]::Replace($tmp, $dest, [NullString]::Value) }
    else { [IO.File]::Move($tmp, $dest) }
} finally {
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Force }
}
if (-not $NoPath) {
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($userPath -split ';') -notcontains $BinDir) {
        [Environment]::SetEnvironmentVariable('Path', ("$BinDir;$userPath").TrimEnd(';'), 'User')
    }
    if (($env:Path -split ';') -notcontains $BinDir) { $env:Path = "$BinDir;$env:Path" }
}
if ($Setup) {
    $startup = $PROFILE.CurrentUserCurrentHost
    [IO.Directory]::CreateDirectory((Split-Path -Parent $startup)) | Out-Null
    $marker = '# >>> language-sum-manager >>>'
    if (-not (Test-Path -LiteralPath $startup) -or -not (Select-String -LiteralPath $startup -SimpleMatch $marker -Quiet)) {
        $quoted = $dest.Replace("'", "''")
        $block = "`r`n$marker`r`nInvoke-Expression (& '$quoted' init powershell | Out-String)`r`n# <<< language-sum-manager <<<`r`n"
        Add-Content -LiteralPath $startup -Value $block -Encoding UTF8
    }
    Write-Host "Restart PowerShell to load $startup"
}
Write-Host "Installed $dest ($target)"
Write-Host 'In PowerShell, run Invoke-Expression (& lsm init powershell | Out-String)'
if (-not ($env:LSM_HOME -or $env:CI -or $env:LSM_NONINTERACTIVE) -and
    -not [Console]::IsInputRedirected -and -not [Console]::IsOutputRedirected -and
    -not ([Environment]::GetCommandLineArgs() -match '^-(?:NonI|NonInteractive)$')) {
    & $dest __setup-home
    if ($LASTEXITCODE -ne 0) { throw 'Could not configure the lsm data directory.' }
}

# Exercise both entry points offline. No network requests or real profile changes.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -AssemblyName System.Net.Http
$root = Split-Path -Parent $PSScriptRoot
$source = [IO.File]::ReadAllText((Join-Path $root 'install.ps1'))
$github = 'https://github.com/fidelee/language-sum-manager'
if (-not $source.Contains($github)) { throw 'Expected the public GitHub release origin' }
$lab = Join-Path ([IO.Path]::GetTempPath()) ('lsm-release-test-' + [Guid]::NewGuid().ToString('N'))
$oldOS = $env:OS
$oldCPU = $env:PROCESSOR_ARCHITECTURE
$oldNative = $env:PROCESSOR_ARCHITEW6432
$probe = @{ status = 200; version = '9.8.7'; via = 'pipe' }

function Get-MockResponse([Uri]$Uri) {
    $probe.count++
    $latest = "$github/releases/latest/download/SHA256SUMS"
    $pinned = "$github/releases/download/v$($probe.version)"
    $zipUrl = "$pinned/$($probe.stem).zip"
    $cdn = 'https://release-assets.githubusercontent.com/github-production-release-asset/abc?sig=example'
    $status = $probe.status
    $location = $null
    $body = [byte[]]@()
    if ($probe.redirect) {
        $status = 302
        $location = $probe.redirect
    } elseif ($probe.chain) {
        switch ($probe.count) {
            1 {
                if ($Uri.AbsoluteUri -cne $latest) { throw 'Wrong latest URL' }
                $status = 302
                $location = "/fidelee/language-sum-manager/releases/download/v$($probe.version)/SHA256SUMS"
            }
            2 {
                if ($Uri.AbsoluteUri -cne "$pinned/SHA256SUMS") { throw 'Relative redirect failed' }
                $status = 302
                $location = $cdn
            }
            3 {
                if ($Uri.AbsoluteUri -cne $cdn) { throw 'Wrong manifest CDN' }
                $body = [Text.Encoding]::UTF8.GetBytes($probe.sums)
            }
            4 {
                if ($Uri.AbsoluteUri -cne $zipUrl) { throw 'ZIP must be pinned to the resolved version' }
                $status = 307
                $location = $cdn
            }
            5 {
                if ($Uri.AbsoluteUri -cne $cdn) { throw 'Wrong ZIP CDN' }
                $body = $probe.bytes
            }
            default { throw 'Too many requests' }
        }
    } elseif ($probe.count -eq 1 -and $Uri.AbsoluteUri -ceq $latest) {
        $body = [Text.Encoding]::UTF8.GetBytes($probe.sums)
    } elseif ($probe.count -eq 2 -and $Uri.AbsoluteUri -ceq $zipUrl) {
        $body = $probe.bytes
    } else {
        throw "Unexpected request to $Uri"
    }
    $response = [Net.Http.HttpResponseMessage]::new([Net.HttpStatusCode]$status)
    if ($location) { $response.Headers.Location = [uri]::new($location, [UriKind]::RelativeOrAbsolute) }
    $response.Content = [Net.Http.ByteArrayContent]::new($body)
    if ($probe.badLength -and $probe.count -eq 2) {
        $response.Content.Headers.ContentLength = $body.Length + 1
    }
    if ($probe.noLength) { $response.Content.Headers.ContentLength = $null }
    return $response
}

function Test-LsmRequest($case, $expectedError = '', $count = 2) {
    $latency = [Runtime.GCSettings]::LatencyMode
    $probe.count = 0
    $probe.path = $null
    $probe.zipDir = $null
    $failure = ''
    $messages = ''
    try {
        if ($probe.via -eq 'wrapper') {
            $messages = & $wrapper -NoPath -Force -BinDir 'C:\LSM Tools' *>&1 | Out-String
        } elseif ($probe.via -eq 'direct') {
            $messages = & $entry -NoPath -Force -BinDir 'C:\LSM Tools' *>&1 | Out-String
        } else {
            $work = 'caller'
            $messages = [IO.File]::ReadAllText($entry) | Invoke-Expression *>&1 | Out-String
            if ($work -ne 'caller' -or (Get-Command Copy-LsmRelease -ErrorAction SilentlyContinue)) {
                throw 'Installer modified caller scope'
            }
        }
    } catch { $failure = $_.Exception.Message }
    if ([Runtime.GCSettings]::LatencyMode -ne $latency) { throw "$case changed caller GC mode" }
    if ($expectedError) {
        if ($failure -notlike "*$expectedError*" -or $messages -like '*mock-installed*' -or
            ($case -ne 'installer error' -and $probe.path)) { throw "$case got unexpected result $failure" }
    } elseif ($failure -or $messages -notlike '*mock-installed*') {
        throw "$case failed $failure"
    }
    if ($probe.count -ne $count) { throw "$case expected $count requests, got $($probe.count)" }
    if ($probe.zipDir -and [IO.Directory]::Exists($probe.zipDir)) { throw "$case left download files" }
    if ($probe.path -and [IO.Directory]::Exists($probe.path)) { throw 'Leftover installation files' }
    Write-Output "PASS $case"
}

try {
    [IO.Directory]::CreateDirectory((Join-Path $lab 'scripts')) | Out-Null
    $wrapper = Join-Path $lab 'scripts/install-release.ps1'
    $entry = Join-Path $lab 'install.ps1'
    Copy-Item -LiteralPath (Join-Path $root 'scripts/install-release.ps1') -Destination $wrapper
    $env:OS = 'Windows_NT'
    $env:PROCESSOR_ARCHITECTURE = 'AMD64'
    $env:PROCESSOR_ARCHITEW6432 = $null
    # Verify terminal formatting even when the test process is itself redirected.
    $progressFn = [scriptblock]::Create($source).Ast.Find({
        param($node)
        $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
            $node.Name -eq 'Write-LsmProgress'
    }, $true)
    if (-not $progressFn) { throw 'Expected an installer progress bar' }
    . ([scriptblock]::Create($progressFn.Extent.Text))
    function Get-ProgressFrame {
        $saved = [Console]::Error
        $sink = [IO.StringWriter]::new()
        try {
            [Console]::SetError($sink)
            Write-LsmProgress @args
            return $sink.ToString()
        } finally {
            [Console]::SetError($saved)
            $sink.Dispose()
        }
    }
    $half = Get-ProgressFrame 'lsm.zip' 5000000 10000000 1 80 'ansi' $false
    if (-not $half.Contains("$([char]27)[48;5;29m") -or -not $half.Contains("$([char]27)[48;5;235m") -or
        -not $half.Contains('50%')) { throw 'Expected a green half-filled bar' }
    $unknown = Get-ProgressFrame ('long' * 20) 10000 $null 1 42 'plain' $false
    if ($unknown.Length -gt 42 -or $unknown.Contains('%') -or $unknown.Contains([char]27) -or
        -not $unknown.Contains('###') -or -not $unknown.Contains('MB')) { throw 'Invalid plain bar' }
    $done = Get-ProgressFrame 'lsm.zip' 100 100 5 80 'plain' $true
    if (-not $done.Contains('100%') -or $done.Contains('-')) { throw 'Invalid completed bar' }
    if (-not [Console]::IsErrorRedirected) {
        $savedColor = [Console]::ForegroundColor
        $classic = Get-ProgressFrame ('long' * 20) 50 100 0 80 'console' $false
        if ($classic.Length -gt 80 -or -not $classic.Contains([char]0x2588) -or
            $classic.Contains([char]27) -or [Console]::ForegroundColor -ne $savedColor) {
            throw 'Console progress must restore color and fit the terminal'
        }
    }
    Write-Output 'PASS release download progress'
    $httpFn = [scriptblock]::Create($source).Ast.Find({
        param($node)
        $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
            $node.Name -eq 'New-LsmReleaseClient'
    }, $true)
    if (-not $httpFn) { throw 'Missing HTTP mock boundary' }
    $source = $source.Replace($httpFn.Extent.Text, @'
function New-LsmReleaseClient($Handler, [int]$Limit) {
    if ($Handler.AllowAutoRedirect -or $Handler.UseCookies -or $Handler.Credentials -or
        $Handler.UseDefaultCredentials) { throw 'Unsafe handler' }
    $mock = [PSCustomObject]@{ Limit = $Limit }
    $mock | Add-Member ScriptMethod Dispose {}
    $mock | Add-Member ScriptMethod SendAsync {
        param($request, $completion, $token)
        $expectedSeconds = if ($Destination -is [IO.FileStream]) { 3600 } else { 300 }
        if ($TimeoutSeconds -ne $expectedSeconds) { throw 'Incorrect release download deadline' }
        if ($probe.streaming -and ($completion -ne [Net.Http.HttpCompletionOption]::ResponseHeadersRead -or
            -not $token.CanBeCanceled)) { throw 'Buffered or unbounded HTTP download' }
        if ($probe.wine -and [Runtime.GCSettings]::LatencyMode -ne 'NoGCRegion') {
            throw 'Missing Wine ARM64 GC guard'
        }
        if ($request.Method.Method -ne 'GET' -or $request.Headers.Authorization -or
            $request.RequestUri.Scheme -ne 'https' -or $request.RequestUri.UserInfo) {
            throw 'Unsafe HTTP request'
        }
        $response = Get-MockResponse $request.RequestUri
        if ($request.RequestUri.AbsolutePath.EndsWith('.zip')) {
            if ($Destination -isnot [IO.FileStream]) { throw 'Expected a streamed ZIP' }
            $probe.zipDir = [IO.Path]::GetDirectoryName($Destination.Name)
            if ($probe.disconnect) {
                $response.Dispose()
                $pending = [Threading.Tasks.TaskCompletionSource[Net.Http.HttpResponseMessage]]::new()
                $pending.SetException([IO.IOException]::new('Connection interrupted'))
                return $pending.Task
            }
        }
        [Threading.Tasks.Task]::FromResult($response)
    }
    return $mock
}
'@)
    [IO.File]::WriteAllText($entry, $source)
    foreach ($target in 'x86_64-gnullvm','aarch64-gnullvm','aarch64-msvc') {
        $cpu, $abi = $target.Split('-')
        # Test native AMD64 and ARM64, and an x64 process on ARM64 Windows.
        $env:PROCESSOR_ARCHITECTURE = if ($target -eq 'aarch64-gnullvm') { 'ARM64' } else { 'AMD64' }
        $env:PROCESSOR_ARCHITEW6432 = if ($target -eq 'aarch64-msvc') { 'ARM64' } else { $null }
        $probe.stem = "lsm-$($probe.version)-$cpu-pc-windows-$abi"
        $inputDir = Join-Path $lab $target
        $pkg = Join-Path $inputDir $probe.stem
        [IO.Directory]::CreateDirectory($pkg) | Out-Null
        [IO.File]::WriteAllText((Join-Path $pkg 'install.ps1'), @'
param([switch]$Setup,[switch]$NoPath,[switch]$Force,[string]$BinDir)
$probe.path = Split-Path -Parent $PSScriptRoot
if (([IO.Directory]::GetFileSystemEntries($PSScriptRoot)).Count -ne 4) {
    throw 'The bootstrap extracted unnecessary distribution files'
}
if ($probe.failInstall) { throw 'mock install failed' }
if (-not $Setup) { throw 'Setup missing' }
if ($probe.via -eq 'pipe') {
    if ($NoPath -or $Force -or $BinDir) { throw 'Unexpected option' }
} elseif (-not ($NoPath -and $Force) -or $BinDir -cne 'C:\LSM Tools') { throw 'Option mismatch' }
'mock-installed'
'@)
        foreach ($member in 'lsm.exe','TARGET','SHA256SUMS') {
            [IO.File]::WriteAllText((Join-Path $pkg $member), 'fixture')
        }
        [IO.Directory]::CreateDirectory((Join-Path $pkg 'docs')) | Out-Null
        [IO.File]::WriteAllText((Join-Path $pkg 'docs/usage.md'), 'not needed by setup')
        $zip = "$inputDir.zip"
        [IO.Compression.ZipFile]::CreateFromDirectory($inputDir, $zip)
        $probe.bytes = [IO.File]::ReadAllBytes($zip)
        $validSum = (Get-FileHash -LiteralPath $zip).Hash + '  ' + $probe.stem + '.zip'
        $probe.sums = "$validSum.bak`r`n$validSum`r`n"
        if ($abi -eq 'gnullvm') { $probe.sums += $validSum.Replace('gnullvm', 'msvc') }
        foreach ($via in 'wrapper','direct','pipe') {
            $probe.via = $via
            Test-LsmRequest "$target $via latest release"
        }
    }
    $probe.chain = $true
    Test-LsmRequest 'relative, HTTPS CDN, version-pinned ZIP' '' 5
    $probe.chain = $false
    foreach ($redirect in 'http://github.com/download','https://reader:pass@github.com/download',
        'https://github.com.example.invalid/', 'https://other.invalid/') {
        $probe.redirect = $redirect
        Test-LsmRequest 'unsafe redirect' 'redirect' 1
    }
    $probe.redirect = 'https://github.com/loop'
    Test-LsmRequest 'redirect loop' 'redirect' 6
    $probe.redirect = $null
    $probe.status = 404
    Test-LsmRequest 'missing release' 'HTTP 404' 1
    $probe.status = 200
    $probe.streaming = $true
    $probe.disconnect = $true
    Test-LsmRequest 'HTTP task failure' 'Connection interrupted'
    $probe.disconnect = $false
    $probe.badLength = $true
    Test-LsmRequest 'truncated ZIP' 'Incomplete download'
    $probe.badLength = $false
    $probe.noLength = $true
    Test-LsmRequest 'no content length'
    $validManifest = $probe.sums
    $probe.sums = 'x' * (1MB + 1)
    Test-LsmRequest 'chunked manifest over limit' 'Download too large' 1
    $probe.noLength = $false
    Test-LsmRequest 'declared manifest over limit' 'Download too large' 1
    $probe.sums = $validManifest
    # Exercise the Wine guard on any Core test host, including nested callers.
    if ($PSVersionTable.PSEdition -eq 'Core') {
        $wineSource = $source.Replace('(Test-LsmWineArm64)', '($true)')
        $unavailable = $wineSource.Replace('[GC]::TryStartNoGCRegion(128MB, $true)', '$false')
        [IO.File]::WriteAllText($entry, $unavailable)
        Test-LsmRequest 'Wine ARM64 insufficient memory' 'reserve memory' 0
        [IO.File]::WriteAllText($entry, $wineSource)
        $probe.wine = $true
        Test-LsmRequest 'Wine ARM64 install'
        $probe.failInstall = $true
        Test-LsmRequest 'installer error' 'mock install failed'
        $probe.failInstall = $false
        if (-not [GC]::TryStartNoGCRegion(64MB)) { throw 'Could not create caller GC region' }
        try {
            Test-LsmRequest 'Wine ARM64 inside caller region'
        } finally { [GC]::EndNoGCRegion() }
        $probe.wine = $false
        [IO.File]::WriteAllText($entry, $source)
    }
    # A matching archive digest does not guarantee a complete installation kit.
    $originalBytes = $probe.bytes
    $originalSums = $probe.sums
    foreach ($case in 'Missing','Duplicate','Oversized') {
        $badZip = Join-Path $lab "$case.zip"
        [IO.File]::WriteAllBytes($badZip, $originalBytes)
        $archive = [IO.Compression.ZipFile]::Open($badZip, [IO.Compression.ZipArchiveMode]::Update)
        try {
            $member = $archive.Entries | Where-Object { $_.Name -ceq 'TARGET' }
            $memberPath = $member.FullName
            if ($case -ne 'Duplicate') { $member.Delete() }
            if ($case -ne 'Missing') {
                $extra = $archive.CreateEntry($memberPath)
                $contents = $extra.Open()
                try {
                    if ($case -eq 'Oversized') { $contents.Write([byte[]]::new(1MB + 1), 0, 1MB + 1) }
                } finally { $contents.Dispose() }
            }
        } finally { $archive.Dispose() }
        $probe.bytes = [IO.File]::ReadAllBytes($badZip)
        $probe.sums = (Get-FileHash -LiteralPath $badZip).Hash + '  ' + $probe.stem + '.zip'
        Test-LsmRequest "$case ZIP member" "$case ZIP member"
    }
    $probe.bytes = $originalBytes
    $probe.sums = $originalSums
    $probe.failInstall = $true
    Test-LsmRequest 'installer error' 'mock install failed'
    $probe.failInstall = $false
    $probe.bytes = [byte[]](0,1,2)
    Test-LsmRequest 'wrong ZIP' 'SHA-256 mismatch'
    $env:PROCESSOR_ARCHITEW6432 = 'x86'
    Test-LsmRequest 'unsupported CPU' '64-bit' 0
    $env:PROCESSOR_ARCHITEW6432 = 'ARM64'
    foreach ($badSum in @(
        "$validSum`n$validSum", "$validSum.bak", $validSum.Replace('.zip','.ZIP'),
        $validSum.Replace('9.8.7','../7'), $validSum.Replace('9.8.7','9.8.7-rc'),
        $validSum.Replace('9.8.7','9.8.7$(echo INJECTED)'),
        $validSum.Replace('9.8.7',('9.8.' + ('7' * 60))),
        $validSum.Replace('aarch64','x86_64'),
        ($validSum + "`n" + $validSum.Replace('9.8.7','10.0.0')),
        $validSum.Substring(1), 'invalid'
    )) {
        $probe.sums = $badSum
        Test-LsmRequest 'invalid or ambiguous checksum file' 'SHA256SUMS' 1
    }

    # Never run a real installer. Stop after extracting each locally available ZIP.
    $published = $source.Replace("& (Join-Path (Join-Path " + '$work $stem' + ") 'install.ps1') @options", @'
    $probe.path = $work
    $dir = Join-Path $work $stem
    if (-not ((Test-Path -LiteralPath (Join-Path $dir 'install.ps1')) -and
              (Test-Path -LiteralPath (Join-Path $dir 'lsm.exe')) -and
              (Test-Path -LiteralPath (Join-Path $dir 'SHA256SUMS')) -and
              (Test-Path -LiteralPath (Join-Path $dir 'TARGET')) -and
              ([IO.Directory]::GetFileSystemEntries($dir)).Count -eq 4 -and $options.Setup)) {
        throw 'Unexpected distribution layout'
    }
    'mock-installed'
'@)
    if ($published -eq $source) { throw 'Missing mock installation boundary' }
    [IO.File]::WriteAllText($entry, $published)
    $dist = Join-Path $root 'dist'
    if (Test-Path -LiteralPath (Join-Path $dist 'SHA256SUMS')) {
        $checksums = [IO.File]::ReadAllLines((Join-Path $dist 'SHA256SUMS'))
        foreach ($bundle in Get-ChildItem -LiteralPath $dist -Filter 'lsm-*-pc-windows-*.zip') {
            if ($bundle.BaseName -cnotmatch '^lsm-([0-9]+\.[0-9]+\.[0-9]+)-(aarch64|x86_64)-pc-windows-(gnullvm|msvc)$') { continue }
            $probe.version = $Matches[1]
            $env:PROCESSOR_ARCHITEW6432 = if ($Matches[2] -eq 'aarch64') { 'ARM64' } else { $null }
            $probe.stem = $bundle.BaseName
            $probe.sums = ($checksums | Where-Object { $_.EndsWith('  ' + $bundle.Name) }) -join "`n"
            $probe.bytes = [IO.File]::ReadAllBytes($bundle.FullName)
            Test-LsmRequest "$($bundle.Name) digest and extraction"
        }
    }
    'ALL PASSED'
} finally {
    $env:OS = $oldOS
    $env:PROCESSOR_ARCHITECTURE = $oldCPU
    $env:PROCESSOR_ARCHITEW6432 = $oldNative
    Remove-Item -LiteralPath $lab -Recurse -Force
}

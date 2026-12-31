# Run in a child scope even when piped into Invoke-Expression.
& {
    [CmdletBinding()]
    param(
        [string]$BinDir,
        [switch]$NoPath,
        [switch]$Force,
        # Keep named switches from the compatibility wrapper in one dictionary.
        [hashtable]$InstallOptions = @{}
    )
    $ErrorActionPreference = 'Stop'

    function New-LsmReleaseClient($Handler, [int]$Limit) {
        $client = [Net.Http.HttpClient]::new($Handler)
        $client.Timeout = [TimeSpan]::FromMinutes(5)
        $client.MaxResponseContentBufferSize = $Limit
        $client.DefaultRequestHeaders.UserAgent.ParseAdd('lsm-installer')
        return $client
    }

    function Write-LsmProgress($Label, $Bytes, $Length, $Tick, $Columns, $Style, $Done) {
        $known = $Length -gt 0 -and $Bytes -le $Length
        $amount = '[{0:F2} MB]' -f ($Bytes / 1e6)
        if ($known) {
            $percent = [Math]::Floor(100.0 * $Bytes / $Length)
            if (-not $Done -and $percent -eq 100) { $percent = 99 }
            $amount = '[{0:F2}/{1:F2} MB] {2,3}%' -f ($Bytes / 1e6), ($Length / 1e6), $percent
        }
        $room = $Columns - 5 - $amount.Length
        $limit = [Math]::Floor($room / 2)
        if ($Label.Length -gt $limit) { $Label = $Label.Substring(0, $limit - 3) + '...' }
        $width = [Math]::Min(28, $room - $Label.Length)
        $start = 0
        if ($Done) { $filled = $width }
        elseif ($known) { $filled = [Math]::Floor($percent * $width / 100) }
        else { $start = $Tick % ($width - 2); $filled = 3 }
        $end = $width - $start - $filled
        if ($Style -eq 'plain') {
            [Console]::Error.Write("`r[$Label] " + ('-' * $start) + ('#' * $filled) + ('-' * $end) + " $amount")
        } elseif ($Style -eq 'console') {
            # Wine consoles can count ANSI bytes as cells and wrap an otherwise short frame.
            $shade = [string][char]0x2591
            $solid = [string][char]0x2588
            $saved = [Console]::ForegroundColor
            try {
                [Console]::ForegroundColor = 'Cyan'
                [Console]::Error.Write("`r[$Label] ")
                [Console]::ForegroundColor = 'DarkGreen'
                [Console]::Error.Write(($shade * $start) + ($solid * $filled) + ($shade * $end))
                [Console]::ForegroundColor = 'Green'
                [Console]::Error.Write(" $amount")
            } finally { [Console]::ForegroundColor = $saved }
        } else {
            $esc = [char]27
            $track = "$esc[48;5;235m"
            [Console]::Error.Write("`r$esc[36m[$Label]$esc[0m $track" + (' ' * $start) +
                "$esc[48;5;29m" + (' ' * $filled) + $track + (' ' * $end) + "$esc[0m $esc[92m$amount$esc[0m")
        }
    }

    function Copy-LsmRelease([Uri]$Url, [int]$Limit, [IO.Stream]$Destination,
                             [int]$TimeoutSeconds, [string]$Label, [int]$Columns, [string]$Style) {
        # Windows PowerShell can otherwise follow a redirect to unencrypted HTTP.
        $handler = [Net.Http.HttpClientHandler]::new()
        $handler.AllowAutoRedirect = $false
        $handler.UseCookies = $false
        $handler.UseDefaultCredentials = $false
        $client = New-LsmReleaseClient $handler $Limit
        # HttpClient.Timeout covers headers. Bound the entire streamed transfer separately.
        $deadline = [Threading.CancellationTokenSource]::new([TimeSpan]::FromSeconds($TimeoutSeconds))
        try {
            $show = $Label -and $columns -ge 36
            if ($show) {
                Write-LsmProgress $Label 0 $null 0 $Columns $Style $false
                $tick = 0
                $timer = [Diagnostics.Stopwatch]::StartNew()
            }
            for ($hop = 0; $hop -le 5; $hop++) {
                if ($Url.Scheme -ne 'https' -or $Url.UserInfo -or -not $Url.IsDefaultPort -or
                    ($Url.Host -ne 'github.com' -and $Url.Host -notlike '*.githubusercontent.com')) {
                    throw 'Unsafe release redirect.'
                }
                $request = [Net.Http.HttpRequestMessage]::new([Net.Http.HttpMethod]::Get, $Url)
                $response = $null
                try {
                    $response = $client.SendAsync($request, [Net.Http.HttpCompletionOption]::ResponseHeadersRead,
                        $deadline.Token).GetAwaiter().GetResult()
                    $status = [int]$response.StatusCode
                    if ($status -eq 200) {
                        $length = $response.Content.Headers.ContentLength
                        if ($length -gt $Limit) { throw 'Download too large.' }
                        $body = $response.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
                        $buffer = [byte[]]::new(64KB)
                        $total = 0
                        while ($true) {
                            $read = $body.ReadAsync($buffer, 0, $buffer.Length, $deadline.Token).GetAwaiter().GetResult()
                            if (-not $read) { break }
                            $total += $read
                            if ($total -gt $Limit) { throw 'Download too large.' }
                            $Destination.Write($buffer, 0, $read)
                            if ($show -and $timer.ElapsedMilliseconds -ge 120) {
                                $tick++
                                Write-LsmProgress $Label $total $length $tick $Columns $Style $false
                                $timer.Restart()
                            }
                        }
                        if ($null -ne $length -and $total -ne $length) { throw 'Incomplete download.' }
                        if ($show) {
                            Write-LsmProgress $Label $total $length 0 $Columns $Style $true
                        }
                        return
                    }
                    if ($status -notin 301,302,303,307,308 -or -not $response.Headers.Location) {
                        throw "Release download failed (HTTP $status)."
                    }
                    $Url = [Uri]::new($Url, $response.Headers.Location)
                } finally {
                    if ($response) { $response.Dispose() }
                    $request.Dispose()
                }
            }
            throw 'Too many release redirects.'
        } finally {
            $deadline.Dispose()
            $client.Dispose()
            $handler.Dispose()
            if ($show) { [Console]::Error.WriteLine() }
        }
    }

    function Test-LsmWineArm64 {
        return $PSVersionTable.PSEdition -eq 'Core' -and $IsWindows -and
            [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -eq 'Arm64' -and
            (Test-Path -LiteralPath 'HKLM:\Software\Wine')
    }

    function Install-LsmRelease($arch, $options) {
        Add-Type -AssemblyName System.Net.Http
        $releases = 'https://github.com/fidelee/language-sum-manager/releases'
        $manifest = [IO.MemoryStream]::new()
        try {
            Copy-LsmRelease "$releases/latest/download/SHA256SUMS" 1MB $manifest 300
            $sums = [Text.Encoding]::UTF8.GetString($manifest.GetBuffer(), 0, $manifest.Length)
        } finally { $manifest.Dispose() }
        # Select one unambiguous package. Prefer GNU LLVM when both ABIs are available.
        foreach ($abi in 'gnullvm','msvc') {
            $pattern = '(?m)^(\S+)[ \t]+\*?(lsm-([0-9]+\.[0-9]+\.[0-9]+)-' + $arch + '-pc-windows-' + $abi + '\.zip)\r?$'
            $entries = [regex]::Matches($sums, $pattern)
            if ($entries.Count) { break }
        }
        if ($entries.Count -ne 1 -or $entries[0].Groups[1].Value -notmatch '\A[0-9a-fA-F]{64}\z' -or
            $entries[0].Groups[3].Value.Length -gt 63) {
            throw "Missing, invalid or duplicate SHA256SUMS entry for Windows $arch."
        }
        $expected = $entries[0].Groups[1].Value
        $file = $entries[0].Groups[2].Value
        $version = $entries[0].Groups[3].Value
        $stem = [IO.Path]::GetFileNameWithoutExtension($file)

        # Pin the ZIP to this manifest even if latest changes during installation.
        $columns = 0
        if ($Host.Name -eq 'ConsoleHost' -and $env:TERM -ne 'dumb' -and
            $null -eq $env:CI -and $null -eq $env:LSM_NONINTERACTIVE -and
            -not [Console]::IsOutputRedirected -and -not [Console]::IsErrorRedirected) {
            try { $columns = [Console]::WindowWidth } catch { $columns = 0 }
        }
        $style = 'plain'
        if ($columns -ge 36 -and $null -eq $env:NO_COLOR) {
            $style = 'console'
            if ($Host.UI.SupportsVirtualTerminal -and
                -not (Test-Path -LiteralPath 'HKLM:\Software\Wine' -ErrorAction SilentlyContinue)) {
                $style = 'ansi'
            }
        }
        if ($columns -lt 36) { Write-Host "Downloading $file" }
        Add-Type -AssemblyName System.IO.Compression
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $work = Join-Path ([IO.Path]::GetTempPath()) ('lsm-release-' + [Guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Path $work | Out-Null
        try {
            $dir = Join-Path $work $stem
            $required = @('install.ps1', 'TARGET', 'SHA256SUMS', 'lsm.exe')
            # Hash and extract the same exclusive file without keeping two ZIPs on the managed heap.
            $stream = [IO.FileStream]::new((Join-Path $work $file), [IO.FileMode]::CreateNew,
                [IO.FileAccess]::ReadWrite, [IO.FileShare]::None, 64KB, [IO.FileOptions]::DeleteOnClose)
            try {
                Copy-LsmRelease "$releases/download/v$version/$file" 32MB $stream 3600 $file $columns $style
                if ($columns -ge 36) { [Console]::Error.WriteLine('Verifying SHA-256...') }
                $stream.Position = 0
                $sha = [Security.Cryptography.SHA256]::Create()
                try {
                    $actual = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '')
                    if ($actual -ne $expected) { throw 'SHA-256 mismatch for the release ZIP.' }
                } finally { $sha.Dispose() }
                $stream.Position = 0
                if ($columns -ge 36) { [Console]::Error.WriteLine('Extracting...') }
                $zip = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Read)
                try {
                    $entries = @{}
                    foreach ($entry in $zip.Entries) {
                        $path = $entry.FullName.Replace('\', '/')
                        if (-not $path.StartsWith("$stem/", [StringComparison]::Ordinal)) { continue }
                        $leaf = $path.Substring($stem.Length + 1)
                        if ($leaf -cnotin $required) { continue }
                        if ($entries.ContainsKey($leaf)) { throw "Duplicate ZIP member: $leaf" }
                        $entries[$leaf] = $entry
                    }
                    [IO.Directory]::CreateDirectory($dir) | Out-Null
                    foreach ($member in $required) {
                        $entry = $entries[$member]
                        if (-not $entry) { throw "Missing ZIP member: $member" }
                        $limit = if ($member -eq 'lsm.exe') { 128MB } else { 1MB }
                        if ($entry.Length -gt $limit) { throw "Oversized ZIP member: $member" }
                        # Only constant filenames may become output paths.
                        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $dir $member))
                    }
                } finally { $zip.Dispose() }
            } finally {
                $stream.Dispose()
            }
            & (Join-Path (Join-Path $work $stem) 'install.ps1') @options
        } finally {
            [IO.Directory]::Delete($work, $true)
        }
    }

    if ($env:OS -ne 'Windows_NT') { throw 'Run this installer on Windows.' }
    $cpu = $env:PROCESSOR_ARCHITEW6432
    if (-not $cpu) { $cpu = $env:PROCESSOR_ARCHITECTURE }
    switch ($cpu) {
        'AMD64' { $arch = 'x86_64' }
        'ARM64' { $arch = 'aarch64' }
        default { throw 'A 64-bit Intel, AMD or ARM CPU is required.' }
    }

    $options = @{ Setup = $true }
    foreach ($key in 'BinDir', 'NoPath', 'Force') {
        if ($PSBoundParameters.ContainsKey($key)) { $options[$key] = $PSBoundParameters[$key] }
        elseif ($InstallOptions.ContainsKey($key)) { $options[$key] = $InstallOptions[$key] }
    }

    # Wine ARM64 can terminate CoreCLR when a GC interrupts a native wait.
    # Bound this to setup. Never end a region that belongs to the caller.
    $ownsRegion = $false
    try {
        if ((Test-LsmWineArm64) -and [Runtime.GCSettings]::LatencyMode -ne 'NoGCRegion') {
            $ownsRegion = [GC]::TryStartNoGCRegion(128MB, $true)
            if (-not $ownsRegion) {
                throw 'Wine ARM64 could not reserve memory for setup. Free memory and restart PowerShell, or use install.sh --wine.'
            }
        }
        Install-LsmRelease $arch $options
    } catch {
        # Surface .NET method failures as terminating errors even through irm | iex.
        throw $_.Exception
    } finally {
        if ($ownsRegion -and [Runtime.GCSettings]::LatencyMode -eq 'NoGCRegion') {
            [GC]::EndNoGCRegion()
        }
    }
} @args

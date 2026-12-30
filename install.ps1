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

    function Get-LsmReleaseBytes([Uri]$Url, [int]$Limit) {
        # Windows PowerShell can otherwise follow a redirect to unencrypted HTTP.
        $handler = [Net.Http.HttpClientHandler]::new()
        $handler.AllowAutoRedirect = $false
        $handler.UseCookies = $false
        $handler.UseDefaultCredentials = $false
        $client = New-LsmReleaseClient $handler $Limit
        try {
            for ($hop = 0; $hop -le 5; $hop++) {
                if ($Url.Scheme -ne 'https' -or $Url.UserInfo -or -not $Url.IsDefaultPort -or
                    ($Url.Host -ne 'github.com' -and $Url.Host -notlike '*.githubusercontent.com')) {
                    throw 'Unsafe release redirect.'
                }
                $request = [Net.Http.HttpRequestMessage]::new([Net.Http.HttpMethod]::Get, $Url)
                $response = $null
                try {
                    $response = $client.SendAsync($request).GetAwaiter().GetResult()
                    $status = [int]$response.StatusCode
                    if ($status -eq 200) {
                        return ,$response.Content.ReadAsByteArrayAsync().GetAwaiter().GetResult()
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
            $client.Dispose()
            $handler.Dispose()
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

    Add-Type -AssemblyName System.Net.Http
    $releases = 'https://github.com/fidelee/language-sum-manager/releases'
    $manifest = Get-LsmReleaseBytes "$releases/latest/download/SHA256SUMS" 1MB
    $sums = [Text.Encoding]::UTF8.GetString($manifest)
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
    Write-Host "Downloading $file"
    $bytes = Get-LsmReleaseBytes "$releases/download/v$version/$file" 32MB
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $actual = [BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-', '')
        if ($actual -ne $expected) { throw 'SHA-256 mismatch for the release ZIP.' }
    } finally {
        $sha.Dispose()
    }
    # Install from the verified bytes. Extracting docs and hundreds of notice
    # directories makes recursive cleanup unreliable under Wine on ARM64.
    $work = Join-Path ([IO.Path]::GetTempPath()) ('lsm-release-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $work | Out-Null
    try {
        $dir = Join-Path $work $stem
        $required = @('install.ps1', 'TARGET', 'SHA256SUMS', 'lsm.exe')
        $stream = [IO.MemoryStream]::new($bytes, $false)
        try {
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
        $options = @{ Setup = $true }
        foreach ($key in 'BinDir', 'NoPath', 'Force') {
            if ($PSBoundParameters.ContainsKey($key)) { $options[$key] = $PSBoundParameters[$key] }
            elseif ($InstallOptions.ContainsKey($key)) { $options[$key] = $InstallOptions[$key] }
        }
        & (Join-Path (Join-Path $work $stem) 'install.ps1') @options
    } finally {
        [IO.Directory]::Delete($work, $true)
    }
} @args

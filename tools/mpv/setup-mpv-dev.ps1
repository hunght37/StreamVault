[CmdletBinding()]
param(
    [switch]$Force
)

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$PinPath = Join-Path $PSScriptRoot 'windows-runtime-pin.json'
$Pin = Get-Content -Raw -Path $PinPath | ConvertFrom-Json

$VendorRoot = Join-Path $RepoRoot 'vendor\mpv-dev\64'
$CacheDir = Join-Path $RepoRoot 'vendor\mpv-dev\.cache'
$ExtractDir = Join-Path $CacheDir 'extracted'
$ArchivePath = Join-Path $CacheDir $Pin.asset.name
$ResourcesDir = Join-Path $RepoRoot 'src-tauri\resources'

New-Item -ItemType Directory -Force -Path $VendorRoot, $CacheDir, $ResourcesDir | Out-Null

function Get-LowerSha256([string]$Path) {
    return (Get-FileHash -Algorithm SHA256 -Path $Path).Hash.ToLowerInvariant()
}

$needDownload = $Force -or -not (Test-Path $ArchivePath)
if (-not $needDownload) {
    if ((Get-LowerSha256 $ArchivePath) -ne $Pin.asset.sha256) {
        Write-Warning "Cached archive checksum mismatch; re-downloading $($Pin.asset.name)"
        $needDownload = $true
    }
}

if ($needDownload) {
    Write-Host "Downloading $($Pin.asset.url)..."
    Invoke-WebRequest -Uri $Pin.asset.url -OutFile $ArchivePath -UseBasicParsing
}

$actualHash = Get-LowerSha256 $ArchivePath
if ($actualHash -ne $Pin.asset.sha256) {
    throw "SHA-256 verification failed for $($Pin.asset.name). Expected $($Pin.asset.sha256), got $actualHash"
}
Write-Host "Verified SHA-256: $actualHash"

if (Test-Path $ExtractDir) {
    Remove-Item -Recurse -Force $ExtractDir
}
New-Item -ItemType Directory -Force -Path $ExtractDir | Out-Null

$sevenZip = $null
$cmd7z = Get-Command '7z.exe' -ErrorAction SilentlyContinue
if ($cmd7z) {
    $sevenZip = $cmd7z.Source
} elseif (Test-Path 'C:\Program Files\7-Zip\7z.exe') {
    $sevenZip = 'C:\Program Files\7-Zip\7z.exe'
}

if ($sevenZip) {
    Write-Host "Extracting archive with 7z: $sevenZip"
    & $sevenZip x -y "-o$ExtractDir" $ArchivePath | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "7z extraction failed with exit code $LASTEXITCODE" }
} else {
    $tarExe = 'C:\WINDOWS\system32\tar.exe'
    if (-not (Test-Path $tarExe)) {
        $tarCmd = Get-Command 'tar.exe' -ErrorAction Stop
        $tarExe = $tarCmd.Source
    }
    Write-Host "Extracting archive with bsdtar: $tarExe"
    & $tarExe -xf $ArchivePath -C $ExtractDir
    if ($LASTEXITCODE -ne 0) { throw "tar extraction failed with exit code $LASTEXITCODE" }
}

$dllFile = Get-ChildItem -Path $ExtractDir -Recurse -Filter 'libmpv-2.dll' | Select-Object -First 1
if (-not $dllFile) {
    throw "libmpv-2.dll not found in extracted archive $ExtractDir"
}

$includeHeader = Get-ChildItem -Path $ExtractDir -Recurse -Filter 'client.h' | Where-Object { $_.Directory.Name -eq 'mpv' } | Select-Object -First 1
if (-not $includeHeader) {
    throw "include/mpv/client.h not found in extracted archive $ExtractDir"
}

$TargetIncludeMpv = Join-Path $VendorRoot 'include\mpv'
New-Item -ItemType Directory -Force -Path $TargetIncludeMpv | Out-Null
Copy-Item -Path (Join-Path $includeHeader.Directory.FullName '*.h') -Destination $TargetIncludeMpv -Force
Copy-Item -Path $dllFile.FullName -Destination (Join-Path $VendorRoot 'libmpv-2.dll') -Force

foreach ($ext in @('*.def', '*.lib', '*.dll.a')) {
    Get-ChildItem -Path $ExtractDir -Recurse -Filter $ext | ForEach-Object {
        Copy-Item -Path $_.FullName -Destination (Join-Path $VendorRoot $_.Name) -Force
    }
}

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) {
    throw "vswhere.exe not found at $vswhere"
}
$vsInstallPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vsInstallPath) {
    throw "Visual Studio C++ x64 BuildTools not found via vswhere.exe"
}
$msvcRoot = Join-Path $vsInstallPath 'VC\Tools\MSVC'
$libExe = Get-ChildItem -Path $msvcRoot -Recurse -Filter 'lib.exe' | Where-Object { $_.FullName -match '\\bin\\Hostx64\\x64\\lib\.exe$' } | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $libExe) {
    throw "MSVC Hostx64\x64 lib.exe not found under $msvcRoot"
}
$dumpbinExe = Join-Path $libExe.Directory.FullName 'dumpbin.exe'

$TargetLib = Join-Path $VendorRoot 'mpv.lib'
$TargetDll = Join-Path $VendorRoot 'libmpv-2.dll'
$DefCandidate = Get-ChildItem -Path $VendorRoot -Filter '*.def' | Where-Object { $_.Name -in @('mpv.def', 'libmpv.def', 'libmpv-2.def') } | Select-Object -First 1

if ($DefCandidate) {
    Write-Host "Generating mpv.lib from $($DefCandidate.Name) via $($libExe.FullName)"
    & $libExe.FullName /nologo "/def:$($DefCandidate.FullName)" /name:libmpv-2.dll "/out:$TargetLib" /MACHINE:X64
    if ($LASTEXITCODE -ne 0) { throw "lib.exe failed with exit code $LASTEXITCODE" }
} else {
    $ExistingLib = Get-ChildItem -Path $VendorRoot -Filter '*.lib' | Where-Object { $_.Name -in @('mpv.lib', 'libmpv.lib') } | Select-Object -First 1
    if ($ExistingLib -and $ExistingLib.Name -ne 'mpv.lib') {
        Copy-Item -Path $ExistingLib.FullName -Destination $TargetLib -Force
    } elseif (-not $ExistingLib) {
        if (-not (Test-Path $dumpbinExe)) {
            throw "Neither mpv.def nor dumpbin.exe available to generate mpv.lib"
        }
        Write-Host "Generating mpv.def from dumpbin /exports libmpv-2.dll"
        $exportsRaw = & $dumpbinExe /nologo /exports $TargetDll
        $symbols = @()
        foreach ($line in $exportsRaw) {
            if ($line -match '^\s*\d+\s+[0-9A-Fa-f]+\s+[0-9A-Fa-f]+\s+(mpv_[A-Za-z0-9_]+)\b') {
                $symbols += $Matches[1]
            }
        }
        if ($symbols.Count -eq 0) {
            throw "Failed to parse mpv_* exports from $TargetDll"
        }
        $GeneratedDef = Join-Path $VendorRoot 'mpv.def'
        @('LIBRARY libmpv-2.dll', 'EXPORTS') + $symbols | Set-Content -Path $GeneratedDef -Encoding ASCII
        & $libExe.FullName /nologo "/def:$GeneratedDef" /name:libmpv-2.dll "/out:$TargetLib" /MACHINE:X64
        if ($LASTEXITCODE -ne 0) { throw "lib.exe failed with exit code $LASTEXITCODE" }
    }
}

Copy-Item -Path $TargetDll -Destination (Join-Path $ResourcesDir 'libmpv-2.dll') -Force

$CacertDest = Join-Path $ResourcesDir 'cacert.pem'
if ($Force -or -not (Test-Path $CacertDest) -or (Get-Item $CacertDest).Length -eq 0) {
    Write-Host "Downloading Mozilla CA bundle to $CacertDest..."
    Invoke-WebRequest -Uri 'https://curl.se/ca/cacert.pem' -OutFile $CacertDest -UseBasicParsing
}

Write-Host "Windows MPV runtime setup complete:"
Write-Host "  mpv.lib:     $TargetLib"
Write-Host "  libmpv-2.dll: $(Join-Path $ResourcesDir 'libmpv-2.dll')"
Write-Host "  cacert.pem:  $CacertDest"

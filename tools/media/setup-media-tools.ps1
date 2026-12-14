[CmdletBinding()]
param(
    [switch]$DownloadNm3u8dlRe,
    [switch]$StageFfmpegFromPath
)

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Pin = Get-Content -Raw -Path (Join-Path $PSScriptRoot 'media-tools-pin.json') | ConvertFrom-Json
$BinariesDir = Join-Path $RepoRoot 'src-tauri\binaries'
$CacheDir = Join-Path $RepoRoot 'vendor\media-tools\.cache'
New-Item -ItemType Directory -Force -Path $BinariesDir, $CacheDir | Out-Null

function Expand-ArchiveAuto([string]$Archive, [string]$Dest) {
    if (Test-Path $Dest) { Remove-Item -Recurse -Force $Dest }
    New-Item -ItemType Directory -Force -Path $Dest | Out-Null

    $cmd7z = Get-Command '7z.exe' -ErrorAction SilentlyContinue
    $exe7z = if ($cmd7z) { $cmd7z.Source } elseif (Test-Path 'C:\Program Files\7-Zip\7z.exe') { 'C:\Program Files\7-Zip\7z.exe' } else { $null }
    if ($exe7z) {
        & $exe7z x -y "-o$Dest" $Archive | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "7z failed with $LASTEXITCODE" }
        return
    }
    $tarExe = 'C:\WINDOWS\system32\tar.exe'
    & $tarExe -xf $Archive -C $Dest
    if ($LASTEXITCODE -ne 0) { throw "tar.exe failed with $LASTEXITCODE" }
}

if ($DownloadNm3u8dlRe) {
    $tool = $Pin.tools.'N_m3u8DL-RE'
    $zipPath = Join-Path $CacheDir $tool.assetName
    if (-not (Test-Path $zipPath)) {
        Write-Host "Downloading $($tool.url)..."
        Invoke-WebRequest -Uri $tool.url -OutFile $zipPath -UseBasicParsing
    }
    $extractDir = Join-Path $CacheDir 'n_m3u8dl_re'
    Expand-ArchiveAuto $zipPath $extractDir
    $exe = Get-ChildItem -Path $extractDir -Recurse -Filter $tool.binaryName | Select-Object -First 1
    if (-not $exe) { throw "$($tool.binaryName) not found inside $($tool.assetName)" }
    Copy-Item -Path $exe.FullName -Destination (Join-Path $BinariesDir $tool.tauriExternalBinName) -Force
    Write-Host "Staged $($tool.tauriExternalBinName)"
}

if ($StageFfmpegFromPath) {
    $ff = Get-Command 'ffmpeg.exe' -ErrorAction Stop
    $dest = Join-Path $BinariesDir $Pin.tools.ffmpeg.tauriExternalBinName
    Copy-Item -Path $ff.Source -Destination $dest -Force
    Write-Host "Staged $dest from $($ff.Source)"
}

if (-not $DownloadNm3u8dlRe -and -not $StageFfmpegFromPath) {
    Write-Host "Media tools pin loaded. Pass -DownloadNm3u8dlRe and/or -StageFfmpegFromPath to stage release sidecars into src-tauri/binaries/."
}

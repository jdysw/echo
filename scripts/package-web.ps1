#requires -Version 7.0
# 发布时单独生成浏览器扩展。可选生成便携版，宿主及其注册文件跟随桌面程序更新。
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^[0-9A-Za-z.+-]+$')][string]$Version,
    [string]$OutputDir = (Join-Path $PSScriptRoot '..\dist'),
    [string]$PortableBin
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$web = Join-Path $root 'extensions\echo-web'
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

function Write-EchoArchive([string]$Name, [System.Collections.IDictionary]$Files) {
    foreach ($source in $Files.Values) {
        if (!(Test-Path -LiteralPath $source -PathType Leaf)) { throw "缺少打包文件 $source" }
    }
    $path = Join-Path $OutputDir $Name
    $stream = [IO.File]::Create($path)
    try {
        $zip = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($item in $Files.GetEnumerator()) {
                [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $item.Value, $item.Key)
            }
        } finally { $zip.Dispose() }
    } finally { $stream.Dispose() }
    Write-Host "已生成 $path"
}

$files = [ordered]@{'echo-web/README.md' = Join-Path $web 'README.md'}
foreach ($browser in 'chromium', 'firefox') {
    $files["echo-web/$browser/manifest.json"] = Join-Path $web "$browser/manifest.json"
    foreach ($shared in 'background.js','LICENSE') {
        $files["echo-web/$browser/$shared"] = Join-Path $web "chromium/$shared"
    }
}
Write-EchoArchive "Echo-Web-$Version.zip" $files

if ($PortableBin) {
    $desktop = [ordered]@{'THIRD-PARTY-NOTICES.txt' = Join-Path $root 'installer/THIRD-PARTY-NOTICES.txt'}
    foreach ($exe in 'Echo.exe','EchoDaemon.exe','EchoBrowserHost.exe') {
        $desktop[$exe] = Join-Path $PortableBin $exe
    }
    foreach ($file in 'Register.ps1','chromium.json','firefox.json') {
        $desktop["echo-web/$file"] = Join-Path $web $file
    }
    Write-EchoArchive "Echo-personal-$Version-x64.zip" $desktop
}

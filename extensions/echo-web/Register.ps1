#requires -Version 7.0
[CmdletBinding(SupportsShouldProcess)]
param([switch]$Unregister)
$ErrorActionPreference = 'Stop'
if (!$Unregister -and !(Test-Path -LiteralPath (Join-Path $PSScriptRoot '..\EchoBrowserHost.exe'))) {
    throw '请在解压后的 Echo 安装目录中运行脚本。'
}
$keys = @{
    'Google\Chrome' = 'chromium'
    'Microsoft\Edge' = 'chromium'
    'Mozilla' = 'firefox'
}
foreach ($key in $keys.Keys) {
    $path = "HKCU:\Software\$key\NativeMessagingHosts\com.jdysw.echo"
    $manifest = Join-Path $PSScriptRoot ($keys[$key] + '.json')
    if ($Unregister) {
        if ((Test-Path -LiteralPath $path) -and ((Get-Item -LiteralPath $path).GetValue('') -eq $manifest) -and $PSCmdlet.ShouldProcess($path,'注销 Echo')) {
            Remove-Item -LiteralPath $path
        }
    } elseif ($PSCmdlet.ShouldProcess($path,'注册 Echo')) {
        if (!(Test-Path -LiteralPath $path)) { New-Item -Path $path -Force | Out-Null }
        Set-Item -LiteralPath $path -Value $manifest
    }
}

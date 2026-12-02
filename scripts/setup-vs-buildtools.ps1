# LiteDo 在 Windows 上的编译环境：Visual Studio 2022 生成工具里的 C++ 生成工具和 Windows SDK。
#
#   只下载离线包（不需要管理员）：
#     powershell -ExecutionPolicy Bypass -File scripts\setup-vs-buildtools.ps1 -Download
#   下载并安装（会弹一次管理员授权）：
#     powershell -ExecutionPolicy Bypass -File scripts\setup-vs-buildtools.ps1
#
# 装在哪由 -DownloadDir 和 -InstallDir 决定。只有 Windows SDK 的位置是微软写死在 C 盘的，改不了。

param(
    [string]$DownloadDir = (Join-Path $env:LOCALAPPDATA 'LiteDo\vs'),
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\VS2022BuildTools'),
    [switch]$Download,
    # 管理员授权被取消或超时后，隔一会儿再弹几次
    [int]$UacRetries = 2
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$workload = @(
    '--add', 'Microsoft.VisualStudio.Workload.VCTools',
    '--add', 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64',
    '--add', 'Microsoft.VisualStudio.Component.Windows11SDK.22621'
)

New-Item -ItemType Directory -Force -Path $DownloadDir | Out-Null
$layout = Join-Path $DownloadDir 'layout'
$bootstrapper = Join-Path $layout 'vs_BuildTools.exe'

if (-not (Test-Path $bootstrapper)) {
    $online = Join-Path $DownloadDir 'vs_BuildTools.exe'
    if (-not (Test-Path $online)) {
        Write-Host '下载 Visual Studio 安装器…'
        $response = Invoke-WebRequest -Uri 'https://aka.ms/vs/17/release/vs_BuildTools.exe' -OutFile $online -PassThru
        # 微软的下载地址里带着文件的 SHA256，用它核对下载是否完整。
        $expected = ($response.BaseResponse.ResponseUri.AbsoluteUri -split '/')[-2]
        $actual = (Get-FileHash -Algorithm SHA256 $online).Hash.ToLower()
        if ($expected -notmatch '^[0-9a-f]{64}$' -or $actual -ne $expected) {
            Remove-Item $online
            throw "安装器校验失败（$actual），已删除，请重新运行。"
        }
    }
    Write-Host "下载离线安装包到 $layout…"
    $download = Start-Process -FilePath $online `
        -ArgumentList (@('--layout', $layout, '--lang', 'en-US', '--quiet', '--wait', '--norestart') + $workload) `
        -Wait -PassThru
    if ($download.ExitCode -ne 0) { throw "下载离线包失败，退出码 $($download.ExitCode)" }
}
if ($Download) {
    Write-Host "离线包在 $layout"
    exit 0
}

Write-Host "安装到 $InstallDir…"
$arguments = @('--passive', '--wait', '--norestart', '--nocache', '--installPath', $InstallDir) + $workload
for ($attempt = 0; ; $attempt++) {
    try {
        $install = Start-Process -FilePath $bootstrapper -ArgumentList $arguments -Verb RunAs -Wait -PassThru
        break
    } catch {
        $message = "$($_.Exception.Message) $($_.Exception.InnerException.Message)"
        if ($message -notmatch 'canceled|cancelled|取消' -or $attempt -ge $UacRetries) { throw }
        Write-Host '管理员授权被取消或超时，90 秒后再试一次…'
        Start-Sleep -Seconds 90
    }
}
if ($install.ExitCode -ne 0 -and $install.ExitCode -ne 3010) {
    throw "安装失败，退出码 $($install.ExitCode)"
}
Write-Host '安装完成。'

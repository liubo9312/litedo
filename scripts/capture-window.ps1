# 把程序的某个窗口截成 PNG，用来对照和检查界面。
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts\capture-window.ps1 -Out 截图.png
#   -ProcessName  进程名，默认 litedo
#   -Title        按窗口标题选窗口（比如 日历视图）；不写就是进程的主窗口
#   -Wait         截图前等待的毫秒数，默认 600
#   -Screen       从屏幕复制。能看出真实的透明和模糊效果，但程序被别的窗口挡住时截到的是前面的窗口

param(
    [string]$ProcessName = 'litedo',
    [string]$Out = 'shot.png',
    [string]$Title = '',
    [int]$Wait = 600,
    [switch]$Screen
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

if (-not ('LiteDoCapture.Native' -as [type])) {
    Add-Type @"
using System;
using System.Runtime.InteropServices;
namespace LiteDoCapture {
    public delegate bool EnumCallback(IntPtr h, IntPtr l);
    public static class Native {
        [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
        [DllImport("user32.dll")] public static extern bool EnumWindows(EnumCallback cb, IntPtr l);
        [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
        [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
        [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
        [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
        [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
        [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
        [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RECT r, int size);
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
}
[LiteDoCapture.Native]::SetProcessDPIAware() | Out-Null

$processIds = @(Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | ForEach-Object { [uint32]$_.Id })
if (-not $processIds.Count) { Write-Error "找不到进程 $ProcessName"; exit 1 }

$script:found = [IntPtr]::Zero
$callback = [LiteDoCapture.EnumCallback]{
    param($handle, $lparam)
    $owner = [uint32]0
    [void][LiteDoCapture.Native]::GetWindowThreadProcessId($handle, [ref]$owner)
    if ($processIds -contains $owner -and [LiteDoCapture.Native]::IsWindowVisible($handle)) {
        $text = New-Object System.Text.StringBuilder 256
        [void][LiteDoCapture.Native]::GetWindowText($handle, $text, 256)
        if ($Title -eq '' -or $text.ToString() -eq $Title) { $script:found = $handle; return $false }
    }
    return $true
}
[void][LiteDoCapture.Native]::EnumWindows($callback, [IntPtr]::Zero)
$handle = $script:found
if ($handle -eq [IntPtr]::Zero) { Write-Error "找不到 $ProcessName 的窗口（标题：$Title）"; exit 1 }

if ([LiteDoCapture.Native]::IsIconic($handle)) { [void][LiteDoCapture.Native]::ShowWindow($handle, 9) }
if ($Screen) { [void][LiteDoCapture.Native]::SetForegroundWindow($handle) }
Start-Sleep -Milliseconds $Wait

# DWMWA_EXTENDED_FRAME_BOUNDS = 9：不含看不见的阴影边框
$rect = New-Object LiteDoCapture.RECT
[void][LiteDoCapture.Native]::DwmGetWindowAttribute($handle, 9, [ref]$rect, 16)
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top

$bitmap = New-Object System.Drawing.Bitmap $width, $height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
if ($Screen) {
    $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
} else {
    # PW_RENDERFULLCONTENT = 2：连同 DirectComposition 的内容一起画，WebView2 才截得到
    $hdc = $graphics.GetHdc()
    [void][LiteDoCapture.Native]::PrintWindow($handle, $hdc, 2)
    $graphics.ReleaseHdc($hdc)
}
$bitmap.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$bitmap.Dispose()
"$width x $height at $($rect.Left),$($rect.Top) -> $Out"

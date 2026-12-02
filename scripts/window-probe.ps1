# 查看或改变 LiteDo 某个窗口的状态，用来验证置顶、隐藏、位置记忆、贴边这些行为。
#
# 用法：powershell -ExecutionPolicy Bypass -File scripts\window-probe.ps1 <动作> [-Title 窗口标题]
#   state          打印：是否可见、是否置顶、内容区的位置和大小（物理像素）
#   move X Y       把窗口外框移到某个位置（模拟拖动）
#   size W H       把内容区改成某个大小（模拟拖边角，W 和 H 要写成 -W .. -H ..）
#
# -Title 按标题选窗口，比如 "日历视图"；不写就是进程的主窗口。

param(
    [Parameter(Mandatory = $true, Position = 0)]
    [ValidateSet('state', 'move', 'size')]
    [string]$Action,
    [Parameter(Position = 1)]
    [int]$X = 0,
    [Parameter(Position = 2)]
    [int]$Y = 0,
    [int]$W = 0,
    [int]$H = 0,
    [string]$Title = '',
    [string]$ProcessName = 'litedo'
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
if (-not ('LiteDoProbe.Native' -as [type])) {
    Add-Type @"
using System;
using System.Runtime.InteropServices;
namespace LiteDoProbe {
    public delegate bool EnumCallback(IntPtr h, IntPtr l);
    public static class Native {
        [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
        [DllImport("user32.dll")] public static extern bool EnumWindows(EnumCallback cb, IntPtr l);
        [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
        [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
        [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
        [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
        [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
        [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
        [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int index);
        [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
        [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref System.Drawing.Point p);
        [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
}
"@ -ReferencedAssemblies System.Drawing
}

function Find-Window {
    $processIds = @(Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | ForEach-Object { [uint32]$_.Id })
    if (-not $processIds.Count) { return [IntPtr]::Zero }
    if ($Title -eq '') {
        # 不按标题找时，枚举进程的可见顶层窗口，挑类名是“Tauri Window”里面积最大的那一个。
        # 进程的 MainWindowHandle 可能是托盘或单例辅助窗口（标题带 com.litedo.app-siw 之类），不能直接用。
        $script:probeBest = [IntPtr]::Zero
        $script:probeBestArea = 0
        $callback = [LiteDoProbe.EnumCallback]{
            param($handle, $lparam)
            $owner = [uint32]0
            [void][LiteDoProbe.Native]::GetWindowThreadProcessId($handle, [ref]$owner)
            if ($processIds -contains $owner -and [LiteDoProbe.Native]::IsWindowVisible($handle)) {
                $class = New-Object System.Text.StringBuilder 256
                [void][LiteDoProbe.Native]::GetClassName($handle, $class, 256)
                if ($class.ToString() -eq 'Tauri Window') {
                    $rect = New-Object LiteDoProbe.RECT
                    [void][LiteDoProbe.Native]::GetWindowRect($handle, [ref]$rect)
                    $area = [int64]($rect.Right - $rect.Left) * [int64]($rect.Bottom - $rect.Top)
                    # 最小化窗口停在 -32000，尺寸也小，靠面积就能排除
                    if ($area -gt $script:probeBestArea) { $script:probeBest = $handle; $script:probeBestArea = $area }
                }
            }
            return $true
        }
        [void][LiteDoProbe.Native]::EnumWindows($callback, [IntPtr]::Zero)
        return $script:probeBest
    }
    $script:probeFound = [IntPtr]::Zero
    $callback = [LiteDoProbe.EnumCallback]{
        param($handle, $lparam)
        $owner = [uint32]0
        [void][LiteDoProbe.Native]::GetWindowThreadProcessId($handle, [ref]$owner)
        if ($processIds -contains $owner) {
            $text = New-Object System.Text.StringBuilder 256
            [void][LiteDoProbe.Native]::GetWindowText($handle, $text, 256)
            if ($text.ToString() -eq $Title) {
                # 优先可见的窗口；目标本来就可能是隐藏状态（比如刚点了关闭的日历）
                if (-not $script:probeFound -or -not [LiteDoProbe.Native]::IsWindowVisible($script:probeFound)) {
                    $script:probeFound = $handle
                    if ([LiteDoProbe.Native]::IsWindowVisible($handle)) { return $false }
                }
            }
        }
        return $true
    }
    [void][LiteDoProbe.Native]::EnumWindows($callback, [IntPtr]::Zero)
    return $script:probeFound
}

function Get-State($handle) {
    $client = New-Object LiteDoProbe.RECT
    [void][LiteDoProbe.Native]::GetClientRect($handle, [ref]$client)
    $point = New-Object System.Drawing.Point(0, 0)
    [void][LiteDoProbe.Native]::ClientToScreen($handle, [ref]$point)
    $extended = [int64][LiteDoProbe.Native]::GetWindowLongPtr($handle, -20)
    [pscustomobject]@{
        Visible = [LiteDoProbe.Native]::IsWindowVisible($handle)
        TopMost = ($extended -band 0x8) -ne 0
        Maximized = [LiteDoProbe.Native]::IsZoomed($handle)
        X       = $point.X
        Y       = $point.Y
        Width   = $client.Right - $client.Left
        Height  = $client.Bottom - $client.Top
    }
}

[LiteDoProbe.Native]::SetProcessDPIAware() | Out-Null
$handle = Find-Window
if ($handle -eq [IntPtr]::Zero) { Write-Output "no window for $ProcessName (title: $Title)"; exit 1 }

if ($Action -eq 'move') {
    # SWP_NOSIZE 0x1 | SWP_NOZORDER 0x4 | SWP_NOACTIVATE 0x10
    [void][LiteDoProbe.Native]::SetWindowPos($handle, [IntPtr]::Zero, $X, $Y, 0, 0, 0x15)
}
if ($Action -eq 'size') {
    # SWP_NOMOVE 0x2 | SWP_NOZORDER 0x4 | SWP_NOACTIVATE 0x10
    [void][LiteDoProbe.Native]::SetWindowPos($handle, [IntPtr]::Zero, 0, 0, $W, $H, 0x16)
}
Start-Sleep -Milliseconds 300
$state = Get-State $handle
"visible=$($state.Visible) topmost=$($state.TopMost) maximized=$($state.Maximized) client=$($state.X),$($state.Y) $($state.Width)x$($state.Height)"

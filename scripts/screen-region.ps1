# 把屏幕的一块区域截成 PNG 并放大，用来看任务栏、托盘里的图标。
# 用法：powershell -ExecutionPolicy Bypass -File screen-region.ps1 -Out x.png -X 0 -Y 0 -W 400 -H 56 [-Scale 3]
param(
    [string]$Out = 'region.png',
    [int]$X = 0,
    [int]$Y = 0,
    [int]$W = 400,
    [int]$H = 56,
    [int]$Scale = 1
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
if (-not ('LiteDoRegion.Native' -as [type])) {
    Add-Type @"
using System;
using System.Runtime.InteropServices;
namespace LiteDoRegion {
    public static class Native {
        [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
        [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
    }
}
"@
}
[LiteDoRegion.Native]::SetProcessDPIAware() | Out-Null
if ($X -lt 0) { $X = [LiteDoRegion.Native]::GetSystemMetrics(0) + $X }
if ($Y -lt 0) { $Y = [LiteDoRegion.Native]::GetSystemMetrics(1) + $Y }

$bitmap = New-Object System.Drawing.Bitmap $W, $H
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($X, $Y, 0, 0, $bitmap.Size)
$graphics.Dispose()
if ($Scale -gt 1) {
    $big = New-Object System.Drawing.Bitmap ($W * $Scale), ($H * $Scale)
    $g2 = [System.Drawing.Graphics]::FromImage($big)
    $g2.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
    $g2.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
    $g2.DrawImage($bitmap, 0, 0, $W * $Scale, $H * $Scale)
    $g2.Dispose()
    $bitmap.Dispose()
    $bitmap = $big
}
$bitmap.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bitmap.Dispose()
"region ${W}x${H} at $X,$Y scale $Scale -> $Out"

# Save the client area of a K-SG window as PNG, even when other windows cover it.
param([Parameter(Mandatory)][int]$ProcessId, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class ReviewWindow {
    public struct Box { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr window, out Box box);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window, IntPtr target, uint flags);
}
"@
[void][ReviewWindow]::SetProcessDPIAware()
$window = (Get-Process -Id $ProcessId).MainWindowHandle
if ($window -eq [IntPtr]::Zero) { throw 'No window found' }
$box = New-Object ReviewWindow+Box
[void][ReviewWindow]::GetClientRect($window, [ref]$box)
$image = New-Object System.Drawing.Bitmap $box.Right, $box.Bottom
$canvas = [System.Drawing.Graphics]::FromImage($image)
$target = $canvas.GetHdc()
# 1: client area only, 2: include content drawn by the GPU
$ok = [ReviewWindow]::PrintWindow($window, $target, 3)
$canvas.ReleaseHdc($target)
if (-not $ok) { throw 'PrintWindow failed' }
$image.Save([IO.Path]::GetFullPath((Join-Path (Get-Location) $Out)), [System.Drawing.Imaging.ImageFormat]::Png)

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
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int w, int h, uint flags);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window, IntPtr target, uint flags);
}
"@
[void][ReviewWindow]::SetProcessDPIAware()
$window = (Get-Process -Id $ProcessId).MainWindowHandle
if ($window -eq [IntPtr]::Zero) { throw 'No window found' }
if ([ReviewWindow]::IsIconic($window)) {
    # A minimized window has no content. Restore it without focus (4), behind
    # all others (1), keeping its size, position and activation (0x13).
    [void][ReviewWindow]::ShowWindow($window, 4)
    [void][ReviewWindow]::SetWindowPos($window, [IntPtr]1, 0, 0, 0, 0, 0x13)
    Start-Sleep -Milliseconds 400
}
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

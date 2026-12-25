Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class W32 {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
}
'@
$exe = Join-Path $env:LOCALAPPDATA 'Programs\Vut\vut.exe'
$before = @(Get-Process vut -ErrorAction SilentlyContinue).Id
Start-Process $exe '--settings'
$h = [IntPtr]::Zero
for ($i = 0; $i -lt 30 -and $h -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 200; $h = [W32]::FindWindowW('VutSettings', [NullString]::Value) }
Start-Sleep -Seconds 2
$alive = @(Get-Process vut -ErrorAction SilentlyContinue)
"Settings window: " + ($h -ne [IntPtr]::Zero) + "  visible: " + ($h -ne [IntPtr]::Zero -and [W32]::IsWindowVisible($h))
"Vut processes:   " + $alive.Count + "  (before: " + $before.Count + ")"
if ($h -ne [IntPtr]::Zero) { [void][W32]::PostMessageW($h, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep -Milliseconds 500 }
"After close:     window=" + ([W32]::FindWindowW('VutSettings', [NullString]::Value) -ne [IntPtr]::Zero) + "  vut running=" + (@(Get-Process vut -ErrorAction SilentlyContinue).Count -gt 0)

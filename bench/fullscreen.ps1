# Makes the running game window borderless and as big as its monitor (as trustno1-coder/VIctory-NVIDIA's
# VICTORY_FULLSCREEN does at window creation), or back with -Off. For comparing windowed against full screen
# in one run.
param([switch]$Off)
Add-Type @"
using System; using System.Runtime.InteropServices;
public class FS {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct MONITORINFO { public int cb; public RECT mon; public RECT work; public uint flags; }
  [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern int SetWindowLongW(IntPtr h, int i, int v);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] public static extern IntPtr MonitorFromWindow(IntPtr h, uint f);
  [DllImport("user32.dll")] public static extern bool GetMonitorInfoW(IntPtr m, ref MONITORINFO i);
}
"@
$p = Get-Process victory -ErrorAction SilentlyContinue | ? { $_.MainWindowHandle -ne 0 } | Select -First 1
if (-not $p) { 'no game window'; exit 1 }
$h = $p.MainWindowHandle
$GWL_STYLE = -16
$WS_OVERLAPPEDWINDOW = 0x00CF0000; $WS_POPUP = [int]0x80000000; $WS_VISIBLE = 0x10000000
$SWP_FRAMECHANGED = 0x20; $SWP_NOZORDER = 0x4
$style = [FS]::GetWindowLongW($h, $GWL_STYLE)
$mi = New-Object FS+MONITORINFO; $mi.cb = [System.Runtime.InteropServices.Marshal]::SizeOf($mi)
[void][FS]::GetMonitorInfoW([FS]::MonitorFromWindow($h, 2), [ref]$mi)
if ($Off) {
    $new = ($style -band (-bnot $WS_POPUP)) -bor $WS_OVERLAPPEDWINDOW
    [void][FS]::SetWindowLongW($h, $GWL_STYLE, $new)
    [void][FS]::SetWindowPos($h, [IntPtr]::Zero, $mi.mon.L + 100, $mi.mon.T + 60, 1456, 819, $SWP_FRAMECHANGED -bor $SWP_NOZORDER)
    'windowed'
} else {
    $new = ($style -band (-bnot $WS_OVERLAPPEDWINDOW)) -bor $WS_POPUP -bor $WS_VISIBLE
    [void][FS]::SetWindowLongW($h, $GWL_STYLE, $new)
    $w = $mi.mon.R - $mi.mon.L; $hh = $mi.mon.B - $mi.mon.T
    [void][FS]::SetWindowPos($h, [IntPtr]::Zero, $mi.mon.L, $mi.mon.T, $w, $hh, $SWP_FRAMECHANGED -bor $SWP_NOZORDER)
    "borderless full screen ${w}x$hh"
}

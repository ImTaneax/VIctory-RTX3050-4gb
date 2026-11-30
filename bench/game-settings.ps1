# Writes the title's own graphics settings (storage\settings\settings.xml) before a start; the title
# writes its values back when it closes, so this runs before every start (as Leila's launcher does,
# tshadofr/Leila launcher/src-tauri/src/game_settings.rs).
# Usage: bench\game-settings.ps1 'video/uiResolution/width=1920;advancedGraphics/lodScale=0.800000'
# The file as it was is kept once as settings.xml.original.
param([string]$Set)
if (-not $Set) { exit 0 }
$files = Get-ChildItem "$env:LOCALAPPDATA\VIctory\data\*\storage\settings\settings.xml" -ErrorAction SilentlyContinue
foreach ($f in $files) {
    $xml = [System.IO.File]::ReadAllText($f.FullName)
    $orig = "$($f.FullName).original"
    if (-not (Test-Path $orig)) { [System.IO.File]::WriteAllText($orig, $xml) }
    $done = @()
    foreach ($pair in $Set.Split(';')) {
        if (-not $pair.Trim()) { continue }
        $path, $value = $pair.Split('=', 2)
        $parts = $path.Trim().Split('/')
        # Narrow to the enclosing tags, then replace the leaf's value="..."
        $from = 0; $to = $xml.Length; $ok = $true
        foreach ($p in $parts[0..($parts.Count - 2)]) {
            $s = $xml.IndexOf("<$p>", $from)
            if ($s -lt 0 -or $s -ge $to) { $ok = $false; break }
            $e = $xml.IndexOf("</$p>", $s)
            if ($e -lt 0) { $ok = $false; break }
            $from = $s; $to = $e
        }
        if (-not $ok) { continue }
        $leaf = "<$($parts[-1]) value=`""
        $at = $xml.IndexOf($leaf, $from)
        if ($at -lt 0 -or $at -ge $to) { continue }
        $start = $at + $leaf.Length
        $end = $xml.IndexOf('"', $start)
        $xml = $xml.Substring(0, $start) + $value + $xml.Substring($end)
        $done += $path.Trim()
    }
    [System.IO.File]::WriteAllText($f.FullName, $xml)
    "settings.xml: $($done.Count) set ($($done -join ', '))"
}

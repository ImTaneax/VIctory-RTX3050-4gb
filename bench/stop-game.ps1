# Stops the game and only the launcher shells of our own start scripts (their command line names
# start-ab.ps1 or start-fg2.ps1), then waits until the log is free again: a launcher that still
# writes fg2.log makes the next start fail ("used by another process").
$log = 'C:\Users\User\Documents\Codex\2026-11-27\victory-lowend\bench\fg2.log'
Get-Process victory -ErrorAction SilentlyContinue | Stop-Process -Force
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" |
    Where-Object { $_.CommandLine -match 'start-ab\.ps1|start-fg2\.ps1' -and $_.ProcessId -ne $PID } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
for ($i = 0; $i -lt 30; $i++) {
    try { $f = [System.IO.File]::Open($log, 'Open', 'ReadWrite', 'None'); $f.Close(); 'log free'; exit 0 }
    catch [System.IO.FileNotFoundException] { 'no log'; exit 0 }
    catch { Start-Sleep -Milliseconds 500 }
}
'log still in use'
exit 1

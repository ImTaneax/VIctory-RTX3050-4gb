# Turbo on/off in one run: every $Seconds the active plan's CPU maximum (AC) flips between 100 and 99
# (99 = no turbo), $Phases times, each switch written to bench\turbo-ab.log with its time (UTC, as the
# game's log). Ends at 100 (the user's own setting). Compare the phases with the frame lines of fg2.log.
param([int]$Seconds = 60, [int]$Phases = 8)
$log = Join-Path $PSScriptRoot 'turbo-ab.log'
"" | Out-File $log -Encoding utf8
try {
    for ($i = 0; $i -lt $Phases; $i++) {
        $value = if ($i % 2 -eq 0) { 99 } else { 100 }
        powercfg /setacvalueindex SCHEME_CURRENT SUB_PROCESSOR PROCTHROTTLEMAX $value | Out-Null
        powercfg /setactive SCHEME_CURRENT | Out-Null
        "$((Get-Date).ToUniversalTime().ToString('o')) max=$value" | Out-File $log -Append -Encoding utf8
        Start-Sleep $Seconds
    }
} finally {
    powercfg /setacvalueindex SCHEME_CURRENT SUB_PROCESSOR PROCTHROTTLEMAX 100 | Out-Null
    powercfg /setactive SCHEME_CURRENT | Out-Null
    "$((Get-Date).ToUniversalTime().ToString('o')) max=100 (restored)" | Out-File $log -Append -Encoding utf8
}

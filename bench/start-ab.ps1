# start-fg2.ps1 with an in-run A/B: bench\start-ab.ps1 -Ab '40,SWITCH[,SWITCH]' [-Frames 1] [-Extra 'K=V;K=V'] [-Game 'path=value;...']
#   [-Build diag] the diagnostics build (target\diag), e.g. with -Extra 'VICTORY_TIMELINE=...'
param([string]$Ab, [string]$Frames, [string]$Extra, [string]$Game, [string]$Build)
$env:AB_RUN = $Ab  # start-fg2 passes it on (play-nvidia drops other VICTORY_ variables)
$env:BUILD_RUN = $Build
if ($Frames) { $env:SUBMIT_FRAMES_RUN = $Frames }
if ($Extra) { $env:EXTRA_RUN = $Extra }
# The title's own settings.xml values for this start (bench\game-settings.ps1).
if ($Game) { $env:GAME_RUN = $Game }
& 'C:\Users\User\Documents\Codex\2026-11-27\victory-rtx3050-fg\start-fg2.ps1'

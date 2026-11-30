$env:VICTORY_RT_WORK_OFF = "1"
$d='C:\Users\User\Documents\Codex\2026-11-27\victory-rtx3050-fg'
# The title's own settings before every start (it writes its values back when it closes), as Leila's
# launcher does: the UI at the output's 1920x1080 instead of 3840x2160, and its ray-traced dynamic
# shadows off. The user saw the picture better with them (no faces turning black at some angles).
# A run may add more through bench\start-ab.ps1 -Game (GAME_RUN).
& "$d\bench\game-settings.ps1" -Set ("video/uiResolution/width=1920;video/uiResolution/height=1080;advancedGraphics/rtDynamicShadows=false;" + $env:GAME_RUN)
$more = @{
  VICTORY_AB="$env:AB_RUN"; VICTORY_SUBMIT_FRAMES=$(if ($env:SUBMIT_FRAMES_RUN) { $env:SUBMIT_FRAMES_RUN } else { '3' }); VICTORY_CARD_AWAKE='0'; VICTORY_FILL_TITLE='1'; VICTORY_FSR_FRAMEGEN='0'; VICTORY_FRAMEGEN_X='2'; VICTORY_FRAME_INTERVAL_MS='16'
  VICTORY_STREAMLINE_DIR="$d\nvidia-sdk\Streamline\bin\x64"; VICTORY_FIDELITYFX_DIR="$d\amd-sdk\FidelityFX\bin"
  VICTORY_WIDE_THREADS='4'; VICTORY_DLSS='1'; VICTORY_DLSS_MODE='balanced'; VICTORY_CONST_ONCE='0'; VICTORY_HELPER_PRIORITY='0'; VICTORY_TITLE_BOOST='2'; VICTORY_DSTORAGE_PRIORITY='1'; VICTORY_PROCESS_PRIORITY='high'; VICTORY_LIST_BELOW='0'; VICTORY_FSR_NO_SPIN='0'; VICTORY_OWN_UPSCALER='0'; VICTORY_RENDER_SCALE=''; VICTORY_STREAMLINE_PRESENT='1'; VICTORY_CARD_BUFFERS_MIN_MB='1'; VICTORY_CARD_BUFFERS_MB='640'; VICTORY_TEXTURE_NO_WAIT='1'; VICTORY_TEXTURE_WAIT_US='2000'; VICTORY_STAGES='0'; VICTORY_PORT_LIMIT_GB='1024'; VICTORY_PORT_PLAIN='0'; VICTORY_JOIN_PARTS='16'; VICTORY_PORT_DESCRIPTORS='1'; VICTORY_GUARD_REST='15000'; VICTORY_LATE_WAIT_LISTS='256'; VICTORY_TEXTURE_IDLE_FLOOR='4,2000'; VICTORY_PIPELINE_BOOK='1'; VICTORY_PORT_CONSTANTS='1'; VICTORY_TEXTURE_ROOM_PERCENT='85'; VICTORY_CACHE_DIR="$env:LOCALAPPDATA\VIctory\cache-pareto"
}
# The F1 menu's saved settings (victory-settings.txt, lines K=V): over the defaults above, under a run's EXTRA_RUN.
$menuFile = "$d\victory-settings.txt"
$more['VICTORY_MENU_FILE'] = $menuFile
if (Test-Path $menuFile) { foreach ($kv in Get-Content $menuFile) { $k, $v = $kv.Split('=', 2); if ($k -and $k.Trim().StartsWith('VICTORY_')) { $more[$k.Trim()] = "$v".Trim() } } }
# EXTRA_RUN="K=V;K=V": further variables for this run only (bench\start-ab.ps1 -Extra);
# play-nvidia drops VICTORY_ variables it is not given.
if ($env:EXTRA_RUN) { foreach ($kv in $env:EXTRA_RUN.Split(';')) { $k, $v = $kv.Split('=', 2); if ($k) { $more[$k.Trim()] = $v } } }
& "$d\scripts\play-nvidia.ps1" -Exe 'C:\Games\GTA6\game_scarlett_master.exe' -Build $(if ($env:BUILD_RUN) { $env:BUILD_RUN } else { 'release' }) -LogLevel info -Log 'C:\Users\User\Documents\Codex\2026-11-27\victory-lowend\bench\fg2.log' -More $more

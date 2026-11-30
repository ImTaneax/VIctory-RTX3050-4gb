$env:VICTORY_RT_WORK_OFF = "1"
$d='C:\Users\User\Documents\Codex\2026-11-27\victory-rtx3050-fg'
& "$d\scripts\play-nvidia.ps1" -Exe 'C:\Games\GTA6\game_scarlett_master.exe' -Build diag -LogLevel info -Log 'C:\Users\User\Documents\Codex\2026-11-27\victory-lowend\bench\timeline.log' -More @{
  VICTORY_FSR_FRAMEGEN='1'; VICTORY_FRAMEGEN_X='2'; VICTORY_FRAME_INTERVAL_MS='16'
  VICTORY_STREAMLINE_DIR="$d\nvidia-sdk\Streamline\bin\x64"; VICTORY_FIDELITYFX_DIR="$d\amd-sdk\FidelityFX\bin"
  VICTORY_WIDE_THREADS='8'; VICTORY_CARD_BUFFERS_MIN_MB='1'; VICTORY_CARD_BUFFERS_MB='640'; VICTORY_TEXTURE_NO_WAIT='1'; VICTORY_TIMELINE="240+300+360+420,3,$d\bench\tl.json"; VICTORY_TEXTURE_IDLE_FLOOR='4,2000'; VICTORY_PIPELINE_BOOK='1'; VICTORY_PORT_CONSTANTS='0'; VICTORY_TEXTURE_ROOM_PERCENT='85'; VICTORY_CACHE_DIR="$env:LOCALAPPDATA\VIctory\cache-pareto-diag"
}

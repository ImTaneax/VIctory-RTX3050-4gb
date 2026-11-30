$d='C:\Users\User\Documents\Codex\2026-11-27\victory-rtx3050-fg'
& "$d\scripts\play-nvidia.ps1" -Exe 'C:\Games\GTA6\game_scarlett_master.exe' -Build release -LogLevel info -Log 'C:\Users\User\Documents\Codex\2026-11-27\victory-lowend\bench\nofg.log' -More @{
  VICTORY_FRAME_INTERVAL_MS='16'
  VICTORY_STREAMLINE_DIR="$d\nvidia-sdk\Streamline\bin\x64"; VICTORY_FIDELITYFX_DIR="$d\amd-sdk\FidelityFX\bin"
  VICTORY_WIDE_THREADS='8'; VICTORY_PIPELINE_BOOK='1'; VICTORY_PORT_CONSTANTS='0'; VICTORY_CACHE_DIR="$env:LOCALAPPDATA\VIctory\cache-pareto"
}

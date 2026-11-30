# Comparison run of trustno1-coder/VIctory-NVIDIA v2026.11.29.01, built here from source
# (worktree ..\tn1-release), with settings matching start-fg2.ps1 as far as its launcher allows:
# Series S, DLSS balanced, FSR 3 frame generation x2, no F1 menu overrides.
# Its shader cache is its own (cache-tn1rel); our caches and saves are not touched (saves backed up first).
$ours = 'C:\Users\User\Documents\Codex\2026-11-27\victory-rtx3050-fg'
$env:VICTORY_STREAMLINE_DIR = "$ours\nvidia-sdk\Streamline\bin\x64"
$env:VICTORY_FIDELITYFX_DIR = "$ours\amd-sdk\FidelityFX\bin"
$env:VICTORY_CACHE_DIR = "$env:LOCALAPPDATA\VIctory\cache-tn1rel"
& 'C:\Users\User\Documents\Codex\2026-11-27\tn1-release\scripts\play-nvidia.ps1' `
    -Exe 'C:\Games\GTA6\game_scarlett_master.exe' `
    -SeriesS -Dlss balanced -FrameGen -FgType fsr -NoMenu

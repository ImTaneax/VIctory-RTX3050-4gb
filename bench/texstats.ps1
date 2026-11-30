# Texture and stability counters of the current fg2.log, for runs about black spots:
# textures made in free pieces (and pieces gone), textures picked by index waiting / passed over,
# the card's memory, and whether the device was lost. Screenshots miss black spots; these do not.
$t = Get-Content 'C:\Users\User\Documents\Codex\2026-11-27\victory-lowend\bench\fg2.log' -Encoding Unicode
$j = ($t -join ' ') -replace '\s+', ' '
$lost = [regex]::Matches($j, '0x887A000[5-7]').Count
"device lost lines: $lost"
$fp = [regex]::Matches($j, 'so_far=(\d+) piece_gone=(\d+)') | Select-Object -Last 1
if ($fp) { "made in free pieces: $($fp.Groups[1].Value), piece gone: $($fp.Groups[2].Value)" } else { 'made in free pieces: 0' }
$w = [regex]::Matches($j, '(\d+) waiting, (\d+) passed over') | Select-Object -Last 6 | ForEach-Object { $_.Groups[1].Value }
"waiting (last 6 frame lines): $($w -join ', ')"
$full = [regex]::Matches($j, 'textures picked by index: the card has no room').Count
"card-full notices: $full"
$c = [regex]::Matches($j, 'card (\d+)/(\d+) used/budget, shared with the PC (\d+)/') | Select-Object -Last 1
if ($c) { "card MB: $($c.Groups[1].Value)/$($c.Groups[2].Value), shared: $($c.Groups[3].Value)" }
$b = [regex]::Matches($j, 'pool blocks: textures (\d+) in (\d+)') | Select-Object -Last 1
if ($b) { "texture blocks: $($b.Groups[1].Value) MB in $($b.Groups[2].Value)" }

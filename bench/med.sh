#!/bin/bash
# median of host fps lines in the last N lines of fg2.log (excludes menu 29-30 and <1)
N=${1:-14}
iconv -f UTF-16LE -t UTF-8 /c/Users/User/Documents/Codex/2026-11-27/victory-lowend/bench/fg2.log 2>/dev/null | sed 's/\x1b\[[0-9;]*m//g' | grep -aoE "host: [0-9.]+ fps" | awk '{print $2}' | tail -$N | awk '$1>1 && $1<29' | sort -n | awk '{a[NR]=$1; s+=$1} END{if(NR) printf "n=%d median=%s mean=%.1f p25=%s p75=%s\n", NR, a[int(NR/2)+1], s/NR, a[int(NR*.25)+1], a[int(NR*.75)+1]; else print "n=0"}'

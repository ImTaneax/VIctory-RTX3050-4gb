#!/bin/bash
# Upstream check: fetches every remote, writes docs/REPOSITORY_REGISTRY.md (newest commit per remote)
# and appends to docs/UPSTREAM_CHANGELOG.md the commits that came since the last check
# (bench/upstream.state keeps the last seen hash per remote). Run from the repository root:
#   bash bench/upstream.sh
# Nothing is merged; it only reads and writes these three files.
set -u
cd "$(dirname "$0")/.."
state=bench/upstream.state
touch "$state"
now=$(date -u +%Y-%m-%dT%H:%MZ)
timeout 300 git fetch -q --all 2>/dev/null
reg=docs/REPOSITORY_REGISTRY.md
{
  echo "# Repository registry"
  echo
  echo "Written by \`bench/upstream.sh\` at $now (newest commit of each remote's newest branch)."
  echo "Integration notes per fork: docs/FORKS.md and bench/nightlog.md."
  echo
  echo "| Remote | URL | Branch | Last commit (UTC) | Hash | Title |"
  echo "|---|---|---|---|---|---|"
} > "$reg"
new_lines=""
for r in $(git remote); do
  url=$(git remote get-url "$r")
  b=$(git for-each-ref --sort=-committerdate --format='%(refname:short)' "refs/remotes/$r" | grep -v '/HEAD$' | head -1)
  [ -z "$b" ] && continue
  h=$(git rev-parse --short "$b")
  d=$(git log -1 --format=%cd --date=format-local:'%Y-%m-%d %H:%M' "$b")
  s=$(git log -1 --format=%s "$b" | cut -c1-90 | sed 's/|/\//g')
  echo "| $r | $url | ${b#*/} | $d | $h | $s |" >> "$reg"
  last=$(grep "^$r " "$state" | awk '{print $2}')
  if [ -n "$last" ] && git cat-file -e "$last" 2>/dev/null && [ "$last" != "$(git rev-parse "$b")" ]; then
    c=$(git log --format='  - %h %cd %s' --date=format-local:'%m-%d %H:%M' "$last..$b" | head -20 | cut -c1-140)
    [ -n "$c" ] && new_lines="$new_lines\n- **$r** ($b):\n$c"
  fi
  grep -v "^$r " "$state" > "$state.tmp"; echo "$r $(git rev-parse "$b")" >> "$state.tmp"; mv "$state.tmp" "$state"
done
log=docs/UPSTREAM_CHANGELOG.md
[ -f "$log" ] || printf '# Upstream changelog\n\nNew commits per remote since the previous `bench/upstream.sh` run.\n' > "$log"
if [ -n "$new_lines" ]; then
  printf '\n## %s\n%b\n' "$now" "$new_lines" >> "$log"
else
  printf '\n## %s\nNo new commits since the previous check (or first run: baseline recorded).\n' "$now" >> "$log"
fi
echo "registry: $(grep -c '^| ' "$reg") lines; changelog updated"

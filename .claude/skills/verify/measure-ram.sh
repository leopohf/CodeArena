#!/bin/zsh
# Usage: measure-ram.sh <path to CodeArena.app> [runs]
# Physical footprint (what Activity Monitor shows) of CodeArena and the WebKit
# processes that start with it, 12 s after launch on the exercise list.
# RSS over-counts pages shared with the system, so it is not used.
app=$1; runs=${2:-2}
list() { ps -axo pid=,comm= | awk '($2 ~ /MacOS\/codearena$/ || $2 ~ /WebKit\.(GPU|Networking|WebContent)$/) {print $1}' | sort; }
tmp=$(mktemp -d)
for i in $(seq $runs); do
  list > $tmp/before; open -n "$app"; sleep 12; list > $tmp/after
  comm -13 $tmp/before $tmp/after | while read p; do
    mb=$(footprint -p $p 2>/dev/null | head -2 | grep -oE "Footprint: [0-9.]+ [KMG]B" \
      | awk '{v=$2; if ($3=="KB") v=v/1024; if ($3=="GB") v=v*1024; print v}')
    echo "$(ps -o comm= -p $p | sed 's/.*\///; s/com.apple.WebKit.//') $mb"
  done | awk '{printf "%s=%.1f ", $1, $2; s+=$2} END {printf "| total %.1f MB\n", s}'
  pkill -x codearena; sleep 3
done
rm -r $tmp

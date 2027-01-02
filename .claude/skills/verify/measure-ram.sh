#!/bin/zsh
# Usage: measure-ram.sh <path to CodeArena.app> [runs]
# Physical footprint (what Activity Monitor shows) of CodeArena, 12 s after
# launch on the exercise list, with a temporary home: never the user's data.
app=$1; runs=${2:-2}; home=$(mktemp -d); mkdir $home/Documents
for i in $(seq $runs); do
  HOME=$home "$app/Contents/MacOS/codearena" & pid=$!
  sleep 12
  footprint -p $pid | grep -m1 -oE "Footprint: [0-9.]+ [KMG]B"
  kill $pid; wait $pid 2>/dev/null
done
rm -r $home

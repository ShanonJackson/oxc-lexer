#!/bin/bash
# Do the locks isolate, and is an intruder that ignores them noticed?
S=/tmp/claude-0/s/869047970030/scratchpad
now() { date +%s.%N | cut -c7-14; }
export -f now
spin='end=$((SECONDS+$1)); while [ $SECONDS -lt $end ]; do :; done'
for i in 1 2 3; do
  $S/tools/heavy bash -c "echo \"heavy $i start \$(now)\"; $spin; echo \"heavy $i end \$(now)\"" x 2 &
done
sleep 0.5
$S/tools/perf bash -c "echo \"perf start \$(now)\"; $spin; echo \"perf end \$(now)\"" x 1 &
sleep 0.7
$S/tools/heavy bash -c 'echo "late heavy start $(now)"' &
wait
echo "--- with an intruder that ignores the lock"
bash -c "$spin" x 9 &
CALM=1 $S/tools/perf bash -c "$spin" x 1
echo "exit code $?"
wait

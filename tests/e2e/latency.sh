#!/usr/bin/env bash
# AC-4: median time from the command to a mapped popup, 20 runs.
source "$(dirname "$0")/lib.sh"
text="An idle window draws nothing."
editor fast "$text"
select_all "$text"
pointer 700 400
for _ in $(seq 20); do
  start=$(date +%s%N)
  sdich selection
  until popup_there; do :; done
  echo $((($(date +%s%N) - start) / 1000000)) >>"$work/times"
  sdich close
  until_true 1 popup_gone
  sleep 0.1
done
sort -n "$work/times" | awk '{ t[NR] = $1 }
  END { m = (t[10] + t[11]) / 2; printf "AC-4 median %d ms, fastest %d, slowest %d\n", m, t[1], t[20]; exit m > 300 }' ||
  fail "slower than 300 ms"
pid=$(sdich status --json | jq .pid)
echo "daemon memory: $(awk '/^Rss|^Pss:/ { printf "%s %d MB  ", $1, $2 / 1024 }' "/proc/$pid/smaps_rollup")"

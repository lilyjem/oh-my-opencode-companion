#!/bin/bash
set -eu
export XDG_DATA_HOME="$(mktemp -d "$PWD/artifacts/office-check.XXXXXX")"
export OH_MY_OPENCODE_SLIM_COMPANION_SESSION_ID=studio-demo OH_MY_OPENCODE_SLIM_COMPANION_DEBUG=1
root="$XDG_DATA_HOME/opencode/storage/oh-my-opencode-slim"
mkdir -p "$root"
state="$root/companion-state.json"
publish() {
  printf '{"version":1,"sessions":[{"session_id":"studio-demo","cwd":"%s","pid":%d,"status":"%s","active_agents":%s,"active_agent_details":%s}]}' "$PWD" "$$" "$1" "$2" "$3" > "$state.next"
  mv "$state.next" "$state"
}
if [[ ${1:-} == report ]]; then
  scene() {
    printf '{"version":1,"sessions":[{"session_id":"studio-demo","cwd":"%s","pid":%d,"status":"busy","active_agents":%s,"config":{"enabled":true,"position":"bottom-left","size":"%s","speed":1}}]}' "$PWD" "$$" "$2" "$1" > "$state.next"
    mv "$state.next" "$state"
  }
  scene small '["fixer","fixer","observer","acp1","acp2","acp3","acp4"]'
  target/debug/oh-my-opencode-slim-companion &
  pid=$!
  trap 'kill "$pid" 2>/dev/null || true' EXIT
  log="$XDG_DATA_HOME/opencode/log/oh-my-opencode-slim-companion.$pid.log"
  echo "$log"
  sleep 3
  scene small '["fixer","observer","acp1","acp2","acp3","acp4"]'
  sleep 2
  scene medium '["fixer","fixer","acp1","acp2","acp3","acp4"]'
  sleep 4
  scene large '["acp1","acp2","acp3","acp5"]'
  sleep 6
  scene xl '["acp1","acp2","acp3","acp5"]'
  sleep 10
  printf '{"version":1,"sessions":[]}' > "$state.next"
  mv "$state.next" "$state"
  wait "$pid"
  trap - EXIT
  grep -E 'geometry owner|selected owner' "$log" | head -16
  for size in '240, 192' '360, 288' '480, 384' '600, 480'; do grep -Fq "win=($size)" "$log"; done
  ! grep -E 'decode failed|report.*(invalid|failed)' "$log"
  exit $?
elif [[ ${1:-} == global || ${1:-} == waiting ]]; then
  printf '{"version":1,"sessions":[{"session_id":"studio-demo","cwd":"/demo/alpha","status":"busy","active_agents":["fixer","fixer","designer","observer","cursor"]},{"session_id":"agent-b","cwd":"/demo/beta","status":"busy","active_agents":["fixer","designer","designer","observer","agy","explorer"]},{"session_id":"agent-c","cwd":"/demo/beta","status":"%s","active_agents":["fixer","fixer","orchestrator","orchestrator","orchestrator","orchestrator"]}]}' "$([[ $1 == waiting ]] && echo waiting-input || echo busy)" > "$state"
  export EFRAME_SCREENSHOT_TO="$PWD/artifacts/office-$1.png"
  exec target/debug/oh-my-opencode-slim-companion
elif [[ ${1:-} == screenshot ]]; then
  publish busy '["designer","cursor","agy","oracle","orchestrator","observer","fixer","explorer","council","helper","agent","guest"]' '[]'
  export EFRAME_SCREENSHOT_TO="$PWD/artifacts/studio-row-native.png"
  exec target/debug/oh-my-opencode-slim-companion
fi
publish idle '[]' '[]'
target/debug/oh-my-opencode-slim-companion &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
log="$XDG_DATA_HOME/opencode/log/oh-my-opencode-slim-companion.$pid.log"
echo "$log"
sleep 3
printf '{"version":1,"sessions":[{"session_id":"studio-demo","cwd":"%s","status":"idle","active_agents":["intro"]},{"session_id":"second","cwd":"/demo/beta","status":"busy","active_agents":["designer","cursor","agy","alpha","beta","gamma"]},{"session_id":"stale","cwd":"/demo/stale","pid":2147483647,"status":"waiting-input","active_agents":["input"]}]}' "$PWD" > "$state.next"
mv "$state.next" "$state"
sleep 2
printf '{"version":1,"sessions":[{"session_id":"second","cwd":"/demo/beta","status":"waiting-input","active_agents":["input"]}]}' > "$state.next"
mv "$state.next" "$state"
sleep 2
printf '{"version":1,"sessions":[]}' > "$state.next"
mv "$state.next" "$state"
wait "$pid"
trap - EXIT
grep -E 'geometry owner|selected|selection|waiting-input|busy|idle' "$log" | head -15
for status in idle busy waiting-input; do grep -q "status=$status" "$log"; done
if grep -q 'session_id=stale' "$log"; then exit 1; fi
test "$(grep -c 'geometry owner=' "$log")" = 1
grep -q 'win=(360, 288)' "$log"

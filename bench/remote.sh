#!/usr/bin/env bash
# Runs bench/run.sh on another machine over SSH: any Linux host with Docker (Compose v2) that you can reach with
# `ssh`, such as a spare machine at home, a server or a cloud VM you created by hand. Details in bench/README.md.
#   bench/remote.sh check  [--host user@ip]            # SSH, Docker, Compose, cores, memory and disk of the host
#   bench/remote.sh run    [--host user@ip] [-- <run.sh options>]   # copy the code, start the run, follow its log
#   bench/remote.sh status [--host user@ip]            # the last run: running or finished, and its current step
#   bench/remote.sh attach [--host user@ip]            # follow the log of the run again (Ctrl+C only stops following)
#   bench/remote.sh fetch  [--host user@ip] [run-id]   # bring the results to bench/results/<run-id>
#   bench/remote.sh stop   [--host user@ip]            # stop the run and remove its containers
# The same run from bench/run.sh:  bench/run.sh --target ssh --host user@ip --profile standard
# Settings (bench/remote.env, see remote.env.example; the command line wins over the file):
#   BENCH_HOST         user@host of the machine (required)
#   BENCH_SSH_OPTS     extra ssh options, such as "-p 2222 -i ~/.ssh/bench"
#   BENCH_REMOTE_DIR   folder on the host, relative to the home folder or absolute (default: taba-bench)
# The run keeps going on the host if the connection drops: `status`, `attach` and `fetch` pick it up again.
set -euo pipefail

# The part that runs on the host. remote.sh sends itself through `ssh ... bash -s -- __agent <command>`, so the host
# needs only bash, tar and Docker, and nothing has to be installed there first.
if [ "${1:-}" = __agent ]; then
  shift
  cmd="$1"; rdir="$2"; shift 2
  case "$rdir" in /*) ;; *) rdir="$HOME/$rdir" ;; esac
  results="$rdir/results"
  pid_alive() { [ -f "$rdir/run.pid" ] && kill -0 "$(cat "$rdir/run.pid")" 2>/dev/null; }
  current() { cat "$rdir/current" 2>/dev/null || true; }
  case "$cmd" in
    check)
      ok=1
      for tool in tar timeout setsid docker; do
        command -v "$tool" >/dev/null || { echo "missing: $tool"; ok=0; }
      done
      if command -v docker >/dev/null; then
        if ! docker compose version >/dev/null 2>&1; then echo "missing: docker compose v2"; ok=0; fi
        if line="$(timeout 20 docker info --format '{{.NCPU}} {{.MemTotal}}' 2>/dev/null)" && [ -n "$line" ]; then
          echo "docker: ${line%% *} cores, $(( ${line##* } / 1024 / 1024 / 1024 )) GB"
        else
          echo "docker: no answer (is the user in the docker group?)"; ok=0
        fi
      fi
      echo "system: $(uname -sm)"
      mkdir -p "$rdir" 2>/dev/null || true
      echo "free disk in $rdir: $(df -Pk "$rdir" 2>/dev/null | awk 'NR == 2 { printf "%d GB", $4 / 1024 / 1024 }')"
      if command -v node >/dev/null; then echo "node: $(node --version) (the report is made on the host)"; else echo "node: not found (the report is made here after fetch)"; fi
      if pid_alive; then echo "a run is in progress: $(current)"; fi
      [ "$ok" -eq 1 ] ;;
    prepare)
      if pid_alive; then echo "ERROR: run $(current) is still in progress on this host (bench/remote.sh status | stop)" >&2; exit 1; fi
      rm -rf "$rdir/src"; mkdir -p "$rdir/src" "$results" ;;
    dry-run)
      commit="$1"; shift
      cd "$rdir/src" && BENCH_COMMIT="$commit" BENCH_TARGET=ssh bash bench/run.sh "$@" </dev/null ;;
    start)
      id="$1"; commit="$2"; shift 2
      cd "$rdir/src"
      # setsid: the run has its own process group, which survives the end of the SSH session and is stopped as a whole.
      # The run writes its own pid (setsid may fork, so $! is not always it); start waits for it.
      rm -f "$rdir/run.pid"
      echo "$id" > "$rdir/current"
      date '+%Y-%m-%d %H:%M' > "$results/$id.start"
      setsid nohup bash -c 'echo $$ > "$1/run.pid"; BENCH_COMMIT="$2" BENCH_TARGET=ssh bash bench/run.sh "${@:5}" --output "$3/$4"; echo $? > "$3/$4.exit"' \
        _ "$rdir" "$commit" "$results" "$id" "$@" > "$results/$id.log" 2>&1 < /dev/null &
      for _ in $(seq 1 50); do [ -s "$rdir/run.pid" ] && break; sleep 0.2; done
      [ -s "$rdir/run.pid" ] || { echo "ERROR: the run did not start (see $results/$id.log)" >&2; exit 1; } ;;
    follow)
      id="${1:-$(current)}"
      [ -n "$id" ] && [ -f "$results/$id.log" ] || { echo "ERROR: no run on this host" >&2; exit 1; }
      if pid_alive && [ "$id" = "$(current)" ]; then
        tail -n +1 -F "$results/$id.log" 2>/dev/null & tail_pid=$!
        while pid_alive; do sleep 2; done
        sleep 1; kill "$tail_pid" 2>/dev/null || true
      else cat "$results/$id.log"; fi ;;
    status)
      id="$(current)"
      [ -n "$id" ] || { echo "no run on this host yet"; exit 0; }
      log="$results/$id.log"
      if pid_alive; then
        echo "run:     $id (running since $(cat "$results/$id.start" 2>/dev/null || echo ?))"
      else
        echo "run:     $id (finished, exit code $(cat "$results/$id.exit" 2>/dev/null || echo 'unknown: stopped'))"
      fi
      echo "step:    $(grep '^== ' "$log" 2>/dev/null | tail -1 | sed 's/^== //')"
      echo "cell:    $(grep '^  [a-z0-9-]*-[0-9]*$' "$log" 2>/dev/null | tail -1 | sed 's/^ *//')"
      echo "failed:  $(grep -c '^FALHOU' "$log" 2>/dev/null || true)"
      grep -m1 'tempo estimado' "$log" 2>/dev/null | sed 's/^ */plan:    /' || true ;;
    stop)
      if pid_alive; then
        kill -TERM -- "-$(cat "$rdir/run.pid")" 2>/dev/null || kill -TERM "$(cat "$rdir/run.pid")" 2>/dev/null || true
        for _ in $(seq 1 30); do pid_alive || break; sleep 1; done
      fi
      # The OMB container is not a child of the script: docker run --rm keeps it after the client is killed.
      docker ps -aq --filter 'name=^bench-runner-' | xargs -r docker rm -f >/dev/null 2>&1 || true
      for p in $(docker compose ls -aq 2>/dev/null | grep '^bench-' || true); do docker compose -p "$p" down -v --remove-orphans >/dev/null 2>&1 || true; done
      echo "stopped: $(current)" ;;
    pack)
      id="${1:-$(current)}"
      [ -n "$id" ] && [ -e "$results/$id.log" ] || { echo "ERROR: no run $id on this host" >&2; exit 1; }
      files=("$id.log"); [ -d "$results/$id" ] && files+=("$id"); [ -f "$results/$id.exit" ] && files+=("$id.exit")
      tar czf - -C "$results" "${files[@]}" ;;
    *) echo "ERROR: unknown agent command $cmd" >&2; exit 1 ;;
  esac
  exit 0
fi

BENCH_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$BENCH_DIR/.." && pwd)"
export MSYS_NO_PATHCONV=1

die() { echo "ERROR: $*" >&2; exit 1; }
usage() { sed -n '2,16p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; }

# Settings: bench/remote.env (or BENCH_REMOTE_ENV), then the environment, then the command line.
env_file="${BENCH_REMOTE_ENV:-$BENCH_DIR/remote.env}"
if [ -f "$env_file" ]; then
  # shellcheck disable=SC1090
  source <(tr -d '\r' < "$env_file")
fi
HOST="${BENCH_HOST:-}"
SSH_OPTS="${BENCH_SSH_OPTS:-}"
RDIR="${BENCH_REMOTE_DIR:-taba-bench}"
SSH="${BENCH_SSH:-ssh}"   # a test replaces it with a fake
RESULTS="${BENCH_RESULTS_DIR:-$BENCH_DIR/results}"   # where fetch puts the runs

CMD="${1:-}"; [ $# -gt 0 ] && shift
case "$CMD" in check|run|status|attach|fetch|stop) ;; -h|--help|help|'') usage; exit 0 ;; *) usage >&2; die "unknown command: $CMD" ;; esac
ARGS=()
while [ $# -gt 0 ]; do
  case "$1" in
    --host) HOST="$2"; shift 2 ;;
    --ssh-opts) SSH_OPTS="$2"; shift 2 ;;
    --remote-dir) RDIR="$2"; shift 2 ;;
    --) shift; ARGS+=("$@"); break ;;
    *) ARGS+=("$1"); shift ;;
  esac
done
[ -n "$HOST" ] || die "no host: pass --host user@ip or set BENCH_HOST in bench/remote.env (copy bench/remote.env.example)"

# ssh <host> bash -s -- __agent <command> <remote dir> <args...>, with this script on stdin (without the CR of a Windows
# checkout). The arguments are quoted for the remote shell.
agent() {
  local quoted
  quoted="$(printf '%q ' "$1" "$RDIR" "${@:2}")"
  # shellcheck disable=SC2086
  tr -d '\r' < "${BASH_SOURCE[0]}" | $SSH $SSH_OPTS "$HOST" "bash -s -- __agent $quoted"
}
# A plain sh command on the host, with stdin free for data (the agent reads its own script from stdin).
remote_sh() {
  # shellcheck disable=SC2086
  $SSH $SSH_OPTS "$HOST" "$1"
}

# What the run needs on the host: the Taba image source, the OMB runner (Java connector and OMB driver) and bench/.
# Tracked and new files (not the ignored ones: target/, bench/results/), with the line endings of the repository: a
# Windows checkout with core.autocrlf has CRLF, which bash and the Dockerfiles on Linux do not accept.
SHIP_PATHS=(Cargo.toml Cargo.lock Dockerfile .dockerignore crates bench connectors/java connectors/omb)
pack_source() {
  local stage="$1" path eol
  (cd "$REPO_ROOT" && git ls-files -co --exclude-standard -- "${SHIP_PATHS[@]}" | while IFS= read -r path; do
     [ -f "$path" ] && printf '%s\n' "$path"
   done) > "$stage.list"
  (cd "$REPO_ROOT" && tar cf - -T "$stage.list") | (mkdir -p "$stage" && cd "$stage" && tar xf -)
  (cd "$REPO_ROOT" && git ls-files --eol -co --exclude-standard -- "${SHIP_PATHS[@]}") |
    awk '$2 == "w/crlf" { sub(/^[^\t]*\t/, ""); print }' | while IFS= read -r path; do
      [ -f "$stage/$path" ] && sed -i 's/\r$//' "$stage/$path"
    done
  # Scripts lose the execute bit in a Windows checkout; bench/run.sh calls them with bash, but keep it for a human.
  find "$stage" -name '*.sh' -exec chmod +x {} +
}

commit_id() {
  local c
  c="$(cd "$REPO_ROOT" && git rev-parse --short HEAD 2>/dev/null || echo unknown)"
  if [ -n "$(cd "$REPO_ROOT" && git status --porcelain -- "${SHIP_PATHS[@]}" 2>/dev/null)" ]; then c="$c-dirty"; fi
  echo "$c"
}

fetch() {
  local id="${1:-}" out="$RESULTS"
  mkdir -p "$out"
  if [ -z "$id" ]; then id="$(agent status | awk '/^run:/ { print $2 }')"; fi
  [ -n "$id" ] || die "no run on $HOST"
  echo "== Fetching $id from $HOST"
  local archive; archive="$(mktemp)"
  if ! agent pack "$id" > "$archive"; then rm -f "$archive"; exit 1; fi
  (cd "$out" && tar xzf -) < "$archive"; rm -f "$archive"
  if [ -d "$out/$id" ] && [ ! -f "$out/$id/results.md" ] && [ -d "$out/$id/raw" ]; then
    if command -v node >/dev/null; then
      echo "== Report (made here: the host has no Node.js)"
      node "$BENCH_DIR/report.mjs" "$(cd "$out/$id" && (pwd -W 2>/dev/null || pwd))" || true
    else
      echo "Node.js not found: make the report with bench/run.sh --report-only $out/$id" >&2
    fi
  fi
  echo "results: $out/$id   (log: $out/$id.log)"
  if [ -f "$out/$id.exit" ]; then
    local code; code="$(cat "$out/$id.exit")"
    [ "$code" = 0 ] || echo "the run ended with exit code $code (see failed.txt and the log)" >&2
  fi
}

follow() {
  trap 'echo; echo "Stopped following. The run goes on in $HOST:"; echo "  bench/remote.sh status | attach | fetch | stop  (--host $HOST)"; exit 130' INT
  agent follow "$@" || true
  trap - INT
}

case "$CMD" in
  check)
    echo "== $HOST"
    agent check ;;
  status) agent status ;;
  attach) follow ${ARGS[@]+"${ARGS[@]}"}; agent status ;;
  stop) agent stop ;;
  fetch) fetch ${ARGS[@]+"${ARGS[@]}"} ;;
  run)
    dry=0
    for a in ${ARGS[@]+"${ARGS[@]}"}; do [ "$a" = --dry-run ] && dry=1; done
    for a in ${ARGS[@]+"${ARGS[@]}"}; do case "$a" in --output|--report-only) die "$a is not available on a remote run (the results come back to bench/results)" ;; esac; done
    echo "== $HOST"
    if ! agent check; then
      [ "$dry" -eq 1 ] || die "the host is not ready (above)"
      echo "warning: the host is not ready; the dry run goes on" >&2
    fi
    agent prepare
    commit="$(commit_id)"
    stage="$(mktemp -d)"; trap 'rm -rf "$stage" "$stage.list"' EXIT
    pack_source "$stage/src"
    echo "== Copying the code ($commit, $(du -sh "$stage/src" | cut -f1)) to $HOST:$RDIR/src"
    (cd "$stage/src" && tar czf - .) | remote_sh "tar xzf - -C $(printf '%q' "$RDIR")/src"
    if [ "$dry" -eq 1 ]; then
      agent dry-run "$commit" ${ARGS[@]+"${ARGS[@]}"}
      exit 0
    fi
    id="$(date +%Y%m%d-%H%M%S)-$commit"
    agent start "$id" "$commit" ${ARGS[@]+"${ARGS[@]}"}
    echo "== Started $id on $HOST. Ctrl+C stops following; the run goes on."
    follow "$id"
    if agent status | grep '(running)' >/dev/null; then
      echo "The log ended but the run is still going: bench/remote.sh attach --host $HOST" >&2; exit 0
    fi
    fetch "$id"
    [ "$(cat "$RESULTS/$id.exit" 2>/dev/null || echo 1)" = 0 ] ;;
esac

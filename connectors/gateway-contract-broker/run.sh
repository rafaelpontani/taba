#!/usr/bin/env bash
# The broker gateway contract tests (connectors/gateway-contract-broker/README.md): the native clients of a broker protocol
# (AMQP 0-9-1 and Kafka), in each language and version of the suite, against one Taba node with the gateway of that protocol on,
# or against the real broker the protocol comes from.
#
#   connectors/gateway-contract-broker/run.sh                        # the normal run: every line must pass on Taba
#   connectors/gateway-contract-broker/run.sh --expect-fail          # the red run: every line must fail because nothing answers
#   connectors/gateway-contract-broker/run.sh --target reference     # scenarios/<protocol>/reference on the real broker, every version
#   connectors/gateway-contract-broker/run.sh --target reference --version 4.4
#   connectors/gateway-contract-broker/run.sh python node            # only these languages (csharp java rust go python node)
#   connectors/gateway-contract-broker/run.sh --variant old          # only the variants with this name
#   connectors/gateway-contract-broker/run.sh --protocol kafka       # the protocol: amqp (the default) or kafka
#   connectors/gateway-contract-broker/run.sh --jobs 4 --keep        # parallel drivers; leave the containers running at the end
#   TABA_IMAGE=rafaelpontani/taba:latest connectors/gateway-contract-broker/run.sh
#   GW_FILES="reference/queues.scn taba/auth.scn" connectors/gateway-contract-broker/run.sh   # only these files on Taba
#
# Needs Docker. The rules that make the red run and the reference run mean something are in the README.
set -uo pipefail

TARGET=taba
EXPECT_FAIL=0
JOBS=2
LANGS=()
ONLY_VARIANT=""
ONLY_VERSION=""
ARGS=("$@")
while [ $# -gt 0 ]; do
  case "$1" in
    --protocol) shift; export GW_PROTOCOL="${1:-}" ;;
    *) ;;
  esac
  shift
done
set -- "${ARGS[@]+"${ARGS[@]}"}"
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
ALL_LANGS=("${GW_LANGUAGES[@]}")
while [ $# -gt 0 ]; do
  case "$1" in
    --expect-fail) EXPECT_FAIL=1 ;;
    --target) shift; TARGET="${1:-}" ;;
    --variant) shift; ONLY_VARIANT="${1:-}" ;;
    --version) shift; ONLY_VERSION="${1:-}" ;;
    --protocol) shift ;;
    --jobs) shift; JOBS="${1:-2}" ;;
    --keep) export GW_KEEP=1 ;;
    -h|--help) sed -n '2,17p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    csharp|java|rust|go|python|node) LANGS+=("$1") ;;
    *) echo "unknown argument: $1 (see --help)" >&2; exit 2 ;;
  esac
  shift
done
[ "$TARGET" = taba ] || [ "$TARGET" = reference ] || gw_die "--target is taba or reference"
[ "$TARGET" = taba ] || [ "$EXPECT_FAIL" -eq 0 ] || gw_die "--expect-fail only makes sense against Taba"
FULL_SET=0
[ ${#LANGS[@]} -gt 0 ] || { LANGS=("${ALL_LANGS[@]}"); FULL_SET=1; }
[ -z "$ONLY_VARIANT" ] || FULL_SET=0

WANT=pass
[ "$EXPECT_FAIL" -eq 0 ] || WANT=connect

gw_require_docker
gw_network_up
trap 'gw_down $?' EXIT

# The scenario files of a driver run, in order (protocols/<protocol>/taba.sh): everything in one run (one prefix, one process).
REFERENCE_FILES=("${GW_REFERENCE_FILES[@]}")
TABA_FILES=("${GW_TABA_FILES[@]}")
# GW_FILES="reference/queues.scn taba/auth.scn ..." runs only these files on Taba (a phase of the plan that is not finished yet).
[ -z "${GW_FILES:-}" ] || read -ra TABA_FILES <<<"$GW_FILES"

short() { case "$1" in csharp) echo cs ;; java) echo jv ;; rust) echo rs ;; go) echo go ;; python) echo py ;; node) echo nd ;; esac; }

wait_for_slot() { while [ "$(jobs -rp | wc -l)" -ge "$JOBS" ]; do sleep 1; done; }

JUDGE=()   # name|expected lines|prefix|lang
start_job() { # start_job <name> <lang> <variant> <prefix> <extra...> -- <files...>
  local name="$1" lang="$2" variant="$3" prefix="$4"; shift 4
  local files=() seen=0 a extra=()
  for a in "$@"; do
    if [ "$a" = -- ]; then seen=1; elif [ $seen -eq 1 ]; then files+=("$a"); else extra+=("$a"); fi
  done
  JUDGE+=("$name|$(gw_scenario_lines "${files[@]}")|$prefix|$lang")
  wait_for_slot
  gw_run_driver "$lang" "$variant" "$prefix" ${extra[@]+"${extra[@]}"} -- "${files[@]}" >"$OUT/$name.log" 2>&1 &
}

# One pass of every driver over the files, then the cross-language ring. $1: a tag for the log names (the version).
run_pass() {
  local tag="$1" idx=0 lang variant prefix extra=()
  local files=("${TABA_FILES[@]}")
  if [ "$TARGET" != taba ]; then
    files=("${REFERENCE_FILES[@]}")
    # The files of the plugins this version of the reference has (protocols/<protocol>/reference.sh, when it says).
    if declare -F gw_reference_extra_files >/dev/null; then
      read -ra extra <<<"$(gw_reference_extra_files "$tag")"
      files+=(${extra[@]+"${extra[@]}"})
    fi
  fi
  gw_step "Drivers: ${LANGS[*]} ($TARGET${tag:+ $tag}, $([ "$EXPECT_FAIL" -eq 1 ] && echo "red run: every line must fail" || echo "every line must pass"))"
  for lang in "${LANGS[@]}"; do
    for variant in $(gw_variants "$lang"); do
      [ -z "$ONLY_VARIANT" ] || [ "$variant" = "$ONLY_VARIANT" ] || continue
      prefix="gb${GW_RUN_ID}-${tag//./}$(short "$lang")${idx}"
      idx=$((idx + 1))
      start_job "$lang-$variant${tag:+-$tag}" "$lang" "$variant" "$prefix" -- "${files[@]}"
    done
  done
  wait

  # ---- the languages read each other's messages (every language, first variant) -----------------------------------------
  [ "$FULL_SET" -eq 1 ] || return 0
  gw_step "Cross-language${tag:+ ($tag)}: each language publishes to its own queue, and the next one reads it"
  local xprefix="gb${GW_RUN_ID}-${tag//./}x" prev jobs_save="$JOBS"
  first() { gw_variants "$1" | head -n 1; }
  JOBS=1
  start_job "cross-setup${tag:+-$tag}" python "$(first python)" "$xprefix" -- "${GW_CROSS[0]}"
  wait
  JOBS="$jobs_save"
  for lang in "${ALL_LANGS[@]}"; do
    start_job "cross-publish-$lang${tag:+-$tag}" "$lang" "$(first "$lang")" "$xprefix" -- "${GW_CROSS[1]}"
  done
  wait
  prev="${ALL_LANGS[${#ALL_LANGS[@]} - 1]}"
  for lang in "${ALL_LANGS[@]}"; do
    start_job "cross-drain-$lang${tag:+-$tag}" "$lang" "$(first "$lang")" "$xprefix" --prev "$prev" -- "${GW_CROSS[2]}"
    prev="$lang"
  done
  wait
}

if [ "$TARGET" = taba ]; then
  gw_target_taba_up
  OUT="$GW_DIR/.out/$GW_RUN_ID"; mkdir -p "$OUT"; echo "logs: $OUT"
  run_pass ""
else
  GW_RUN_ID="$(date +%m%d%H%M%S)"
  OUT="$GW_DIR/.out/$GW_RUN_ID"; mkdir -p "$OUT"; echo "logs: $OUT"
  for version in $(gw_reference_versions); do
    [ -z "$ONLY_VERSION" ] || [ "$version" = "$ONLY_VERSION" ] || continue
    gw_target_reference_up "$version"
    run_pass "$version"
  done
fi

# ---- the verdict ----------------------------------------------------------------------------------------------------------------
gw_step "Result"
BAD=0
for entry in "${JUDGE[@]}"; do
  IFS='|' read -r name expected prefix lang <<<"$entry"
  gw_judge "$OUT/$name.log" "$expected" "$WANT" "$name" || BAD=$((BAD + 1))
  # What a native Taba consumer reads of what the client published (scenarios/<protocol>/taba/native.scn); on the red run
  # the queue must not exist.
  if [ "$TARGET" = taba ]; then
    case "$name" in cross-*) continue ;; esac
    case " ${TABA_FILES[*]} " in *" taba/native.scn "*) ;; *) continue ;; esac
    native="$(gw_native_check "$prefix-native" "$lang")"
    if [ "$WANT" = pass ] && [ "$native" = ok ]; then echo "  ok   $name: a native consumer reads both messages"
    elif [ "$WANT" = connect ] && [ "$native" = missing ]; then echo "  red  $name: the queue of the native check does not exist"
    else echo "  BAD  $name: native check: $native"; BAD=$((BAD + 1)); fi
  fi
done

echo
if [ "$BAD" -gt 0 ]; then
  echo "FAILED: $BAD driver run(s) are not as wanted (logs in $OUT)" >&2
  exit 1
fi
if [ "$EXPECT_FAIL" -eq 1 ]; then
  echo "red run confirmed: every line of every driver failed because nothing answers"
else
  echo "all the lines passed"
fi

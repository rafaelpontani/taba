#!/usr/bin/env bash
# The end-to-end validation of version 0.1 (doc/pt-BR/32-roadmap.md).
#
# Starts the root Compose from scratch and checks, in this order:
#   1. the cluster forms: three healthy nodes and `taba-cli cluster status` with no conditions;
#   2. taba-cli publishes and consumes (topic, publish, consume --ack, list);
#   3. an abrupt node crash (`docker compose kill`): it is detected, the node is excluded by vote,
#      publishing and consuming go on with two nodes, and the node returns as a new node (`docker compose start`);
#   4. the orderly exit of another node (`docker compose stop`, which triggers the drain) and its return;
#   5. at no point is a published message (acknowledged by the quorum) lost: at the end, the set of
#      confirmed messages is exactly the published one; the same for a stream of 3 partitions (doc 53) published
#      through the crash and the drain: a consumer group reads every record, and every partition's log holds each
#      record exactly once;
#   6. the S3 backup (the Compose SeaweedFS): `POST /cluster/stop`, the nodes' disks wiped, the
#      cluster starts again and the published messages come back from the bucket.
#
# It only uses taba-cli: it is the general integrated cluster test, not a connector's. Each connector has
# its own test (e.g. connectors/csharp/scripts/integration.sh). Starting, tearing down and causing failures
# in the cluster lives in docker/cluster.sh, which the connector tests also use (source or command line).
#
# Usage:
#   docker/validate.sh                  # everything, from scratch; deletes the cluster at the end
#   docker/validate.sh --keep           # leaves the cluster up at the end
#   docker/validate.sh --no-build       # reuses the images already built
#
# Needs Docker (with the compose plugin). The host's port 8080 must be free.

set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/cluster.sh"
cd "$TABA_ROOT"

while [ $# -gt 0 ]; do
  case "$1" in
    --keep) TABA_KEEP=1 ;;
    --no-build) TABA_BUILD=0 ;;
    -h|--help) sed -n '2,24p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $1 (see --help)" >&2; exit 2 ;;
  esac
  shift
done

# Shortcuts for the functions in docker/cluster.sh, the library the connector tests also use.
step() { taba_step "$@"; }
ok() { taba_ok "$@"; }
die() { taba_die "$@"; }
cli() { taba_cli "$@"; }
active_members() { taba_active_members; }

taba_require_docker

PUBLISHED="$(mktemp)"; ACKED="$(mktemp)"
STREAM_PUBLISHED="$(mktemp)"; STREAM_READ="$(mktemp)"
cleanup() {
  local status=$?
  rm -f "$PUBLISHED" "$ACKED" "$STREAM_PUBLISHED" "$STREAM_READ"
  taba_teardown "$status" || true
  exit "$status"
}
trap cleanup EXIT

# Publishes "$2" text messages "$1-N" to topic "$3" and records each one in $PUBLISHED.
publish_many() {
  local prefix="$1" count="$2" topic="$3" n
  for n in $(seq 1 "$count"); do
    cli publish "$topic" --text "$prefix-$n" --id-only >/dev/null || die "publish $prefix-$n to $topic"
    echo "$prefix-$n" >> "$PUBLISHED"
  done
}

# Publishes "$2" records "$1-N" to the stream validation-stream, each with the key k-N (so they spread over the
# partitions), and records each one in $STREAM_PUBLISHED. The answer comes when the quorum has the record.
publish_records() {
  local prefix="$1" count="$2" n
  for n in $(seq 1 "$count"); do
    cli publish validation-stream --text "$prefix-$n" --group-id "k-$n" --acks quorum --id-only >/dev/null       || die "publish $prefix-$n to validation-stream"
    echo "$prefix-$n" >> "$STREAM_PUBLISHED"
  done
}

# Consumes and acknowledges from topic "$1", recording what came in the file "$2", until the command "$4..." holds
# (up to "$3" seconds). An empty answer is not the end: after a node leaves or comes back, a message can take a
# while to be deliverable again. A failed consume stops the validation, unless CONSUME_TOLERATE=1 (the restore).
consume_until() {
  local topic="$1" into="$2" limit="$3" out
  shift 3
  local deadline=$((SECONDS + limit))
  until "$@"; do
    [ "$SECONDS" -lt "$deadline" ] || return 1
    if ! out="$(cli consume "$topic" --max 10 --wait 3 --ack -o raw)"; then
      [ "${CONSUME_TOLERATE:-0}" = 1 ] || die "consume $topic failed"
      out=""
    fi
    [ -z "$out" ] || printf '%s\n' "$out" >> "$into"
  done
}
# The file "$1" has at least "$2" lines.
has_lines() { [ "$(wc -l < "$1")" -ge "$2" ]; }
# Every line of the file "$1" is in the file "$2".
has_all() { [ -z "$(comm -23 <(sort -u "$1") <(sort -u "$2"))" ]; }

# --- 1. the cluster forms ----------------------------------------------------------------------

taba_up

step "The cluster formed: taba-cli cluster status"
[ "$(active_members)" = "3" ] || die "expected 3 active members, found '$(active_members)'"
grep -q '"conditions": \[\]' <<<"$(cli cluster status -o json)" || die "the cluster has conditions: $(cli cluster status -o table)"
ok "3 active members and no conditions"

# --- 2. taba-cli --------------------------------------------------------------------------------

step "taba-cli: create a topic, publish and consume"
cli topic create validation-cli --type queue >/dev/null
cli publish validation-cli --text "hello from taba-cli" --id-only >/dev/null
got="$(cli consume validation-cli --max 1 --wait 5 --ack -o raw)"
[ "$got" = "hello from taba-cli" ] || die "consume returned '$got'"
grep -q validation-cli <<<"$(cli topic list --name validation-cli)" || die "topic list does not show the topic"
ok "publish, consume --ack and topic list"

# --- 3. abrupt crash ----------------------------------------------------------------------------

step "Abrupt crash of taba-2 (docker compose kill)"
cli topic create validation-crash --type queue >/dev/null
publish_many before 30 validation-crash
ok "30 messages published and confirmed by the quorum"
cli topic create validation-stream --type stream --partitions 3 >/dev/null
publish_records before 30
ok "30 records published to a stream of 3 partitions"

taba_kill taba-2
taba_wait_members 2 120

publish_many during 10 validation-crash
ok "10 messages published with two nodes"
publish_records during 10
ok "10 records published to the stream with two nodes"
consume_until validation-crash "$ACKED" 120 has_lines "$ACKED" 10 \
  || die "consuming with two nodes returned fewer than 10 messages"
ok "consuming goes on with two nodes ($(wc -l < "$ACKED") acknowledged so far)"

taba_start taba-2
taba_wait_stable 240

# --- 4. orderly exit ----------------------------------------------------------------------------

step "Orderly exit of taba-1 (docker compose stop, with drain)"
publish_many drain 10 validation-crash
publish_records drain 10
taba_stop taba-1
taba_wait_members 2 120
taba_start taba-1
taba_wait_stable 240

# --- 5. nothing was lost ------------------------------------------------------------------------

step "No acknowledged message was lost"
consume_until validation-crash "$ACKED" 240 has_all "$PUBLISHED" "$ACKED" || true
sort -u "$PUBLISHED" > /tmp/taba-published.txt
sort -u "$ACKED" > /tmp/taba-acked.txt
if ! diff -q /tmp/taba-published.txt /tmp/taba-acked.txt >/dev/null; then
  echo "published and not received:" >&2
  comm -23 /tmp/taba-published.txt /tmp/taba-acked.txt >&2
  die "the received set differs from the published one"
fi
ok "$(wc -l < /tmp/taba-published.txt) messages published, all received and acknowledged"

step "No record of the stream was lost or written twice"
# Every partition's log, read from its first offset: each published record exactly once.
: > /tmp/taba-stream-log.txt
for partition in 0 1 2; do
  cli consume validation-stream --partition "$partition" --offset 0 --max 10000 -o raw >> /tmp/taba-stream-log.txt     || die "reading partition $partition of the stream"
done
sort "$STREAM_PUBLISHED" > /tmp/taba-stream-published.txt
sort /tmp/taba-stream-log.txt > /tmp/taba-stream-log-sorted.txt
if ! diff -q /tmp/taba-stream-published.txt /tmp/taba-stream-log-sorted.txt >/dev/null; then
  echo "published and not in the log (<), or in the log more than once or not published (>):" >&2
  diff /tmp/taba-stream-published.txt /tmp/taba-stream-log-sorted.txt >&2 || true
  die "the stream's log differs from what was published"
fi
ok "$(wc -l < /tmp/taba-stream-published.txt) records published, each in the log exactly once"
# A consumer group reads them all, committing as it goes.
group_read() {
  local deadline=$((SECONDS + 120)) out
  until has_all "$STREAM_PUBLISHED" "$STREAM_READ"; do
    [ "$SECONDS" -lt "$deadline" ] || return 1
    out="$(cli consume validation-stream --consumer-group validation --consumer-id v1 --auto-offset-reset earliest       --max 100 --wait 3 --ack -o raw)" || return 1
    [ -n "$out" ] && printf '%s
' "$out" >> "$STREAM_READ"
  done
}
group_read || die "the consumer group did not read every record: $(comm -23 /tmp/taba-stream-published.txt <(sort -u "$STREAM_READ") | head -5)"
ok "a consumer group read all $(sort -u "$STREAM_READ" | wc -l) records"

# --- 6. S3 backup (SeaweedFS) ------------------------------------------------------------------------

step "S3 backup: stop the cluster, wipe the nodes' disks and restore from SeaweedFS"
cli topic create validation-backup --type queue >/dev/null
BACKUP_PUBLISHED="$(mktemp)"
for n in $(seq 1 20); do
  cli publish validation-backup --text "backup-$n" --id-only >/dev/null || die "publish backup-$n"
  echo "backup-$n" >> "$BACKUP_PUBLISHED"
done
ok "20 messages published to validation-backup"

stop="$(taba_compose exec -T taba-0 wget -q -O - --post-data='' http://127.0.0.1:9090/cluster/stop)" || die "POST /cluster/stop"
case "$stop" in *'"stopList":true'*) ok "planned stop: the node list was written to S3" ;; *) die "/cluster/stop did not write the list: $stop" ;; esac

taba_compose stop taba-0 taba >/dev/null 2>&1
# -v also removes the replicas' anonymous volumes (the first node's `data-0` is a named volume).
taba_compose rm -f -v taba-0 taba >/dev/null 2>&1
for volume in $(docker volume ls -q | grep -E '(^|_)data-0$'); do docker volume rm "$volume" >/dev/null; done
ok "the nodes' disks were wiped: only the bucket keeps the messages"

taba_compose up -d
taba_wait_healthy 240
BACKUP_ACKED="$(mktemp)"
CONSUME_TOLERATE=1 consume_until validation-backup "$BACKUP_ACKED" 240 has_all "$BACKUP_PUBLISHED" "$BACKUP_ACKED" || true
sort -u "$BACKUP_PUBLISHED" > /tmp/taba-backup-published.txt
sort -u "$BACKUP_ACKED" > /tmp/taba-backup-acked.txt
if ! diff -q /tmp/taba-backup-published.txt /tmp/taba-backup-acked.txt >/dev/null; then
  echo "published and not restored:" >&2
  comm -23 /tmp/taba-backup-published.txt /tmp/taba-backup-acked.txt >&2
  die "the restore from S3 did not return everything"
fi
rm -f "$BACKUP_PUBLISHED" "$BACKUP_ACKED"
ok "the 20 messages came back from S3 after the infrastructure was wiped"

step "Final state"
taba_status | sed -n 1,6p

step "The validation passed"

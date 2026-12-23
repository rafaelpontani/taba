#!/usr/bin/env bash
# What a Taba node needs for the AMQP 0-9-1 suite: the gateway on, the URI the drivers use, the scenario files of each
# target and the check of what a native Taba consumer reads.
#
# For `source` from lib.sh.

GW_LANGUAGES=(csharp java rust go python node)

# The scenario files of a driver run, in order: everything in one run (one prefix, one process).
GW_REFERENCE_FILES=(reference/queues.scn reference/consume.scn reference/confirms.scn reference/properties.scn
                    reference/fanout.scn reference/routing.scn reference/dead-letter.scn
                    reference/streams.scn reference/rpc.scn reference/tx.scn)
# The reference files that need a RabbitMQ plugin: always on Taba, on the reference only with the plugin
# (gw_reference_extra_files of reference.sh).
GW_PLUGIN_FILES=(reference/delayed.scn)
GW_TABA_FILES=("${GW_REFERENCE_FILES[@]}" "${GW_PLUGIN_FILES[@]}" taba/auth.scn taba/limits-queues.scn taba/limits-routing.scn taba/limits-dlx.scn taba/native.scn)
# The cross-language ring: one setup file, then every language publishes and the next one reads.
GW_CROSS=(reference/cross-setup.scn reference/cross-publish.scn reference/cross-drain.scn)

gw_taba_env() { echo "-e TABA_GATEWAY_AMQP_ENABLED=true -e TABA_GATEWAY_AMQP_PORT=5672"; }

# The user is ignored by the gateway: the name of the token is what the documentation recommends.
gw_taba_uri() { echo "amqp://gb-ok:$1@$GW_NODE:5672"; }

# Reads the queue of scenarios/amqp/taba/native.scn with the Taba API, the way a native consumer does, and prints "ok" if
# both messages are there, "missing" if the topic does not exist, or what went wrong.
gw_native_check() { # gw_native_check <topic> <lang>
  local out
  out="$(gw_taba_api GET "/topics/$1/messages?maxMessages=10&waitTime=2&visibilityTimeout=30")"
  case "$out" in
    404*) echo missing ;;
    200*) if printf '%s' "$out" | grep -q "native-from-$2" && printf '%s' "$out" | grep -q "caf.*-native-$2"; then echo ok; else echo "unexpected messages: ${out:0:200}"; fi ;;
    *) echo "unexpected answer: ${out:0:200}" ;;
  esac
}

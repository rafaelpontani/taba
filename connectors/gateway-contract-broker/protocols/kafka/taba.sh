#!/usr/bin/env bash
# What a Taba node needs for the Kafka suite: the gateway on, advertised at the container's name, the bootstrap address
# the drivers use (SASL/PLAIN with a Taba token as the password), the scenario files of each target and the check of
# what a native Taba consumer reads of a stream.
#
# For `source` from lib.sh.

GW_LANGUAGES=(csharp java rust go python node)

GW_REFERENCE_FILES=(reference/topics.scn reference/produce-fetch.scn reference/compression.scn reference/groups.scn reference/admin.scn
                    reference/transactions.scn reference/transactions-offsets.scn)
GW_TABA_FILES=("${GW_REFERENCE_FILES[@]}" taba/native.scn)
GW_CROSS=(reference/cross-setup.scn reference/cross-publish.scn reference/cross-drain.scn)

gw_taba_env() {
  echo "-e TABA_GATEWAY_KAFKA_ENABLED=true -e TABA_GATEWAY_KAFKA_PORT=9092 -e TABA_GATEWAY_KAFKA_ADVERTISED_ADDRESS=$GW_NODE:9092"
}

# kafka://host:port: the drivers take the credentials of --cred (SASL/PLAIN).
gw_taba_uri() { echo "kafka://$GW_NODE:9092"; }

# Reads partition 0 of the stream of scenarios/kafka/taba/native.scn with the Taba API, the way a native consumer does,
# and prints "ok" if both records are there, "missing" if the stream does not exist, or what went wrong. A record that
# is not UTF-8 JSON comes back in base64 (`bodyEncoding`), so the bodies are decoded before they are compared.
gw_native_check() { # gw_native_check <topic> <lang>
  docker run --rm --network "$GW_NETWORK" -e URL="http://$GW_NODE:8080" -e TOKEN="$GW_ADMIN_TOKEN" -e TOPIC="$1" \
    -e LANG_NAME="$2" "$GW_NODE_IMAGE" node -e '
    (async () => {
      const r = await fetch(process.env.URL + "/topics/" + process.env.TOPIC + "/messages?partition=0&from=earliest&maxMessages=10",
        { headers: { Authorization: "Bearer " + process.env.TOKEN } });
      const text = await r.text();
      if (r.status === 404) { process.stdout.write("missing"); return; }
      if (r.status !== 200) { process.stdout.write("unexpected answer: " + r.status + " " + text.slice(0, 200)); return; }
      const bodies = JSON.parse(text).messages.map((m) => typeof m.body === "string"
        ? Buffer.from(m.body, m.bodyEncoding === "base64" ? "base64" : "utf8").toString("utf8") : JSON.stringify(m.body));
      const lang = process.env.LANG_NAME;
      const plain = bodies.includes("native-from-" + lang);
      const accented = bodies.includes("café-native-" + lang);
      process.stdout.write(plain && accented ? "ok" : "unexpected records: " + JSON.stringify(bodies).slice(0, 200));
    })().catch((e) => { process.stdout.write("unexpected answer: " + e.message); });'
}

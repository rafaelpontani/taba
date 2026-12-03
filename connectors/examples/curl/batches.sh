# connectors/examples/curl/batches.sh
TABA="${TABA_URL:-http://localhost:8080}"
JSON='Content-Type: application/json'

curl -sf -X PUT "$TABA/topics/readings" -H "$JSON" -d '{"type": "queue"}' > /dev/null

# Ten messages in one request; each item has its own result.
items=$(for i in $(seq 1 10); do
  echo "{\"body\": \"reading-$i\", \"contentType\": \"text/plain; charset=utf-8\"}"
done | jq -s .)
reply=$(curl -sf -X POST "$TABA/topics/readings/messages/batch" -H "$JSON" -d "{\"messages\": $items}")
echo "published $(echo "$reply" | jq '[.results[] | select(.status < 300)] | length') messages in one call"

confirmed=0
while [ "$confirmed" -lt 10 ]; do
  reply=$(curl -sf "$TABA/topics/readings/messages?maxMessages=10&waitTime=5")
  count=$(echo "$reply" | jq '.messages | length')
  [ "$count" -gt 0 ] || continue
  # One request confirms all of them.
  acks=$(echo "$reply" | jq '{messages: [.messages[] | {id, receiptToken}]}')
  result=$(curl -sf -X POST "$TABA/topics/readings/messages/ack" -H "$JSON" -d "$acks")
  confirmed=$((confirmed + $(echo "$result" | jq '[.results[] | select(.status < 300)] | length')))
  echo "confirmed $count in one call"
done
echo "all $confirmed confirmed"

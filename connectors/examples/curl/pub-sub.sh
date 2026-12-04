# connectors/examples/curl/pub-sub.sh
TABA="${TABA_URL:-http://localhost:8080}"
JSON='Content-Type: application/json'

# One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
curl -sf -X PUT "$TABA/topics/events-billing" -H "$JSON" -d '{"type": "queue"}' > /dev/null
curl -sf -X PUT "$TABA/topics/events-shipping" -H "$JSON" -d '{"type": "queue"}' > /dev/null
curl -sf -X PUT "$TABA/topics/events" -H "$JSON" -d '{"type": "distributor", "prefixes": ["events-"]}' > /dev/null

reply=$(curl -sf -X POST "$TABA/topics/events/messages" -H "$JSON" -d '{"event": "order-created", "order": 9001}')
echo "copied to $(echo "$reply" | jq .matched) queues"

for queue in events-billing events-shipping; do
  reply=$(curl -sf "$TABA/topics/$queue/messages?waitTime=5")
  echo "$queue got $(echo "$reply" | jq -c '.messages[0].body')"
  id=$(echo "$reply" | jq -r '.messages[0].id')
  receipt=$(echo "$reply" | jq -r '.messages[0].receiptToken')
  curl -sf -X DELETE "$TABA/topics/$queue/messages/$id?receiptToken=$receipt"
done

# connectors/examples/curl/first-app.sh
TABA="${TABA_URL:-http://localhost:8080}"

# 1. Declare the queue: creates it, or leaves it as it is when it already exists.
curl -sf -X PUT "$TABA/topics/orders" -H 'Content-Type: application/json' -d '{"type": "queue"}' > /dev/null

# 2. Publish a JSON message: the answer carries its id.
curl -sf -X POST "$TABA/topics/orders/messages" -H 'Content-Type: application/json' -d '{"order": 9001}'
echo

# 3. Consume, waiting up to 5 s for a message (long polling).
reply=$(curl -sf "$TABA/topics/orders/messages?waitTime=5")
echo "received $reply"

# 4. Confirm it (ack) with its id and its receiptToken.
id=$(echo "$reply" | jq -r '.messages[0].id')
receipt=$(echo "$reply" | jq -r '.messages[0].receiptToken')
curl -sf -X DELETE "$TABA/topics/orders/messages/$id?receiptToken=$receipt"
echo confirmed

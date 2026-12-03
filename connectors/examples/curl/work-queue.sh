# connectors/examples/curl/work-queue.sh
TABA="${TABA_URL:-http://localhost:8080}"
JSON='Content-Type: application/json'

# A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
curl -sf -X PUT "$TABA/topics/jobs" -H "$JSON" -d '{"type": "queue", "maxDeliveries": 3}' > /dev/null
for job in job-1 job-2 job-3; do
  curl -sf -X POST "$TABA/topics/jobs/messages" -H 'Content-Type: text/plain' -d "$job" > /dev/null
done

finished=0
while [ "$finished" -lt 3 ]; do
  # Each message taken stays invisible to the other consumers for 2 s.
  reply=$(curl -sf "$TABA/topics/jobs/messages?maxMessages=10&waitTime=5&visibilityTimeout=2")
  while read -r id receipt count body; do
    [ -n "$id" ] || continue
    if [ "$body" = job-2 ] && [ "$count" = 1 ]; then
      echo "job-2 failed, it will come back"   # no ack: back in the queue when the 2 s are over
      continue
    fi
    echo "done $body (delivery $count)"
    curl -sf -X DELETE "$TABA/topics/jobs/messages/$id?receiptToken=$receipt"
    finished=$((finished + 1))
  done < <(echo "$reply" | jq -r '.messages[] | "\(.id) \(.receiptToken) \(.deliveryCount) \(.body)"')
done

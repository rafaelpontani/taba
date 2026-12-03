# connectors/examples/curl/fifo.sh
TABA="${TABA_URL:-http://localhost:8080}"
TEXT='Content-Type: text/plain'

curl -sf -X PUT "$TABA/topics/payments" -H 'Content-Type: application/json' -d '{"type": "queue", "fifo": true}' > /dev/null

# The order holds within a group; the deduplication id makes a repeated publication count once.
publish() { # publish <deduplication id> <body>
  curl -sf -X POST "$TABA/topics/payments/messages?groupId=customer-42&deduplicationId=$1" -H "$TEXT" -d "$2"
}
publish p1 'debit 10' > /dev/null
publish p2 'credit 5' > /dev/null
publish p3 'debit 3' > /dev/null
if [ "$(publish p1 'debit 10' | jq .duplicate)" = true ]; then
  echo "the repeated publication was recognized as a duplicate"
fi

received=0
while [ "$received" -lt 3 ]; do
  reply=$(curl -sf "$TABA/topics/payments/messages?maxMessages=10&waitTime=5")
  while IFS=$'\t' read -r id receipt body; do
    [ -n "$id" ] || continue
    echo "received $body"
    # The next one of the group is only delivered after this ack.
    curl -sf -X DELETE "$TABA/topics/payments/messages/$id?receiptToken=$receipt"
    received=$((received + 1))
  done < <(echo "$reply" | jq -r '.messages[] | [.id, .receiptToken, .body] | @tsv')
done

package taba

import (
	"context"
	"crypto/rand"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"strconv"
	"time"
)

// Transaction is a transaction being put together (doc 55): messages to acknowledge and messages to publish that take
// effect all or none, in one call. It lives only in memory until Commit: a process that stops before it left nothing
// behind. It is born with its ID, so a commit that got no answer is sent again, by the connector or by the caller, and
// is applied once. It is not safe for concurrent use.
type Transaction struct {
	client  *Client
	id      string
	settle  [][]byte
	publish [][]byte
}

// TransactionStatus is what became of a transaction.
type TransactionStatus string

const (
	// TransactionCommitted: committed and applied.
	TransactionCommitted TransactionStatus = "committed"
	// TransactionCommitting: committed, and still being applied by the server, which goes on by itself. Not an error.
	TransactionCommitting TransactionStatus = "committing"
	// TransactionAborted: nothing of it was applied. Only GetTransaction answers it: a commit returns an error.
	TransactionAborted TransactionStatus = "aborted"
)

// TransactionResult is what became of a transaction.
type TransactionResult struct {
	ID     string
	Status TransactionStatus
	// Results has one item per publication, in the order they were added.
	Results []TransactionItem
	Raw     string
}

// TransactionItem is where a publication of a transaction went.
type TransactionItem struct {
	Topic string
	// ID is the message id (queues; on a FIFO queue or a stream, once it was applied).
	ID string
	// Duplicate: FIFO queue only.
	Duplicate *bool
	// Partition and Offset: stream only, the offset once it was applied.
	Partition *int
	Offset    *int64
	// Deliveries: distributor only, one per queue and stream the message reached.
	Deliveries []TransactionItem
}

// Transaction starts a transaction in memory; nothing reaches the server before its Commit.
func (c *Client) Transaction() *Transaction {
	return &Transaction{client: c, id: newID(time.Now())}
}

// GetTransaction is GET /transactions/{id}: what became of a transaction this token sent.
func (c *Client) GetTransaction(ctx context.Context, id string) (*TransactionResult, error) {
	reply, err := c.t.send(ctx, &apiCall{method: "GET", path: "/transactions/" + segment(id)})
	if err != nil {
		return nil, err
	}
	return parseTransaction(reply.body)
}

// ID is a GUID v7. The server remembers what became of it for transactions.retention (1 h).
func (t *Transaction) ID() string { return t.id }

// IsEmpty tells that nothing was added to it.
func (t *Transaction) IsEmpty() bool { return len(t.settle) == 0 && len(t.publish) == 0 }

// Ack: the message leaves the queue.
func (t *Transaction) Ack(topic string, message *Message) *Transaction {
	return t.add(topic, message, "ack")
}

// Release: the message goes back to the queue, ready at once.
func (t *Transaction) Release(topic string, message *Message) *Transaction {
	return t.add(topic, message, "release")
}

// DeadLetter: the message goes to the queue's dead-letter. Not on a FIFO queue.
func (t *Transaction) DeadLetter(topic string, message *Message) *Transaction {
	return t.add(topic, message, "deadLetter")
}

func (t *Transaction) add(topic string, message *Message, action string) *Transaction {
	var item jsonObject
	item.put("topic", topic)
	item.put("id", message.ID)
	item.put("receiptToken", message.ReceiptToken)
	item.put("action", action)
	t.settle = append(t.settle, item.bytes())
	return t
}

// Publish publishes on a queue, a FIFO queue or a distributor.
func (t *Transaction) Publish(topic string, message BatchMessage) *Transaction {
	var item jsonObject
	item.put("topic", topic)
	putMessage(&item, message)
	t.publish = append(t.publish, item.bytes())
	return t
}

// PublishText publishes a text (text/plain; charset=utf-8).
func (t *Transaction) PublishText(topic, text string) *Transaction {
	return t.Publish(topic, BatchMessage{Body: []byte(text), ContentType: "text/plain; charset=utf-8"})
}

// PublishJSON serializes value now, with json.Marshal: what changes in it later does not change the message.
func (t *Transaction) PublishJSON(topic string, value interface{}) error {
	if value == nil {
		return clientError("client.invalid-request", "value is required")
	}
	data, err := json.Marshal(value)
	if err != nil {
		return clientError("client.invalid-request", "cannot serialize the value: %s", err)
	}
	t.Publish(topic, BatchMessage{Body: data, ContentType: "application/json"})
	return nil
}

// Commit is POST /transactions. A 503, a 502, a 504 and a failure of the network are repeated with the same ID, and
// calling it again after an error is safe while the server remembers it. The error 409 transaction.aborted says that
// nothing was applied: a message was no longer this consumer's.
func (t *Transaction) Commit(ctx context.Context) (*TransactionResult, error) {
	var o jsonObject
	o.put("id", t.id)
	o.putRaw("settle", jsonList(t.settle))
	o.putRaw("publish", jsonList(t.publish))
	body := o.bytes()
	for attempt := 1; ; attempt++ {
		call := (&apiCall{method: "POST", path: "/transactions", retryGateway: true}).withJSON(body)
		reply, err := t.client.t.send(ctx, call)
		if err == nil {
			return parseTransaction(reply.body)
		}
		// The answer was lost after the request went out: only the same id makes sending it again safe.
		e, ok := err.(*Error)
		lost := ok && (e.Code == "client.network" || e.Code == "client.timeout")
		if !lost || attempt >= t.client.config.MaxAttempts {
			return nil, err
		}
		shift := uint(attempt - 1)
		if shift > 6 {
			shift = 6
		}
		if err := t.client.t.sleep(ctx, time.Duration(1<<shift)*time.Second); err != nil {
			return nil, err
		}
	}
}

func jsonList(items [][]byte) []byte {
	out := []byte{'['}
	for i, item := range items {
		if i > 0 {
			out = append(out, ',')
		}
		out = append(out, item...)
	}
	return append(out, ']')
}

// putMessage writes a message to publish: the bytes in base64, and the other fields only when given.
func putMessage(item *jsonObject, m BatchMessage) {
	item.put("body", base64.StdEncoding.EncodeToString(m.Body))
	item.put("bodyEncoding", "base64")
	if m.ContentType != "" {
		item.put("contentType", m.ContentType)
	}
	if m.GroupID != "" {
		item.put("groupId", m.GroupID)
	}
	if m.DeduplicationID != "" {
		item.put("deduplicationId", m.DeduplicationID)
	}
}

func parseTransaction(raw []byte) (*TransactionResult, error) {
	f, err := parseFields(raw)
	if err != nil {
		return nil, invalid("transaction", err)
	}
	r := &TransactionResult{Raw: string(raw)}
	var status string
	var errs [3]error
	r.ID, _, errs[0] = f.str("id")
	status, _, errs[1] = f.str("status")
	r.Status = TransactionStatus(status)
	r.Results, errs[2] = parseTransactionItems(f.raw("results"))
	if err := firstError(errs[:]...); err != nil {
		return nil, invalid("transaction", err)
	}
	return r, nil
}

func parseTransactionItems(listing []byte) ([]TransactionItem, error) {
	found := []TransactionItem{}
	if listing == nil {
		return found, nil
	}
	items, err := arrayItems(listing)
	if err != nil {
		return nil, err
	}
	for _, raw := range items {
		f, err := parseFields(raw)
		if err != nil {
			return nil, err
		}
		var item TransactionItem
		var errs [6]error
		item.Topic, _, errs[0] = f.str("topic")
		item.ID, _, errs[1] = f.str("id")
		item.Duplicate, errs[2] = f.boolean("duplicate")
		item.Partition, errs[3] = f.integer("partition")
		if offset := f.raw("offset"); offset != nil {
			var n int64
			n, errs[4] = strconv.ParseInt(string(offset), 10, 64)
			item.Offset = &n
		}
		item.Deliveries, errs[5] = parseTransactionItems(f.raw("deliveries"))
		if err := firstError(errs[:]...); err != nil {
			return nil, err
		}
		found = append(found, item)
	}
	return found, nil
}

// newID is a GUID v7: the instant, and random bits.
func newID(now time.Time) string {
	var b [16]byte
	if _, err := rand.Read(b[6:]); err != nil {
		panic("taba: no random source: " + err.Error())
	}
	ms := uint64(now.UnixNano() / int64(time.Millisecond))
	for i := 0; i < 6; i++ {
		b[i] = byte(ms >> uint(40-8*i))
	}
	b[6] = 0x70 | b[6]&0x0f
	b[8] = 0x80 | b[8]&0x3f
	text := hex.EncodeToString(b[:])
	return text[:8] + "-" + text[8:12] + "-" + text[12:16] + "-" + text[16:20] + "-" + text[20:]
}

package taba

import (
	"encoding/json"
	"errors"
	"regexp"
	"strconv"
	"testing"
	"time"
)

const transactionDone = `{"id":"t","status":"committed","results":[{"topic":"invoices","id":"m9"},` +
	`{"topic":"events","deliveries":[{"topic":"log","partition":2,"offset":7}]}]}`

func received(id string) *Message { return &Message{ID: id, ReceiptToken: "rt-" + id} }

func pollOf(id string) answer {
	return reply(200, map[string]interface{}{"messages": []interface{}{messageJSON(id, "{}")}})
}

var abortedReply = reply(409, `{"code":"transaction.aborted","message":"m"}`)

// UC: UC-CNT-049
func TestATransactionIsOneCallWithEverythingInIt(t *testing.T) {
	f := newFixture(t)
	defer f.close()
	f.server.reply(reply(200, transactionDone))
	tx := f.client.Transaction()
	assertEqual(t, true, tx.IsEmpty(), "empty")
	tx.Ack("orders", received("m1")).Release("orders", received("m2")).DeadLetter("orders", received("m3")).
		Publish("invoices", BatchMessage{Body: []byte{0, 255}, GroupID: "g", DeduplicationID: "d"}).
		PublishText("invoices", "a")
	if err := tx.PublishJSON("events", map[string]int{"n": 1}); err != nil {
		t.Fatal(err)
	}
	assertError(t, "client.invalid-request", tx.PublishJSON("events", make(chan int)))
	assertEqual(t, 0, f.server.count(), "nothing leaves before the commit")
	result, err := tx.Commit(ctxb)
	if err != nil {
		t.Fatal(err)
	}
	assertEqual(t, 1, f.server.count(), "one call")
	assertEqual(t, "POST", f.server.all()[0].Method, "method")
	assertEqual(t, `{"id":"`+tx.ID()+`","settle":[`+
		`{"topic":"orders","id":"m1","receiptToken":"rt-m1","action":"ack"},`+
		`{"topic":"orders","id":"m2","receiptToken":"rt-m2","action":"release"},`+
		`{"topic":"orders","id":"m3","receiptToken":"rt-m3","action":"deadLetter"}],"publish":[`+
		`{"topic":"invoices","body":"AP8=","bodyEncoding":"base64","groupId":"g","deduplicationId":"d"},`+
		`{"topic":"invoices","body":"YQ==","bodyEncoding":"base64","contentType":"text/plain; charset=utf-8"},`+
		`{"topic":"events","body":"eyJuIjoxfQ==","bodyEncoding":"base64","contentType":"application/json"}]}`,
		f.server.all()[0].text(), "body")
	assertEqual(t, TransactionCommitted, result.Status, "status")
	assertEqual(t, "m9", result.Results[0].ID, "id")
	assertEqual(t, 2, *result.Results[1].Deliveries[0].Partition, "partition")
	assertEqual(t, int64(7), *result.Results[1].Deliveries[0].Offset, "offset")
}

// UC: UC-CNT-049
func TestTheIDOfATransactionIsAGuidV7OfNowAndNoTwoAreTheSame(t *testing.T) {
	form := regexp.MustCompile("^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
	now := time.Now()
	seen := map[string]bool{}
	for i := 0; i < 1000; i++ {
		id := newID(now)
		if !form.MatchString(id) {
			t.Fatal(id)
		}
		ms, _ := strconv.ParseInt(id[:8]+id[9:13], 16, 64)
		assertEqual(t, now.UnixNano()/int64(time.Millisecond), ms, "the instant")
		seen[id] = true
	}
	assertEqual(t, 1000, len(seen), "different")
}

// UC: UC-CNT-049
func TestACommitWithNoAnswerIsSentAgainWithTheSameIDAndContent(t *testing.T) {
	f := newFixture(t)
	defer f.close()
	f.server.reply(reply(503, `{"code":"cluster.quorum-lost"}`), destroyed, destroyed, reply(202, `{"id":"t","status":"committing","results":[]}`))
	tx := f.client.Transaction().PublishText("invoices", "a")
	result, err := tx.Commit(ctxb)
	if err != nil {
		t.Fatal(err)
	}
	assertEqual(t, TransactionCommitting, result.Status, "not an error")
	assertEqual(t, 4, f.server.count(), "calls")
	for _, r := range f.server.all() {
		assertEqual(t, f.server.all()[0].text(), r.text(), "the same content")
	}

	// A refusal is not sent again.
	f.server.reply(abortedReply)
	_, err = tx.Commit(ctxb)
	assertError(t, "transaction.aborted", err)
	assertEqual(t, 5, f.server.count(), "calls")

	f.server.reply(reply(200, `{"id":"t","status":"aborted","results":[]}`))
	result, err = f.client.GetTransaction(ctxb, tx.ID())
	if err != nil {
		t.Fatal(err)
	}
	assertEqual(t, TransactionAborted, result.Status, "status")
}

// UC: UC-CNT-050
func TestAHandlerThatUsesTheTransactionAcknowledgesInIt(t *testing.T) {
	f := newFixture(t)
	defer f.close()
	f.client.t.sleep = blockingSleep
	publish := func(mc *MessageContext) error {
		mc.Transaction().PublishText("invoices", "a")
		return nil
	}
	sent := func(n int) (body struct {
		Settle  []struct{ ReceiptToken string }
		Publish []struct{ Topic string }
	}) {
		if err := json.Unmarshal(f.server.all()[n].Body, &body); err != nil {
			t.Fatal(err)
		}
		return
	}
	f.server.reply(pollOf("m1"), reply(200, transactionDone))
	if _, err := f.client.ConsumeWith(ctxb, "orders", nil, publish); err != nil {
		t.Fatal(err)
	}
	assertEqual(t, 2, f.server.count(), "no ack of its own")
	assertEqual(t, "rt-m1", sent(1).Settle[0].ReceiptToken, "the ack")
	assertEqual(t, "invoices", sent(1).Publish[0].Topic, "the publication")

	// The message stays, and what was published goes out.
	f.server.reply(pollOf("m2"), reply(200, transactionDone))
	_, err := f.client.ConsumeWith(ctxb, "orders", nil, func(mc *MessageContext) error {
		mc.Delete = false
		return publish(mc)
	})
	if err != nil {
		t.Fatal(err)
	}
	assertEqual(t, 0, len(sent(3).Settle), "no ack")

	// An error publishes nothing, and an aborted transaction is an error of the call.
	f.server.reply(pollOf("m3"))
	boom := errors.New("boom")
	_, err = f.client.ConsumeWith(ctxb, "orders", nil, func(mc *MessageContext) error {
		publish(mc)
		return boom
	})
	assertEqual(t, boom, err, "the handler's error")
	assertEqual(t, 5, f.server.count(), "calls")
	f.server.reply(pollOf("m4"), abortedReply)
	_, err = f.client.ConsumeWith(ctxb, "orders", nil, publish)
	assertError(t, "transaction.aborted", err)
}

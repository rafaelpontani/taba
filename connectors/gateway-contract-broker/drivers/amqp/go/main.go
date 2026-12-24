// The Go driver of the broker gateway contract tests (connectors/gateway-contract-broker/README.md): reads the scenario
// files and runs each line through the AMQP client of the variant, the way an application would. Prints one `RESULT` line
// per scenario line.
//
//	driver --uri amqp://user:password@host:5672 --cred name=user:password ... \
//	    --prefix gb-go-0101 --lang go --variant current --scenario file.scn ...
package main

import (
	"bufio"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"net"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"time"
)

// clientVersion is set by build-and-run.sh (-ldflags -X).
var clientVersion = "unknown"

var (
	args  = map[string]string{}
	files []string
	creds = map[string][2]string{}
	base  *url.URL
)

func parseArgs() {
	a := os.Args[1:]
	for i := 0; i+1 < len(a); i += 2 {
		key, value := strings.TrimPrefix(a[i], "--"), a[i+1]
		switch key {
		case "scenario":
			files = append(files, value)
		case "cred":
			name, pair, _ := strings.Cut(value, "=")
			user, password, _ := strings.Cut(pair, ":")
			creds[name] = [2]string{user, password}
		default:
			args[key] = value
		}
	}
	var err error
	base, err = url.Parse(args["uri"])
	if err != nil {
		panic(err)
	}
}

func reachable() bool {
	port := base.Port()
	if port == "" {
		port = "5672"
	}
	c, err := net.DialTimeout("tcp", net.JoinHostPort(base.Hostname(), port), 3*time.Second)
	if err != nil {
		return false
	}
	c.Close()
	return true
}

// amqpError is an answer of the broker that closed the channel or the connection.
type amqpError struct {
	code   string
	closed string
	text   string
}

func (e *amqpError) Error() string { return e.code + " " + e.closed + ": " + e.text }

// ---- the connection the scenario lines share ----------------------------------------------------------------------------

type state struct {
	conn     *Connection
	ch       *Channel
	confirm  bool
	confirms chan Confirmation
	returns  chan Return
	chClose  chan *AmqpErr
	conClose chan *AmqpErr
	user     string
	password string
	vhost    *string
}

var st state

func uriNow() string {
	u := url.URL{Scheme: "amqp", User: url.UserPassword(st.user, st.password), Host: base.Host}
	if st.vhost != nil {
		u.Path = "/" + *st.vhost
		u.RawPath = "/" + url.PathEscape(*st.vhost)
	}
	return u.String()
}

func dropConnection() {
	if st.conn != nil && !st.conn.IsClosed() {
		st.conn.Close()
	}
	st.conn, st.ch, st.confirm = nil, nil, false
}

func connection() (*Connection, error) {
	if st.conn == nil || st.conn.IsClosed() {
		st.conn, st.ch, st.confirm = nil, nil, false
		c, err := dial(uriNow())
		if err != nil {
			// The client turns the close of the handshake into its own errors: back to the codes of the broker.
			if errors.Is(err, errCredentials) {
				return nil, &amqpError{"403", "connection", err.Error()}
			}
			if errors.Is(err, errVhost) {
				return nil, &amqpError{"530", "connection", err.Error()}
			}
			var ae *AmqpErr
			if errors.As(err, &ae) {
				return nil, &amqpError{strconv.Itoa(ae.Code), "connection", ae.Reason}
			}
			return nil, err
		}
		st.conn = c
		st.conClose = c.NotifyClose(make(chan *AmqpErr, 1))
	}
	return st.conn, nil
}

func channel() (*Channel, error) {
	c, err := connection()
	if err != nil {
		return nil, err
	}
	if st.ch == nil {
		ch, err := c.Channel()
		if err != nil {
			return nil, classify(err)
		}
		st.ch, st.confirm = ch, false
		st.returns = ch.NotifyReturn(make(chan Return, 64))
		st.chClose = ch.NotifyClose(make(chan *AmqpErr, 1))
	}
	return st.ch, nil
}

// classify turns an error of the client into an amqpError when the broker closed the channel or the connection.
func classify(err error) error {
	if err == nil {
		return nil
	}
	var ae *AmqpErr
	if errors.As(err, &ae) {
		time.Sleep(50 * time.Millisecond)
		closed := "channel"
		if st.conn == nil || st.conn.IsClosed() {
			closed = "connection"
		}
		if !ae.Server {
			// "channel/connection is not open" is the client's own error: the reason is the close the broker sent.
			if real := closeReason(closed); real != nil {
				ae = real
			}
		}
		if closed == "connection" {
			st.conn = nil
		}
		st.ch, st.confirm = nil, false
		return &amqpError{strconv.Itoa(ae.Code), closed, ae.Reason}
	}
	return err
}

// closeReason is the error the broker closed the channel (or the connection) with, as the client reported it.
func closeReason(closed string) *AmqpErr {
	source := st.chClose
	if closed == "connection" {
		source = st.conClose
	}
	if source == nil {
		return nil
	}
	select {
	case e := <-source:
		return e
	case <-time.After(time.Second):
		return nil
	}
}

// barrier makes a synchronous call after an asynchronous one (ack, nack, publish without confirms), so that a channel the
// broker closed in the meantime shows up on this line and not on the next one.
func barrier() error {
	ch, err := channel()
	if err != nil {
		return err
	}
	return classify(ch.ExchangeDeclarePassive("amq.direct", "direct", true, false, false, false, nil))
}

// ---- the scenario language -------------------------------------------------------------------------------------------

var variableRe = regexp.MustCompile(`\{p\}|\{lang\}|\{prev\}|\$([A-Za-z0-9_]+)\.([A-Za-z0-9_]+)`)

type result map[string]interface{}

func unquote(s string) string {
	v, err := url.PathUnescape(s)
	if err != nil {
		return s
	}
	return v
}

func expand(value string, vars map[string]result) string {
	var out strings.Builder
	last := 0
	for _, m := range variableRe.FindAllStringSubmatchIndex(value, -1) {
		out.WriteString(unquote(value[last:m[0]]))
		switch whole := value[m[0]:m[1]]; whole {
		case "{p}":
			out.WriteString(args["prefix"])
		case "{lang}":
			out.WriteString(args["lang"])
		case "{prev}":
			out.WriteString(args["prev"])
		default:
			name, field := value[m[2]:m[3]], value[m[4]:m[5]]
			if v, ok := vars[name][field]; ok {
				out.WriteString(fmt.Sprint(v))
			}
		}
		last = m[1]
	}
	out.WriteString(unquote(value[last:]))
	return out.String()
}

var expectRe = regexp.MustCompile(`^([A-Za-z0-9_.-]+)(>=|<=|!=|=|~)(.*)$`)

type expectation struct{ key, op, want string }

func parseLine(text string, vars map[string]result) (string, map[string]string, map[string]string, []expectation) {
	head, tail, _ := strings.Cut(text, " => ")
	parts := strings.Fields(head)
	params, raw := map[string]string{}, map[string]string{}
	for _, part := range parts[1:] {
		k, v, _ := strings.Cut(part, "=")
		raw[k] = v
		params[k] = expand(v, vars)
	}
	var expects []expectation
	for _, token := range strings.Fields(tail) {
		m := expectRe.FindStringSubmatch(token)
		expects = append(expects, expectation{m[1], m[2], expand(m[3], vars)})
	}
	return parts[0], params, raw, expects
}

// items splits a list parameter on the raw commas, then decodes each item (so %2C is a comma inside an item).
func items(raw string, vars map[string]result) []string {
	if raw == "" {
		return nil
	}
	var out []string
	for _, x := range strings.Split(raw, ",") {
		out = append(out, expand(x, vars))
	}
	return out
}

func check(r result, expects []expectation) string {
	for _, e := range expects {
		if e.key == "error" {
			continue
		}
		got := ""
		if v, ok := r[e.key]; ok && v != nil {
			got = fmt.Sprint(v)
		}
		var ok bool
		switch {
		case e.op == "=" && e.want == "*":
			ok = got != ""
		case e.op == "=":
			ok = got == e.want
		case e.op == "!=":
			ok = got != e.want
		case e.op == "~":
			ok = strings.Contains(got, e.want)
		default:
			g, err1 := strconv.ParseFloat(got, 64)
			w, err2 := strconv.ParseFloat(e.want, 64)
			ok = err1 == nil && err2 == nil && ((e.op == ">=" && g >= w) || (e.op == "<=" && g <= w))
		}
		if !ok {
			if len(got) > 200 {
				got = got[:200]
			}
			return fmt.Sprintf("%s%s%s but was '%s'", e.key, e.op, e.want, got)
		}
	}
	return ""
}

// ---- values: from the scenario to AMQP, from AMQP to the text the scenario compares ---------------------------------------

func fieldValue(typ, text string) interface{} {
	switch typ {
	case "str":
		return text
	case "int":
		n, _ := strconv.ParseInt(text, 10, 32)
		return int32(n)
	case "long":
		n, _ := strconv.ParseInt(text, 10, 64)
		return n
	case "bool":
		return text == "true"
	case "float":
		f, _ := strconv.ParseFloat(text, 64)
		return f
	case "bytes":
		b, _ := base64.StdEncoding.DecodeString(text)
		return b
	case "timestamp":
		n, _ := strconv.ParseInt(text, 10, 64)
		return time.Unix(n, 0).UTC()
	case "table":
		var m map[string]interface{}
		json.Unmarshal([]byte(text), &m)
		return toTable(m)
	case "array":
		var a []interface{}
		json.Unmarshal([]byte(text), &a)
		return toArray(a)
	}
	panic("unknown field type " + typ)
}

// JSON numbers are float64: integral ones go as 32-bit integers, as a table literal in an application would.
func toField(v interface{}) interface{} {
	switch x := v.(type) {
	case float64:
		if x == math.Trunc(x) && math.Abs(x) < 1<<31 {
			return int32(x)
		}
		return x
	case map[string]interface{}:
		return toTable(x)
	case []interface{}:
		return toArray(x)
	}
	return v
}

func toTable(m map[string]interface{}) Table {
	t := Table{}
	for k, v := range m {
		t[k] = toField(v)
	}
	return t
}

func toArray(a []interface{}) []interface{} {
	out := make([]interface{}, len(a))
	for i, v := range a {
		out[i] = toField(v)
	}
	return out
}

func fieldTable(entries []string) Table {
	if len(entries) == 0 {
		return nil
	}
	t := Table{}
	for _, entry := range entries {
		parts := strings.SplitN(entry, ":", 3)
		t[parts[0]] = fieldValue(parts[1], parts[2])
	}
	return t
}

func plain(v interface{}) interface{} {
	switch x := v.(type) {
	case []byte:
		return "b64:" + base64.StdEncoding.EncodeToString(x)
	case time.Time:
		return x.Unix()
	case Decimal:
		return render(x)
	case Table:
		m := map[string]interface{}{}
		for k, val := range x {
			m[k] = plain(val)
		}
		return m
	case map[string]interface{}:
		m := map[string]interface{}{}
		for k, val := range x {
			m[k] = plain(val)
		}
		return m
	case []interface{}:
		out := make([]interface{}, len(x))
		for i, val := range x {
			out[i] = plain(val)
		}
		return out
	case float32:
		return float64(x)
	}
	return v
}

func render(v interface{}) string {
	switch x := v.(type) {
	case nil:
		return ""
	case bool:
		if x {
			return "true"
		}
		return "false"
	case []byte:
		return "b64:" + base64.StdEncoding.EncodeToString(x)
	case time.Time:
		return strconv.FormatInt(x.Unix(), 10)
	case float64:
		return strconv.FormatFloat(x, 'g', -1, 64)
	case float32:
		return strconv.FormatFloat(float64(x), 'g', -1, 32)
	case Decimal:
		s := strconv.FormatInt(int64(x.Value), 10)
		if x.Scale > 0 {
			for len(s) <= int(x.Scale) {
				s = "0" + s
			}
			s = s[:len(s)-int(x.Scale)] + "." + s[len(s)-int(x.Scale):]
		}
		return s
	case Table, map[string]interface{}, []interface{}:
		b, _ := json.Marshal(plain(x)) // encoding/json sorts the keys of a map
		return string(b)
	}
	return fmt.Sprint(v)
}

func publishing(p, raw map[string]string, vars map[string]result) Publishing {
	pub := Publishing{ContentType: p["contentType"]}
	for _, entry := range items(raw["props"], vars) {
		name, value, _ := strings.Cut(entry, ":")
		n, _ := strconv.ParseInt(value, 10, 64)
		switch name {
		case "contentEncoding":
			pub.ContentEncoding = value
		case "correlationId":
			pub.CorrelationId = value
		case "replyTo":
			pub.ReplyTo = value
		case "messageId":
			pub.MessageId = value
		case "timestamp":
			pub.Timestamp = time.Unix(n, 0)
		case "type":
			pub.Type = value
		case "appId":
			pub.AppId = value
		case "deliveryMode":
			pub.DeliveryMode = uint8(n)
		case "priority":
			pub.Priority = uint8(n)
		case "expiration":
			pub.Expiration = value
		case "userId":
			pub.UserId = value
		}
	}
	pub.Headers = fieldTable(items(raw["headers"], vars))
	return pub
}

func messageFields(d Delivery, r result) result {
	r["empty"] = "false"
	r["tag"] = d.DeliveryTag
	r["redelivered"] = render(d.Redelivered)
	r["exchange"] = d.Exchange
	r["routingKey"] = d.RoutingKey
	r["size"] = len(d.Body)
	r["body"] = strings.ToValidUTF8(string(d.Body), "�")
	r["bodyB64"] = base64.StdEncoding.EncodeToString(d.Body)
	r["contentType"] = d.ContentType
	set := func(name, value string) {
		if value != "" {
			r["prop_"+name] = value
		}
	}
	set("contentEncoding", d.ContentEncoding)
	set("correlationId", d.CorrelationId)
	set("replyTo", d.ReplyTo)
	set("messageId", d.MessageId)
	if !d.Timestamp.IsZero() {
		set("timestamp", strconv.FormatInt(d.Timestamp.Unix(), 10))
	}
	set("type", d.Type)
	set("appId", d.AppId)
	if d.DeliveryMode != 0 {
		set("deliveryMode", strconv.Itoa(int(d.DeliveryMode)))
	}
	if d.Priority != 0 {
		set("priority", strconv.Itoa(int(d.Priority)))
	}
	set("expiration", d.Expiration)
	set("userId", d.UserId)
	// RabbitMQ.Client 7 with confirms marks each publish with a header of its own: the client's, not counted.
	count := 0
	for name := range d.Headers {
		if name != "x-dotnet-pub-seq-no" {
			count++
		}
	}
	r["headers"] = count
	for name, value := range d.Headers {
		r["header_"+name] = render(value)
	}
	if deaths, ok := d.Headers["x-death"].([]interface{}); ok && len(deaths) > 0 {
		if first, ok := deaths[0].(Table); ok {
			r["xdeathReason"] = render(first["reason"])
			r["xdeathQueue"] = render(first["queue"])
			r["xdeathCount"] = render(first["count"])
		}
	}
	return r
}

// ---- the operations --------------------------------------------------------------------------------------------------------

func flag(p map[string]string, key string) bool { return p[key] == "true" }

type op func(p, raw map[string]string, vars map[string]result) (result, error)

func withChannel(fn func(ch *Channel) (result, error)) (result, error) {
	ch, err := channel()
	if err != nil {
		return nil, err
	}
	r, err := fn(ch)
	return r, classify(err)
}

func publishOne(exchange, key string, pub Publishing, mandatory bool) (result, error) {
	ch, err := channel()
	if err != nil {
		return nil, err
	}
	for len(st.returns) > 0 {
		<-st.returns
	}
	r := result{"returned": "false", "confirmed": ""}
	if err := ch.Publish(exchange, key, mandatory, false, pub); err != nil {
		return nil, classify(err)
	}
	if st.confirm {
		c, ok := <-st.confirms
		if !ok {
			// The channel closed before the confirm: the broker refused the publication.
			return nil, classify(&AmqpErr{Code: 504, Reason: "channel closed before the confirm"})
		}
		r["confirmed"] = render(c.Ack)
	} else if err := barrier(); err != nil {
		return nil, err
	}
	select {
	case ret := <-st.returns:
		r["returned"], r["replyCode"] = "true", ret.ReplyCode
	default:
	}
	return r, nil
}

// collect consumes until `count` deliveries arrive or `timeout` passes; the consumer is cancelled at the end and the
// deliveries stay unacknowledged (RabbitMQ does not requeue what a cancelled consumer holds).
func collect(queue string, count int, timeout time.Duration, noAck bool, args Table) ([]Delivery, error) {
	ch, err := channel()
	if err != nil {
		return nil, err
	}
	tag := fmt.Sprintf("gb-%d", time.Now().UnixNano())
	deliveries, err := ch.Consume(queue, tag, noAck, false, false, false, args)
	if err != nil {
		return nil, classify(err)
	}
	var got []Delivery
	deadline := time.After(timeout)
loop:
	for len(got) < count {
		select {
		case d, ok := <-deliveries:
			if !ok {
				break loop
			}
			got = append(got, d)
		case <-deadline:
			break loop
		}
	}
	if err := ch.Cancel(tag, false); err != nil {
		return got, classify(err)
	}
	return got, nil
}

// directReply is an RPC with direct reply-to on one channel: the requester consumes amq.rabbitmq.reply-to (automatic
// acknowledgement) and publishes the request; the server gets it from the queue and publishes the reply to its reply_to;
// the requester receives the reply.
func directReply(queue, body string) (result, error) {
	ch, err := channel()
	if err != nil {
		return nil, err
	}
	tag := fmt.Sprintf("gb-reply-%d", time.Now().UnixNano())
	replies, err := ch.Consume("amq.rabbitmq.reply-to", tag, true, false, false, false, nil)
	if err != nil {
		return nil, classify(err)
	}
	requestTag := tag + "-request"
	requests, err := ch.Consume(queue, requestTag, true, false, false, false, nil)
	if err != nil {
		return nil, classify(err)
	}
	request := Publishing{Body: []byte(body), ReplyTo: "amq.rabbitmq.reply-to", CorrelationId: "rpc-1"}
	if err := ch.Publish("", queue, false, false, request); err != nil {
		return nil, classify(err)
	}
	var got Delivery
	select {
	case got = <-requests:
	case <-time.After(10 * time.Second):
		return nil, fmt.Errorf("the request never reached %s", queue)
	}
	if err := ch.Cancel(requestTag, false); err != nil {
		return nil, classify(err)
	}
	answer := Publishing{Body: []byte("re:" + string(got.Body)), CorrelationId: got.CorrelationId}
	if err := ch.Publish("", got.ReplyTo, false, false, answer); err != nil {
		return nil, classify(err)
	}
	r := result{"replyTo": got.ReplyTo, "reply": "", "correlation": ""}
	select {
	case d := <-replies:
		r["reply"], r["correlation"] = string(d.Body), d.CorrelationId
	case <-time.After(10 * time.Second):
	}
	if err := ch.Cancel(tag, false); err != nil {
		return nil, classify(err)
	}
	return r, nil
}

func consumed(got []Delivery) result {
	r := result{}
	var bodies []string
	var tags []uint64
	var last uint64
	for _, d := range got {
		bodies = append(bodies, string(d.Body))
		tags = append(tags, d.DeliveryTag)
		if d.DeliveryTag > last {
			last = d.DeliveryTag
		}
	}
	if len(got) > 0 {
		messageFields(got[0], r)
		r["lastTag"] = last
	} else {
		r["lastTag"] = ""
	}
	r["count"] = len(got)
	r["bodies"] = strings.Join(bodies, ",")
	sorted := append([]string(nil), bodies...)
	sort.Strings(sorted)
	r["sorted"] = strings.Join(sorted, ",")
	r["_tags"] = tags
	return r
}

func seconds(s string) time.Duration {
	f, _ := strconv.ParseFloat(s, 64)
	return time.Duration(f * float64(time.Second))
}

func tagOf(s string) uint64 {
	n, _ := strconv.ParseUint(s, 10, 64)
	return n
}

var ops = map[string]op{
	"useCredentials": func(p, raw map[string]string, v map[string]result) (result, error) {
		dropConnection()
		c := creds[p["name"]]
		st.user, st.password = c[0], c[1]
		if vh, ok := p["vhost"]; ok {
			st.vhost = &vh
		} else {
			st.vhost = nil
		}
		return result{}, nil
	},
	"closeChannel": func(p, raw map[string]string, v map[string]result) (result, error) {
		ch, err := channel()
		if err != nil {
			return nil, err
		}
		st.ch, st.confirm = nil, false
		return result{}, classify(ch.Close())
	},
	"closeConnection": func(p, raw map[string]string, v map[string]result) (result, error) {
		if _, err := connection(); err != nil {
			return nil, err
		}
		dropConnection()
		return result{}, nil
	},
	"confirmSelect": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			if !st.confirm {
				if err := ch.Confirm(false); err != nil {
					return nil, err
				}
				st.confirms = ch.NotifyPublish(make(chan Confirmation, 1024))
				st.confirm = true
			}
			return result{}, nil
		})
	},
	"txSelect": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) { return result{}, ch.Tx() })
	},
	"txCommit": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			for len(st.returns) > 0 {
				<-st.returns
			}
			if err := ch.TxCommit(); err != nil {
				return nil, err
			}
			select {
			case ret := <-st.returns:
				return result{"returned": "true", "replyCode": ret.ReplyCode}, nil
			default:
				return result{"returned": "false"}, nil
			}
		})
	},
	"txRollback": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) { return result{}, ch.TxRollback() })
	},
	"qos": func(p, raw map[string]string, v map[string]result) (result, error) {
		n, _ := strconv.Atoi(p["prefetch"])
		return withChannel(func(ch *Channel) (result, error) { return result{}, ch.Qos(n, 0, flag(p, "global")) })
	},
	"declareQueue": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			declare := ch.QueueDeclare
			if flag(p, "passive") {
				declare = ch.QueueDeclarePassive
			}
			q, err := declare(p["name"], flag(p, "durable"), flag(p, "autoDelete"), flag(p, "exclusive"), false, fieldTable(items(raw["args"], v)))
			if err != nil {
				return nil, err
			}
			return result{"queue": q.Name, "messages": q.Messages, "consumers": q.Consumers}, nil
		})
	},
	"deleteQueue": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			n, err := ch.QueueDelete(p["queue"], flag(p, "ifUnused"), flag(p, "ifEmpty"), false)
			return result{"messages": n}, err
		})
	},
	"purgeQueue": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			n, err := ch.QueuePurge(p["queue"], false)
			return result{"messages": n}, err
		})
	},
	"declareExchange": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			declare := ch.ExchangeDeclare
			if flag(p, "passive") {
				declare = ch.ExchangeDeclarePassive
			}
			kind := p["type"]
			if kind == "" {
				kind = "direct"
			}
			return result{}, declare(p["name"], kind, flag(p, "durable"), flag(p, "autoDelete"), flag(p, "internal"), false, fieldTable(items(raw["args"], v)))
		})
	},
	"deleteExchange": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) { return result{}, ch.ExchangeDelete(p["name"], false, false) })
	},
	"bindQueue": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			return result{}, ch.QueueBind(p["queue"], p["key"], p["exchange"], false, fieldTable(items(raw["args"], v)))
		})
	},
	"unbindQueue": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			return result{}, ch.QueueUnbind(p["queue"], p["key"], p["exchange"], fieldTable(items(raw["args"], v)))
		})
	},
	"bindExchange": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			return result{}, ch.ExchangeBind(p["destination"], p["key"], p["source"], false, nil)
		})
	},
	"unbindExchange": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			return result{}, ch.ExchangeUnbind(p["destination"], p["key"], p["source"], false, nil)
		})
	},
	"publish": func(p, raw map[string]string, v map[string]result) (result, error) {
		pub := publishing(p, raw, v)
		if b64, ok := p["bodyB64"]; ok {
			pub.Body, _ = base64.StdEncoding.DecodeString(b64)
		} else {
			pub.Body = []byte(p["body"])
		}
		return publishOne(p["exchange"], p["key"], pub, flag(p, "mandatory"))
	},
	"publishBig": func(p, raw map[string]string, v map[string]result) (result, error) {
		pub := publishing(p, raw, v)
		n, _ := strconv.Atoi(p["size"])
		pub.Body = []byte(strings.Repeat("x", n))
		return publishOne(p["exchange"], p["key"], pub, false)
	},
	"publishMany": func(p, raw map[string]string, v map[string]result) (result, error) {
		ok := 0
		for _, body := range items(raw["bodies"], v) {
			pub := publishing(p, raw, v)
			pub.Body = []byte(body)
			r, err := publishOne(p["exchange"], p["key"], pub, false)
			if err != nil {
				return nil, err
			}
			if r["confirmed"] == "true" {
				ok++
			}
		}
		return result{"ok": ok}, nil
	},
	"get": func(p, raw map[string]string, v map[string]result) (result, error) {
		return withChannel(func(ch *Channel) (result, error) {
			d, ok, err := ch.Get(p["queue"], flag(p, "noAck"))
			if err != nil {
				return nil, err
			}
			if !ok {
				return result{"empty": "true"}, nil
			}
			r := messageFields(d, result{})
			r["messageCount"] = d.MessageCount
			return r, nil
		})
	},
	"directReply": func(p, raw map[string]string, v map[string]result) (result, error) {
		return directReply(p["queue"], p["body"])
	},
	"consume": func(p, raw map[string]string, v map[string]result) (result, error) {
		n, _ := strconv.Atoi(p["count"])
		got, err := collect(p["queue"], n, seconds(p["timeout"]), flag(p, "noAck"), fieldTable(items(raw["args"], v)))
		if err != nil {
			return nil, err
		}
		return consumed(got), nil
	},
	"drainAll": func(p, raw map[string]string, v map[string]result) (result, error) {
		want, _ := strconv.Atoi(p["count"])
		deadline := time.Now().Add(seconds(p["timeout"]))
		var got []Delivery
		for len(got) < want && time.Now().Before(deadline) {
			wait := time.Until(deadline)
			if wait > time.Second {
				wait = time.Second
			}
			batch, err := collect(p["queue"], want-len(got), wait, false, nil)
			if err != nil {
				return nil, err
			}
			for _, d := range batch {
				if err := st.ch.Ack(d.DeliveryTag, false); err != nil {
					return nil, classify(err)
				}
			}
			got = append(got, batch...)
		}
		if err := barrier(); err != nil {
			return nil, err
		}
		return consumed(got), nil
	},
	"ack": func(p, raw map[string]string, v map[string]result) (result, error) {
		r, err := withChannel(func(ch *Channel) (result, error) { return result{}, ch.Ack(tagOf(p["tag"]), flag(p, "multiple")) })
		if err != nil {
			return nil, err
		}
		return r, barrier()
	},
	"ackAll": func(p, raw map[string]string, v map[string]result) (result, error) {
		tags, _ := v[strings.TrimPrefix(p["from"], "$")]["_tags"].([]uint64)
		ch, err := channel()
		if err != nil {
			return nil, err
		}
		for _, tag := range tags {
			if err := ch.Ack(tag, false); err != nil {
				return nil, classify(err)
			}
		}
		return result{"count": len(tags)}, barrier()
	},
	"nack": func(p, raw map[string]string, v map[string]result) (result, error) {
		r, err := withChannel(func(ch *Channel) (result, error) {
			return result{}, ch.Nack(tagOf(p["tag"]), flag(p, "multiple"), p["requeue"] != "false")
		})
		if err != nil {
			return nil, err
		}
		return r, barrier()
	},
	"reject": func(p, raw map[string]string, v map[string]result) (result, error) {
		r, err := withChannel(func(ch *Channel) (result, error) { return result{}, ch.Reject(tagOf(p["tag"]), p["requeue"] != "false") })
		if err != nil {
			return nil, err
		}
		return r, barrier()
	},
}

func runFile(path string, vars map[string]result, unreachable bool) map[string]int {
	counts := map[string]int{"PASS": 0, "FAIL": 0, "CONNECT": 0}
	f, err := os.Open(path)
	if err != nil {
		panic(err)
	}
	defer f.Close()
	name := filepath.Base(path)
	scanner := bufio.NewScanner(f)
	scanner.Buffer(make([]byte, 1<<20), 1<<20)
	number := 0
	for scanner.Scan() {
		number++
		text := strings.TrimSpace(scanner.Text())
		if text == "" || strings.HasPrefix(text, "#") {
			continue
		}
		status, detail := "PASS", ""
		opName, params, raw, expects := parseLine(text, vars)
		expected := ""
		for _, e := range expects {
			if e.key == "error" {
				expected = e.want
			}
		}
		func() {
			defer func() {
				if rec := recover(); rec != nil {
					status, detail = "FAIL", fmt.Sprint("panic: ", rec)
					dropConnection()
				}
			}()
			if unreachable && opName != "useCredentials" {
				status, detail = "CONNECT", "unreachable"
				return
			}
			fn, ok := ops[opName]
			if !ok {
				status, detail = "FAIL", "unknown operation "+opName
				return
			}
			r, err := fn(params, raw, vars)
			var ae *amqpError
			switch {
			case err == nil:
				if expected != "" {
					status, detail = "FAIL", "expected error "+expected+" but the call worked"
				} else if problem := check(r, expects); problem != "" {
					status, detail = "FAIL", problem
				}
				if as, ok := params["as"]; ok {
					vars[as] = r
				}
			case errors.As(err, &ae):
				matched := false
				for _, code := range strings.Split(expected, "|") {
					matched = matched || (expected != "" && code == ae.code)
				}
				if matched {
					if problem := check(result{"closed": ae.closed}, expects); problem != "" {
						status, detail = "FAIL", "error "+ae.code+", but "+problem
					}
				} else {
					status, detail = "FAIL", fmt.Sprintf("error %s (%s): %.160s", ae.code, ae.closed, ae.text)
				}
			default:
				status, detail = "FAIL", fmt.Sprintf("%T: %.200s", err, err.Error())
				dropConnection()
			}
		}()
		counts[status]++
		if detail != "" {
			detail = " :: " + detail
		}
		fmt.Printf("RESULT %s %s:%d %s%s\n", status, name, number, opName, detail)
	}
	return counts
}

func main() {
	parseArgs()
	st.user = base.User.Username()
	st.password, _ = base.User.Password()
	unreachable := !reachable()
	vars := map[string]result{}
	total := map[string]int{"PASS": 0, "FAIL": 0, "CONNECT": 0}
	for _, f := range files {
		for k, n := range runFile(f, vars, unreachable) {
			total[k] += n
		}
	}
	dropConnection()
	fmt.Printf("SUMMARY lang=%s variant=%s client=%s pass=%d fail=%d connect=%d\n", args["lang"], args["variant"], clientVersion,
		total["PASS"], total["FAIL"], total["CONNECT"])
}

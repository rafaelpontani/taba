// The Kafka driver of the broker gateway contract tests in Go (connectors/gateway-contract-broker/README.md): reads the
// scenario files and runs each line through franz-go, the way an application would. Prints one `RESULT` line per
// scenario line and a `SUMMARY`.
//
//	gbdriver --uri kafka://host:9092 --prefix P --lang go --variant current --cred ok=user:password [--prev LANG] --scenario FILE...
package main

import (
	"bufio"
	"context"
	"errors"
	"fmt"
	"net/url"
	"os"
	"path/filepath"
	"runtime/debug"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/twmb/franz-go/pkg/kadm"
	"github.com/twmb/franz-go/pkg/kerr"
	"github.com/twmb/franz-go/pkg/kgo"
	"github.com/twmb/franz-go/pkg/sasl/plain"
)

const timeout = 15 * time.Second

var (
	args     = map[string]string{}
	creds    = map[string][2]string{}
	files    []string
	admin    *kadm.Client
	produced = map[string]*kgo.Client{}
	// The transactional producers by name.
	txns = map[string]*kgo.Client{}
)

// opError is a refusal with the Kafka error name.
type opError struct{ name string }

func (e opError) Error() string { return e.name }

// unreachable is nothing answering at the bootstrap address.
type unreachable struct{ detail string }

func (e unreachable) Error() string { return e.detail }

func parseArgs() {
	a := os.Args[1:]
	for i := 0; i+1 < len(a); i += 2 {
		key, value := strings.TrimPrefix(a[i], "--"), a[i+1]
		switch key {
		case "cred":
			name, userpass, _ := strings.Cut(value, "=")
			user, pass, _ := strings.Cut(userpass, ":")
			creds[name] = [2]string{user, pass}
		case "scenario":
			files = append(files, value)
		default:
			args[key] = value
		}
	}
}

func options(extra ...kgo.Opt) []kgo.Opt {
	host := strings.SplitN(args["uri"], "://", 2)[1]
	c := creds["ok"]
	return append([]kgo.Opt{
		kgo.SeedBrokers(host),
		kgo.SASL(plain.Auth{User: c[0], Pass: c[1]}.AsMechanism()),
		kgo.DialTimeout(5 * time.Second),
		kgo.RetryTimeout(timeout),
	}, extra...)
}

func client(extra ...kgo.Opt) *kgo.Client {
	cl, err := kgo.NewClient(options(extra...)...)
	if err != nil {
		panic(err)
	}
	return cl
}

// kafkaErr turns a client error into an opError (or unreachable).
func kafkaErr(err error) error {
	if err == nil {
		return nil
	}
	var ke *kerr.Error
	if errors.As(err, &ke) {
		return opError{ke.Message}
	}
	msg := err.Error()
	if strings.Contains(msg, "connection refused") || strings.Contains(msg, "dial") || strings.Contains(msg, "no such host") ||
		strings.Contains(msg, "unable to dial") {
		return unreachable{msg}
	}
	return opError{msg}
}

func ctx(d time.Duration) (context.Context, context.CancelFunc) {
	return context.WithTimeout(context.Background(), d)
}

func text(b []byte) string {
	if b == nil {
		return "-"
	}
	return string(b)
}

type result map[string]string

func createTopic(f map[string]string) (result, error) {
	n, _ := strconv.Atoi(f["partitions"])
	configs := map[string]*string{}
	for _, pair := range strings.Split(f["config"], ",") {
		if k, v, ok := strings.Cut(pair, ":"); ok {
			value := v
			configs[k] = &value
		}
	}
	c, cancel := ctx(timeout)
	defer cancel()
	resp, err := admin.CreateTopic(c, int32(n), 1, configs, f["name"])
	if err != nil {
		return nil, kafkaErr(err)
	}
	return result{}, kafkaErr(resp.Err)
}

func describeTopic(f map[string]string) (result, error) {
	c, cancel := ctx(timeout)
	defer cancel()
	details, err := admin.ListTopics(c, f["name"])
	if err != nil {
		return nil, kafkaErr(err)
	}
	d, ok := details[f["name"]]
	if !ok {
		return nil, opError{"UNKNOWN_TOPIC_OR_PARTITION"}
	}
	if d.Err != nil {
		return nil, kafkaErr(d.Err)
	}
	return result{"partitions": strconv.Itoa(len(d.Partitions))}, nil
}

func createPartitions(f map[string]string) (result, error) {
	n, _ := strconv.Atoi(f["count"])
	c, cancel := ctx(timeout)
	defer cancel()
	resp, err := admin.UpdatePartitions(c, n, f["name"])
	if err != nil {
		return nil, kafkaErr(err)
	}
	return result{}, kafkaErr(resp[f["name"]].Err)
}

func deleteTopic(f map[string]string) (result, error) {
	c, cancel := ctx(timeout)
	defer cancel()
	resp, err := admin.DeleteTopics(c, f["name"])
	if err != nil {
		return nil, kafkaErr(err)
	}
	return result{}, kafkaErr(resp[f["name"]].Err)
}

func producer(compression string) *kgo.Client {
	if cl, ok := produced[compression]; ok {
		return cl
	}
	codec := kgo.NoCompression()
	switch compression {
	case "gzip":
		codec = kgo.GzipCompression()
	case "snappy":
		codec = kgo.SnappyCompression()
	case "lz4":
		codec = kgo.Lz4Compression()
	case "zstd":
		codec = kgo.ZstdCompression()
	}
	cl := client(kgo.RecordPartitioner(kgo.ManualPartitioner()), kgo.ProducerBatchCompression(codec),
		kgo.RequiredAcks(kgo.AllISRAcks()), kgo.RecordRetries(10), kgo.ProducerLinger(0))
	produced[compression] = cl
	return cl
}

func produce(f map[string]string) (result, error) {
	p, _ := strconv.Atoi(f["partition"])
	value, _ := url.PathUnescape(f["value"])
	rec := &kgo.Record{Topic: f["topic"], Partition: int32(p), Value: []byte(value)}
	if k, ok := f["key"]; ok {
		rec.Key = []byte(k)
	}
	for _, pair := range strings.Split(f["headers"], ",") {
		if k, v, ok := strings.Cut(pair, ":"); ok {
			rec.Headers = append(rec.Headers, kgo.RecordHeader{Key: k, Value: []byte(v)})
		}
	}
	c, cancel := ctx(timeout)
	defer cancel()
	out, err := producer(f["compression"]).ProduceSync(c, rec).First()
	if err != nil {
		return nil, kafkaErr(err)
	}
	return result{"offset": strconv.FormatInt(out.Offset, 10)}, nil
}

// poll reads records until count, or until the deadline; the error of a fetch ends it.
func poll(cl *kgo.Client, count int, d time.Duration, keep func(*kgo.Record) bool) ([]*kgo.Record, error) {
	var records []*kgo.Record
	deadline := time.Now().Add(d)
	for len(records) < count && time.Now().Before(deadline) {
		c, cancel := ctx(500 * time.Millisecond)
		fetches := cl.PollFetches(c)
		cancel()
		for _, fe := range fetches.Errors() {
			if !errors.Is(fe.Err, context.DeadlineExceeded) {
				return nil, kafkaErr(fe.Err)
			}
		}
		fetches.EachRecord(func(r *kgo.Record) {
			if len(records) < count && keep(r) {
				records = append(records, r)
			}
		})
	}
	return records, nil
}

func fetch(f map[string]string) (result, error) {
	p, _ := strconv.Atoi(f["partition"])
	off, _ := strconv.ParseInt(f["offset"], 10, 64)
	count, _ := strconv.Atoi(f["count"])
	isolation := kgo.ReadUncommitted()
	if f["isolation"] == "read_committed" {
		isolation = kgo.ReadCommitted()
	}
	wait := timeout
	if ms, err := strconv.Atoi(f["wait"]); err == nil {
		wait = time.Duration(ms) * time.Millisecond
	}
	cl := client(kgo.ConsumePartitions(map[string]map[int32]kgo.Offset{f["topic"]: {int32(p): kgo.NewOffset().At(off)}}),
		kgo.FetchIsolationLevel(isolation))
	defer cl.Close()
	records, err := poll(cl, count, wait, func(*kgo.Record) bool { return true })
	if err != nil {
		return nil, err
	}
	var values, keys, headers []string
	for _, r := range records {
		values = append(values, text(r.Value))
		keys = append(keys, text(r.Key))
	}
	if len(records) > 0 {
		for _, h := range records[len(records)-1].Headers {
			headers = append(headers, h.Key+":"+string(h.Value))
		}
	}
	return result{"values": strings.Join(values, ","), "keys": strings.Join(keys, ","), "headers": strings.Join(headers, ",")}, nil
}

func listOffset(f map[string]string) (result, error) {
	p, _ := strconv.Atoi(f["partition"])
	c, cancel := ctx(timeout)
	defer cancel()
	var offsets kadm.ListedOffsets
	var err error
	if f["at"] == "earliest" {
		offsets, err = admin.ListStartOffsets(c, f["topic"])
	} else {
		offsets, err = admin.ListEndOffsets(c, f["topic"])
	}
	if err != nil {
		return nil, kafkaErr(err)
	}
	o, ok := offsets.Lookup(f["topic"], int32(p))
	if !ok {
		return nil, opError{"UNKNOWN_TOPIC_OR_PARTITION"}
	}
	if o.Err != nil {
		return nil, kafkaErr(o.Err)
	}
	return result{"offset": strconv.FormatInt(o.Offset, 10)}, nil
}

func groupConsume(f map[string]string) (result, error) {
	count, _ := strconv.Atoi(f["count"])
	cl := client(kgo.ConsumerGroup(f["group"]), kgo.ConsumeTopics(f["topic"]),
		kgo.ConsumeResetOffset(kgo.NewOffset().AtStart()), kgo.DisableAutoCommit())
	defer cl.Close()
	records, err := poll(cl, count, 2*timeout, func(*kgo.Record) bool { return true })
	if err != nil {
		return nil, err
	}
	c, cancel := ctx(timeout)
	defer cancel()
	if err := cl.CommitRecords(c, records...); err != nil {
		return nil, kafkaErr(err)
	}
	var values []string
	for _, r := range records {
		values = append(values, text(r.Value))
	}
	sort.Strings(values)
	return result{"values": strings.Join(values, ",")}, nil
}

func committed(f map[string]string) (result, error) {
	p, _ := strconv.Atoi(f["partition"])
	c, cancel := ctx(timeout)
	defer cancel()
	offsets, err := admin.FetchOffsets(c, f["group"])
	if err != nil {
		return nil, kafkaErr(err)
	}
	o, ok := offsets.Lookup(f["topic"], int32(p))
	if !ok {
		return result{"offset": "-1"}, nil
	}
	if o.Err != nil {
		return nil, kafkaErr(o.Err)
	}
	return result{"offset": strconv.FormatInt(o.At, 10)}, nil
}

// txnErr names a producer that lost its transactional.id the same way for every client.
func txnErr(err error) error {
	err = kafkaErr(err)
	var oe opError
	if errors.As(err, &oe) && (strings.Contains(oe.name, "FENCED") || strings.Contains(oe.name, "INVALID_PRODUCER_EPOCH")) {
		return opError{"FENCED"}
	}
	return err
}

func txnBegin(f map[string]string) (result, error) {
	cl, ok := txns[f["name"]]
	if !ok {
		limit := 60 * time.Second
		if ms, err := strconv.Atoi(f["timeout"]); err == nil {
			limit = time.Duration(ms) * time.Millisecond
		}
		cl = client(kgo.TransactionalID(f["id"]), kgo.TransactionTimeout(limit), kgo.RecordPartitioner(kgo.ManualPartitioner()),
			kgo.ProducerBatchCompression(kgo.NoCompression()), kgo.ProducerLinger(0))
		c, cancel := ctx(timeout)
		defer cancel()
		// The coordinator is still ending the transaction the previous owner of the id left: the other clients retry by
		// themselves, franz-go hands the error over.
		for {
			_, _, err := cl.ProducerID(c)
			if err == nil {
				break
			}
			if !errors.Is(err, kerr.ConcurrentTransactions) || c.Err() != nil {
				cl.Close()
				return nil, txnErr(err)
			}
			time.Sleep(100 * time.Millisecond)
		}
		txns[f["name"]] = cl
	}
	return result{}, txnErr(cl.BeginTransaction())
}

func txnProduce(f map[string]string) (result, error) {
	p, _ := strconv.Atoi(f["partition"])
	value, _ := url.PathUnescape(f["value"])
	c, cancel := ctx(timeout)
	defer cancel()
	out, err := txns[f["name"]].ProduceSync(c, &kgo.Record{Topic: f["topic"], Partition: int32(p), Value: []byte(value)}).First()
	if err != nil {
		return nil, txnErr(err)
	}
	return result{"offset": strconv.FormatInt(out.Offset, 10)}, nil
}

func txnEnd(how kgo.TransactionEndTry) func(map[string]string) (result, error) {
	return func(f map[string]string) (result, error) {
		c, cancel := ctx(timeout)
		defer cancel()
		return result{}, txnErr(txns[f["name"]].EndTransaction(c, how))
	}
}

func txnTransform(f map[string]string) (result, error) {
	count, _ := strconv.Atoi(f["count"])
	s, err := kgo.NewGroupTransactSession(options(kgo.TransactionalID(f["id"]), kgo.ConsumerGroup(f["group"]),
		kgo.ConsumeTopics(f["from"]), kgo.ConsumeResetOffset(kgo.NewOffset().AtStart()), kgo.FetchIsolationLevel(kgo.ReadCommitted()),
		kgo.RequireStableFetchOffsets(), kgo.RecordPartitioner(kgo.ManualPartitioner()))...)
	if err != nil {
		return nil, txnErr(err)
	}
	defer s.Close()
	if err := s.Begin(); err != nil {
		return nil, txnErr(err)
	}
	records, err := poll(s.Client(), count, 2*timeout, func(*kgo.Record) bool { return true })
	if err != nil {
		return nil, err
	}
	c, cancel := ctx(timeout)
	defer cancel()
	var values []string
	for _, r := range records {
		values = append(values, text(r.Value))
		if err := s.ProduceSync(c, &kgo.Record{Topic: f["to"], Value: []byte("t-" + text(r.Value))}).FirstErr(); err != nil {
			return nil, txnErr(err)
		}
	}
	committed, err := s.End(c, kgo.TransactionEndTry(f["end"] == "commit"))
	if err != nil {
		return nil, txnErr(err)
	}
	if committed != (f["end"] == "commit") {
		return nil, opError{"the session did not end as asked"}
	}
	return result{"values": strings.Join(values, ",")}, nil
}

func describeConfig(f map[string]string) (result, error) {
	c, cancel := ctx(timeout)
	defer cancel()
	configs, err := admin.DescribeTopicConfigs(c, f["topic"])
	if err != nil {
		return nil, kafkaErr(err)
	}
	for _, rc := range configs {
		if rc.Name != f["topic"] {
			continue
		}
		if rc.Err != nil {
			return nil, kafkaErr(rc.Err)
		}
		for _, entry := range rc.Configs {
			if entry.Key == f["key"] && entry.Value != nil {
				return result{"value": *entry.Value}, nil
			}
		}
	}
	return result{"value": "-"}, nil
}

func alterConfig(f map[string]string) (result, error) {
	c, cancel := ctx(timeout)
	defer cancel()
	value := f["value"]
	resp, err := admin.AlterTopicConfigs(c, []kadm.AlterConfig{{Op: kadm.SetConfig, Name: f["key"], Value: &value}}, f["topic"])
	if err != nil {
		return nil, kafkaErr(err)
	}
	for _, r := range resp {
		if r.Err != nil {
			return nil, kafkaErr(r.Err)
		}
	}
	return result{}, nil
}

func listGroups(f map[string]string) (result, error) {
	c, cancel := ctx(timeout)
	defer cancel()
	groups, err := admin.ListGroups(c)
	if err != nil {
		return nil, kafkaErr(err)
	}
	if _, ok := groups[f["group"]]; ok {
		return result{"listed": "yes"}, nil
	}
	return result{"listed": "no"}, nil
}

func describeGroup(f map[string]string) (result, error) {
	c, cancel := ctx(timeout)
	defer cancel()
	groups, err := admin.DescribeGroups(c, f["group"])
	if err != nil {
		return nil, kafkaErr(err)
	}
	g, ok := groups[f["group"]]
	if !ok {
		return nil, opError{"GROUP_ID_NOT_FOUND"}
	}
	if g.Err != nil {
		return nil, kafkaErr(g.Err)
	}
	return result{"state": strings.ToLower(g.State), "members": strconv.Itoa(len(g.Members))}, nil
}

var ops = map[string]func(map[string]string) (result, error){
	"createTopic": createTopic, "describeTopic": describeTopic, "createPartitions": createPartitions,
	"deleteTopic": deleteTopic, "produce": produce, "fetch": fetch, "listOffset": listOffset,
	"groupConsume": groupConsume, "committed": committed, "describeConfig": describeConfig, "alterConfig": alterConfig,
	"listGroups": listGroups, "describeGroup": describeGroup,
	"txnBegin": txnBegin, "txnProduce": txnProduce, "txnCommit": txnEnd(kgo.TryCommit), "txnAbort": txnEnd(kgo.TryAbort),
	"txnTransform": txnTransform,
}

// Metadata travels to the other parts of a cluster: a describe after a create or a delete may see the old state for a moment.
var eventual = map[string]bool{"describeTopic": true, "describeConfig": true, "listGroups": true, "describeGroup": true}

func substitute(s string) string {
	return strings.NewReplacer("{p}", args["prefix"], "{lang}", args["lang"], "{prev}", args["prev"]).Replace(s)
}

func fields(tokens []string) map[string]string {
	out := map[string]string{}
	for _, t := range tokens {
		k, v, _ := strings.Cut(t, "=")
		out[k] = v
	}
	return out
}

func compare(op string, expected map[string]string, got result) string {
	for k, raw := range expected {
		want, _ := url.PathUnescape(raw)
		if op == "groupConsume" && k == "values" {
			parts := strings.Split(want, ",")
			sort.Strings(parts)
			want = strings.Join(parts, ",")
		}
		if got[k] != want {
			return fmt.Sprintf("%s: expected '%s', got '%s'", k, want, got[k])
		}
	}
	return ""
}

func runLine(op string, f, expected map[string]string) (string, string) {
	wantError := expected["error"]
	delete(expected, "error")
	deadline := time.Now()
	if eventual[op] || f["stable"] == "yes" {
		deadline = deadline.Add(60 * time.Second)
	}
	for {
		detail := ""
		got, err := ops[op](f)
		var oe opError
		var un unreachable
		switch {
		case errors.As(err, &un):
			return "CONNECT", un.detail
		case errors.As(err, &oe):
			if oe.name != wantError {
				detail = "error " + oe.name
			}
		case wantError != "":
			detail = "expected error " + wantError + ", it succeeded"
		default:
			detail = compare(op, expected, got)
		}
		if detail == "" {
			return "PASS", ""
		}
		if time.Now().After(deadline) {
			return "FAIL", detail
		}
		time.Sleep(500 * time.Millisecond)
	}
}

func runFile(path string, total map[string]int) {
	file, err := os.Open(path)
	if err != nil {
		panic(err)
	}
	defer file.Close()
	scanner := bufio.NewScanner(file)
	scanner.Buffer(make([]byte, 1<<20), 1<<20)
	number := 0
	for scanner.Scan() {
		number++
		line := strings.TrimSpace(scanner.Text())
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		left, right, _ := strings.Cut(substitute(line), " => ")
		tokens := strings.Fields(left)
		op := tokens[0]
		status, detail := func() (status, detail string) {
			defer func() {
				if r := recover(); r != nil {
					status, detail = "FAIL", fmt.Sprint(r)
				}
			}()
			return runLine(op, fields(tokens[1:]), fields(strings.Fields(right)))
		}()
		total[status]++
		if detail != "" {
			detail = " :: " + detail
		}
		fmt.Printf("RESULT %s %s:%d %s%s\n", status, filepath.Base(path), number, op, detail)
	}
}

func main() {
	parseArgs()
	admin = kadm.NewClient(client())
	total := map[string]int{"PASS": 0, "FAIL": 0, "CONNECT": 0}
	for _, f := range files {
		runFile(f, total)
	}
	version := "unknown"
	if info, ok := debug.ReadBuildInfo(); ok {
		for _, dep := range info.Deps {
			if dep.Path == "github.com/twmb/franz-go" {
				version = dep.Version
			}
		}
	}
	fmt.Printf("SUMMARY lang=%s variant=%s client=franz-go-%s pass=%d fail=%d connect=%d\n",
		args["lang"], args["variant"], version, total["PASS"], total["FAIL"], total["CONNECT"])
}

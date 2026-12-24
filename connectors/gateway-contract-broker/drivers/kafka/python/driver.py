"""The Kafka driver of the broker gateway contract tests in Python (connectors/gateway-contract-broker/README.md): reads
the scenario files and runs each line through kafka-python, the way an application would. Prints one `RESULT` line per
scenario line and a `SUMMARY`.

    driver.py --uri kafka://host:9092 --prefix P --lang python --variant current --cred ok=user:password
              [--prev LANG] --scenario FILE...
"""

import sys
import time
import urllib.parse

import kafka
from kafka import KafkaAdminClient, KafkaConsumer, KafkaProducer, TopicPartition
from kafka.admin import ConfigResource, NewPartitions, NewTopic
from kafka.structs import OffsetAndMetadata
from kafka.errors import KafkaError, for_code

TIMEOUT = 15.0
ARGS = {"cred": {}, "scenario": []}


class OpError(Exception):
    """A refusal with the Kafka error name (TOPIC_ALREADY_EXISTS, ...)."""

    def __init__(self, name):
        super().__init__(name)
        self.name = name


class Unreachable(Exception):
    """Nothing answers at the bootstrap address."""


def parse_args(argv):
    i = 0
    while i < len(argv):
        key = argv[i][2:]
        value = argv[i + 1] if i + 1 < len(argv) else ""
        if key == "cred":
            name, _, userpass = value.partition("=")
            user, _, password = userpass.partition(":")
            ARGS["cred"][name] = (user, password)
        elif key == "scenario":
            ARGS["scenario"].append(value)
        else:
            ARGS[key] = value
        i += 2


def common():
    host = ARGS["uri"].split("://", 1)[1]
    user, password = ARGS["cred"]["ok"]
    return dict(
        bootstrap_servers=host,
        security_protocol="SASL_PLAINTEXT",
        sasl_mechanism="PLAIN",
        sasl_plain_username=user,
        sasl_plain_password=password,
        request_timeout_ms=int(TIMEOUT * 1000),
    )


def error_name(e):
    """The Kafka name of a client error."""
    if "NoBrokers" in type(e).__name__ or "NodeNotReady" in type(e).__name__:
        raise Unreachable(type(e).__name__)
    message = getattr(e, "message", None)
    if isinstance(message, str) and message.isupper():
        return message
    return type(e).__name__


def check_code(code):
    if code:
        raise OpError(for_code(code).message)


_admin = None


def admin():
    global _admin
    if _admin is None:
        _admin = KafkaAdminClient(**common())
    return _admin


def topic_errors(response):
    """(name, code) of a CreateTopics, DeleteTopics or CreatePartitions answer, whatever the shape."""
    for attr in ("topic_errors", "topic_error_codes", "results", "topics"):
        items = getattr(response, attr, None)
        if items is not None:
            return [(item[0], item[1]) for item in items]
    return []


def run_admin(call):
    try:
        response = call()
    except KafkaError as e:
        raise OpError(error_name(e))
    for _, code in topic_errors(response) if not isinstance(response, (dict, list)) else []:
        check_code(code)
    return {}


def op_create_topic(f):
    configs = {}
    for pair in filter(None, f.get("config", "").split(",")):
        k, _, v = pair.partition(":")
        configs[k] = v
    topic = NewTopic(f["name"], int(f["partitions"]), 1, topic_configs=configs)
    return run_admin(lambda: admin().create_topics([topic], timeout_ms=int(TIMEOUT * 1000)))


def op_describe_topic(f):
    try:
        topics = admin().describe_topics([f["name"]])
    except KafkaError as e:
        raise OpError(error_name(e))
    topic = topics[0]
    check_code(topic.get("error_code", 0))
    return {"partitions": str(len(topic["partitions"]))}


def op_create_partitions(f):
    request = {f["name"]: NewPartitions(int(f["count"]))}
    return run_admin(lambda: admin().create_partitions(request, timeout_ms=int(TIMEOUT * 1000)))


def op_delete_topic(f):
    return run_admin(lambda: admin().delete_topics([f["name"]], timeout_ms=int(TIMEOUT * 1000)))


_producers = {}


def producer(compression):
    if compression not in _producers:
        _producers[compression] = KafkaProducer(acks="all", linger_ms=0, retries=10, retry_backoff_ms=200, compression_type=compression, **common())
    return _producers[compression]


def headers_of(text):
    out = []
    for pair in filter(None, text.split(",")):
        k, _, v = pair.partition(":")
        out.append((k, v.encode()))
    return out


def op_produce(f):
    key = f["key"].encode() if "key" in f else None
    value = urllib.parse.unquote(f["value"]).encode()
    try:
        future = producer(f.get("compression")).send(
            f["topic"], value=value, key=key, headers=headers_of(f.get("headers", "")), partition=int(f["partition"]))
        meta = future.get(timeout=TIMEOUT)
    except KafkaError as e:
        raise OpError(error_name(e))
    return {"offset": str(meta.offset)}


def plain_consumer(**extra):
    return KafkaConsumer(enable_auto_commit=False, **extra, **common())


def text(b):
    return "-" if b is None else b.decode("utf-8")


def op_fetch(f):
    tp = TopicPartition(f["topic"], int(f["partition"]))
    extra = {"isolation_level": f["isolation"]} if "isolation" in f else {}
    consumer = plain_consumer(**extra)
    try:
        consumer.assign([tp])
        consumer.seek(tp, int(f["offset"]))
        records = []
        deadline = time.time() + (int(f["wait"]) / 1000 if "wait" in f else TIMEOUT)
        while len(records) < int(f["count"]) and time.time() < deadline:
            for batch in consumer.poll(timeout_ms=500).values():
                records.extend(batch)
    except KafkaError as e:
        raise OpError(error_name(e))
    finally:
        consumer.close()
    records = records[: int(f["count"])]
    if not records:
        return {"values": "", "keys": "", "headers": ""}
    last = records[-1]
    return {
        "values": ",".join(text(r.value) for r in records),
        "keys": ",".join(text(r.key) for r in records),
        "headers": ",".join("%s:%s" % (k, v.decode()) for k, v in (last.headers or [])),
    }


def op_list_offset(f):
    tp = TopicPartition(f["topic"], int(f["partition"]))
    consumer = plain_consumer()
    try:
        if f["at"] == "earliest":
            offsets = consumer.beginning_offsets([tp])
        else:
            offsets = consumer.end_offsets([tp])
    except KafkaError as e:
        raise OpError(error_name(e))
    finally:
        consumer.close()
    return {"offset": str(offsets[tp])}


def op_group_consume(f):
    consumer = plain_consumer(group_id=f["group"], auto_offset_reset="earliest")
    try:
        consumer.subscribe([f["topic"]])
        values = []
        deadline = time.time() + 2 * TIMEOUT
        while len(values) < int(f["count"]) and time.time() < deadline:
            for batch in consumer.poll(timeout_ms=500).values():
                values.extend(text(r.value) for r in batch)
        consumer.commit()
    except KafkaError as e:
        raise OpError(error_name(e))
    finally:
        consumer.close()
    return {"values": ",".join(sorted(values))}


def op_committed(f):
    tp = TopicPartition(f["topic"], int(f["partition"]))
    consumer = plain_consumer(group_id=f["group"])
    try:
        offset = consumer.committed(tp)
    except KafkaError as e:
        raise OpError(error_name(e))
    finally:
        consumer.close()
    return {"offset": str(-1 if offset is None else offset)}


_txn_producers = {}


def txn_error(e):
    """A producer that lost its transactional.id: the clients name it in more than one way."""
    name = error_name(e)
    fenced = any(word in name.upper() for word in ("FENCED", "INVALID_PRODUCER_EPOCH", "INVALIDPRODUCEREPOCH"))
    return OpError("FENCED" if fenced else name)


def txn_producer(txn_id, timeout_ms=60000):
    p = KafkaProducer(acks="all", linger_ms=0, transactional_id=txn_id, transaction_timeout_ms=timeout_ms, **common())
    p.init_transactions()
    return p


def op_txn_begin(f):
    try:
        if f["name"] not in _txn_producers:
            _txn_producers[f["name"]] = txn_producer(f["id"], int(f.get("timeout", 60000)))
        _txn_producers[f["name"]].begin_transaction()
    except KafkaError as e:
        raise txn_error(e)
    return {}


def op_txn_produce(f):
    try:
        future = _txn_producers[f["name"]].send(
            f["topic"], value=urllib.parse.unquote(f["value"]).encode(), partition=int(f["partition"]))
        return {"offset": str(future.get(timeout=TIMEOUT).offset)}
    except KafkaError as e:
        raise txn_error(e)


def op_txn_commit(f):
    try:
        _txn_producers[f["name"]].commit_transaction()
    except KafkaError as e:
        raise txn_error(e)
    return {}


def op_txn_abort(f):
    try:
        _txn_producers[f["name"]].abort_transaction()
    except KafkaError as e:
        raise txn_error(e)
    return {}


def op_txn_transform(f):
    count = int(f["count"])
    consumer = plain_consumer(group_id=f["group"], auto_offset_reset="earliest", isolation_level="read_committed")
    out = None
    try:
        out = txn_producer(f["id"])
        consumer.subscribe([f["from"]])
        records = []
        deadline = time.time() + 2 * TIMEOUT
        while len(records) < count and time.time() < deadline:
            for batch in consumer.poll(timeout_ms=500).values():
                records.extend(batch)
        out.begin_transaction()
        for r in records:
            out.send(f["to"], value=b"t-" + r.value, partition=0)
        offsets = {tp: OffsetAndMetadata(consumer.position(tp), "", -1) for tp in consumer.assignment()}
        out.send_offsets_to_transaction(offsets, consumer.group_metadata())
        if f["end"] == "commit":
            out.commit_transaction()
        else:
            out.abort_transaction()
    except KafkaError as e:
        raise txn_error(e)
    finally:
        consumer.close()
        if out is not None:
            out.close()
    return {"values": ",".join(text(r.value) for r in records)}


def op_describe_config(f):
    try:
        found = admin().describe_configs([ConfigResource("TOPIC", f["topic"])], config_filter="all")
    except KafkaError as e:
        raise OpError(error_name(e))
    entry = found.get("topic", {}).get(f["topic"], {}).get(f["key"])
    value = entry.get("value") if entry else None
    return {"value": "-" if value is None else value}


def op_alter_config(f):
    resource = ConfigResource("TOPIC", f["topic"], configs={f["key"]: f["value"]})
    try:
        results = admin().alter_configs([resource], raise_on_unknown=False)
    except KafkaError as e:
        raise OpError(error_name(e))
    result = results.get("topic", {}).get(f["topic"], "OK")
    if result != "OK":
        # "[Error 40] InvalidConfigurationError: ..." -> the error name of the code.
        code = int(result.split("]")[0].split()[-1]) if result.startswith("[Error") else -1
        raise OpError(for_code(code).message if code >= 0 else result)
    return {}


def op_list_groups(f):
    try:
        groups = admin().list_groups()
    except KafkaError as e:
        raise OpError(error_name(e))
    listed = any(g.get("group_id") == f["group"] for g in groups)
    return {"listed": "yes" if listed else "no"}


def op_describe_group(f):
    try:
        group = admin().describe_groups([f["group"]])[f["group"]]
    except KafkaError as e:
        raise OpError(error_name(e))
    return {"state": str(group.get("group_state", "")).lower(), "members": str(len(group.get("members") or []))}


OPS = {
    "createTopic": op_create_topic,
    "describeTopic": op_describe_topic,
    "createPartitions": op_create_partitions,
    "deleteTopic": op_delete_topic,
    "produce": op_produce,
    "fetch": op_fetch,
    "listOffset": op_list_offset,
    "groupConsume": op_group_consume,
    "committed": op_committed,
    "txnBegin": op_txn_begin,
    "txnProduce": op_txn_produce,
    "txnCommit": op_txn_commit,
    "txnAbort": op_txn_abort,
    "txnTransform": op_txn_transform,
    "describeConfig": op_describe_config,
    "alterConfig": op_alter_config,
    "listGroups": op_list_groups,
    "describeGroup": op_describe_group,
}
# Metadata travels to the other parts of a cluster: a describe after a create or a delete may see the old state for a moment.
EVENTUAL = {"describeTopic", "describeConfig", "listGroups", "describeGroup"}


def substitute(s):
    return s.replace("{p}", ARGS["prefix"]).replace("{lang}", ARGS["lang"]).replace("{prev}", ARGS.get("prev", ""))


def fields(tokens):
    out = {}
    for t in tokens:
        k, _, v = t.partition("=")
        out[k] = v
    return out


def compare(op, expected, got):
    for k, want in expected.items():
        want = urllib.parse.unquote(want)
        have = got.get(k)
        if op == "groupConsume" and k == "values":
            want = ",".join(sorted(want.split(",")))
        if have != want:
            return "%s: expected %r, got %r" % (k, want, have)
    return None


def run_line(op, f, expected):
    """(status, detail) of one line."""
    want_error = expected.pop("error", None)
    deadline = time.time() + (60 if op in EVENTUAL or f.get("stable") == "yes" else 0)
    while True:
        try:
            got = OPS[op](f)
            detail = ("expected error %s, it succeeded" % want_error) if want_error else compare(op, expected, got)
        except OpError as e:
            detail = None if e.name == want_error else "error %s" % e.name
        if detail is None or time.time() >= deadline:
            return ("PASS", "") if detail is None else ("FAIL", detail)
        time.sleep(0.5)


def run_file(path, total):
    name = path.rsplit("/", 1)[-1]
    with open(path, encoding="utf-8") as fh:
        lines = fh.read().splitlines()
    for number, line in enumerate(lines, 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        left, _, right = substitute(line).partition(" => ")
        tokens = left.split()
        op, f = tokens[0], fields(tokens[1:])
        expected = fields(right.split())
        try:
            status, detail = run_line(op, f, expected)
        except Unreachable as e:
            status, detail = "CONNECT", str(e)
        except Exception as e:  # noqa: BLE001  - any other failure is a failed line, never an aborted run
            if isinstance(e, KafkaError) and "NoBrokers" in type(e).__name__:
                status, detail = "CONNECT", type(e).__name__
            else:
                status, detail = "FAIL", "%s: %s" % (type(e).__name__, e)
        total[status] += 1
        print("RESULT %s %s:%d %s%s" % (status, name, number, op, (" :: " + detail) if detail else ""), flush=True)


def main():
    parse_args(sys.argv[1:])
    total = {"PASS": 0, "FAIL": 0, "CONNECT": 0}
    for path in ARGS["scenario"]:
        run_file(path, total)
    print("SUMMARY lang=%s variant=%s client=kafka-python-%s pass=%d fail=%d connect=%d" % (
        ARGS["lang"], ARGS.get("variant", ""), kafka.__version__, total["PASS"], total["FAIL"], total["CONNECT"]), flush=True)


if __name__ == "__main__":
    main()

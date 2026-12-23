"""
The Python driver of the broker gateway contract tests (connectors/gateway-contract-broker/README.md): reads the scenario
files and runs each line through pika, the way an application would. Prints one `RESULT` line per scenario line.

    python driver.py --uri amqp://user:password@host:5672 --cred name=user:password ... \
        --prefix gb-python-0101 --lang python --variant current --scenario file.scn ...
"""

import base64
import calendar
import datetime
import decimal
import json
import re
import socket
import sys
import time
import urllib.parse

import pika
import pika.data
import pika.exceptions as pex


def _encodes_float():
    try:
        pika.data.encode_value([], 1.5)
        return True
    except Exception:  # noqa: BLE001 - pika before 1.4 has no double in field tables
        return False


# pika 1.3 cannot write a double into a field table: the driver sends a decimal, which reads back as the same text.
FLOAT_HEADERS = _encodes_float()


def parse_args(argv):
    out = {"scenario": [], "cred": []}
    for i in range(0, len(argv), 2):
        key = argv[i][2:]
        if key in out:
            out[key].append(argv[i + 1])
        else:
            out[key] = argv[i + 1]
    return out


ARGS = parse_args(sys.argv[1:])
URI = urllib.parse.urlparse(ARGS["uri"])
CREDS = {}
for item in ARGS["cred"]:
    name, _, pair = item.partition("=")
    CREDS[name] = tuple(pair.split(":", 1))


def reachable():
    try:
        socket.create_connection((URI.hostname, URI.port or 5672), timeout=3).close()
        return True
    except OSError:
        return False


UNREACHABLE = not reachable()


class AmqpError(Exception):
    """An answer of the broker that closed the channel or the connection."""

    def __init__(self, code, closed, text):
        super().__init__("%s %s: %s" % (code, closed, text))
        self.code, self.closed, self.text = str(code), closed, text


# ---- the connection the scenario lines share ----------------------------------------------------------------------------

STATE = {"conn": None, "ch": None, "confirm": False, "user": URI.username, "password": URI.password, "vhost": None}


def uri_now():
    user = urllib.parse.quote(STATE["user"] or "", safe="")
    password = urllib.parse.quote(STATE["password"] or "", safe="")
    base = "amqp://%s:%s@%s:%d" % (user, password, URI.hostname, URI.port or 5672)
    if STATE["vhost"] is not None:
        base += "/" + urllib.parse.quote(STATE["vhost"], safe="")
    return base + "?connection_attempts=1&socket_timeout=10&blocked_connection_timeout=30"


def drop_connection():
    conn = STATE["conn"]
    STATE.update(conn=None, ch=None, confirm=False)
    if conn is not None and conn.is_open:
        try:
            conn.close()
        except Exception:  # noqa: BLE001 - closing what may already be gone
            pass


def connection():
    if STATE["conn"] is None or not STATE["conn"].is_open:
        STATE.update(conn=None, ch=None, confirm=False)
        try:
            STATE["conn"] = pika.BlockingConnection(pika.URLParameters(uri_now()))
        except pex.ConnectionClosedByBroker as e:
            raise AmqpError(e.reply_code, "connection", e.reply_text)
        except (pex.ProbableAuthenticationError, pex.AuthenticationError) as e:
            raise AmqpError(403, "connection", str(e))
        except pex.ProbableAccessDeniedError as e:
            raise AmqpError(530, "connection", str(e))
    return STATE["conn"]


def channel():
    conn = connection()
    if STATE["ch"] is None or not STATE["ch"].is_open:
        STATE["ch"] = conn.channel()
        STATE["confirm"] = False
    return STATE["ch"]


def amqp_call(fn):
    """Runs fn and turns a channel or connection closed by the broker into an AmqpError. pika 1.5 raises the close of a
    channel that is already gone again from a later call on the connection: when the channel in use is still open, that
    old error is not this line's, and the call is made again."""
    for _ in range(10):
        try:
            return fn()
        except pex.ChannelClosedByBroker as e:
            if STATE["ch"] is not None and STATE["ch"].is_open:
                continue
            STATE.update(ch=None, confirm=False)
            raise AmqpError(e.reply_code, "channel", e.reply_text)
        except pex.ConnectionClosedByBroker as e:
            STATE.update(conn=None, ch=None, confirm=False)
            raise AmqpError(e.reply_code, "connection", e.reply_text)
        except pex.ChannelWrongStateError as e:
            STATE.update(ch=None, confirm=False)
            raise AmqpError(0, "channel", str(e))
    raise RuntimeError("the connection kept raising errors of channels that are gone")


def barrier():
    """A synchronous call after an asynchronous one (ack, nack, publish without confirms), so that a channel the broker
    closed in the meantime shows up on this line and not on the next one. It uses the channel of the call and never opens
    another: when the broker's close arrived first, channel() would open a new one, the declare would work there and the
    error would be lost (KI-043). pika keeps the broker's close in the closed channel and raises only "Channel is
    closed." from a call on it, so the reason is read from there."""
    ch = STATE["ch"]
    if ch is None:
        channel()
        return
    if not ch.is_open:
        reason = getattr(ch, "_closing_reason", None)
        STATE.update(ch=None, confirm=False)
        if isinstance(reason, pex.ChannelClosedByBroker):
            raise AmqpError(reason.reply_code, "channel", reason.reply_text)
        if STATE["conn"] is None or not STATE["conn"].is_open:
            STATE.update(conn=None)
            raise AmqpError(0, "connection", "the connection is closed")
        raise AmqpError(0, "channel", "the channel is closed")
    amqp_call(lambda: ch.exchange_declare("amq.direct", exchange_type="direct", passive=True))


# ---- the scenario language -------------------------------------------------------------------------------------------

_VARIABLE = re.compile(r"\{p\}|\{lang\}|\{prev\}|\$([A-Za-z0-9_]+)\.([A-Za-z0-9_]+)")


def expand(value, variables, decode=True):
    out, last = [], 0
    unquote = urllib.parse.unquote if decode else (lambda s: s)
    for m in _VARIABLE.finditer(value):
        out.append(unquote(value[last:m.start()]))
        if m.group(0) == "{p}":
            out.append(ARGS["prefix"])
        elif m.group(0) == "{lang}":
            out.append(ARGS["lang"])
        elif m.group(0) == "{prev}":
            out.append(ARGS.get("prev", ""))
        else:
            out.append(str(variables.get(m.group(1), {}).get(m.group(2), "")))
        last = m.end()
    out.append(unquote(value[last:]))
    return "".join(out)


_EXPECT = re.compile(r"^([A-Za-z0-9_.-]+)(>=|<=|!=|=|~)(.*)$")


def parse_line(text, variables):
    head, _, tail = text.partition(" => ")
    parts = head.split()
    params, raw = {}, {}
    for part in parts[1:]:
        k, _, v = part.partition("=")
        raw[k] = v
        params[k] = expand(v, variables)
    expects = []
    for token in tail.split():
        m = _EXPECT.match(token)
        expects.append((m.group(1), m.group(2), expand(m.group(3), variables)))
    return parts[0], params, raw, expects


def items(raw, variables):
    """A list parameter: split on the raw commas, then decode each item (so %2C is a comma inside an item)."""
    return [expand(x, variables) for x in raw.split(",")] if raw else []


def check(result, expects):
    for key, op, want in expects:
        if key == "error":
            continue
        got = str(result.get(key, ""))
        if op == "=" and want == "*":
            ok = got != ""
        elif op == "=":
            ok = got == want
        elif op == "!=":
            ok = got != want
        elif op == "~":
            ok = want in got
        elif op == ">=":
            ok = float(got or "nan") >= float(want)
        else:
            ok = float(got or "nan") <= float(want)
        if not ok:
            return "%s%s%s but was %r" % (key, op, want, got[:200])
    return None


# ---- values: from the scenario to AMQP, from AMQP to the text the scenario compares ---------------------------------------

def field_value(typ, text):
    if typ == "str":
        return text
    if typ in ("int", "long"):
        return int(text)
    if typ == "bool":
        return text == "true"
    if typ == "float":
        return float(text) if FLOAT_HEADERS else decimal.Decimal(text)
    if typ == "bytes":
        return base64.b64decode(text)
    if typ == "timestamp":
        return datetime.datetime.fromtimestamp(int(text), tz=datetime.timezone.utc).replace(tzinfo=None)
    if typ in ("table", "array"):
        return json.loads(text)
    raise ValueError("unknown field type " + typ)


def field_table(entries):
    out = {}
    for entry in entries:
        name, typ, value = entry.split(":", 2)
        out[name] = field_value(typ, value)
    return out


def plain(value):
    """A decoded AMQP value as JSON-able data, for tables and arrays."""
    if isinstance(value, bytes):
        try:
            return value.decode("utf-8")
        except UnicodeDecodeError:
            return "b64:" + base64.b64encode(value).decode()
    if isinstance(value, datetime.datetime):
        return calendar.timegm(value.utctimetuple())
    if isinstance(value, decimal.Decimal):
        return str(value)
    if isinstance(value, dict):
        return {k: plain(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [plain(v) for v in value]
    return value


def render(value):
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, bytes):
        return "b64:" + base64.b64encode(value).decode()
    if isinstance(value, datetime.datetime):
        return str(calendar.timegm(value.utctimetuple()))
    if isinstance(value, (dict, list, tuple)):
        return json.dumps(plain(value), sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return str(value)


PROPS = {"contentEncoding": "content_encoding", "correlationId": "correlation_id", "replyTo": "reply_to",
         "messageId": "message_id", "timestamp": "timestamp", "type": "type", "appId": "app_id",
         "deliveryMode": "delivery_mode", "priority": "priority", "expiration": "expiration", "userId": "user_id"}
CLIENT_SEQ_HEADER = "x-dotnet-pub-seq-no"
INT_PROPS = ("timestamp", "deliveryMode", "priority")


def properties(p, raw, variables):
    kw = {}
    if p.get("contentType"):
        kw["content_type"] = p["contentType"]
    for entry in items(raw.get("props", ""), variables):
        name, _, value = entry.partition(":")
        kw[PROPS[name]] = int(value) if name in INT_PROPS else value
    headers = items(raw.get("headers", ""), variables)
    if headers:
        kw["headers"] = field_table(headers)
    return pika.BasicProperties(**kw)


def message_fields(method, props, body, result):
    result["empty"] = "false"
    result["tag"] = method.delivery_tag
    result["redelivered"] = "true" if method.redelivered else "false"
    result["exchange"] = method.exchange
    result["routingKey"] = method.routing_key
    result["size"] = len(body)
    result["body"] = body.decode("utf-8", errors="replace")
    result["bodyB64"] = base64.b64encode(body).decode()
    result["contentType"] = props.content_type or ""
    for name, attr in PROPS.items():
        value = getattr(props, attr, None)
        if value is not None:
            result["prop_" + name] = value
    headers = props.headers or {}
    # RabbitMQ.Client 7 with confirms marks each publish with a header of its own: the client's, not counted.
    result["headers"] = len([n for n in headers if n != CLIENT_SEQ_HEADER])
    for name, value in headers.items():
        result["header_" + name] = render(value)
    death = headers.get("x-death")
    if death:
        first = death[0]
        result["xdeathReason"] = render(first.get("reason", ""))
        result["xdeathQueue"] = render(first.get("queue", ""))
        result["xdeathCount"] = render(first.get("count", ""))
    return result


# ---- the operations --------------------------------------------------------------------------------------------------------

def b(p, key):
    return p.get(key) == "true"


def op_useCredentials(p, raw, v):
    drop_connection()
    STATE["user"], STATE["password"] = CREDS[p["name"]]
    STATE["vhost"] = p.get("vhost")
    return {}


def op_closeChannel(p, raw, v):
    ch = channel()
    amqp_call(ch.close)
    STATE.update(ch=None, confirm=False)
    return {}


def op_closeConnection(p, raw, v):
    connection()
    drop_connection()
    return {}


def op_confirmSelect(p, raw, v):
    ch = channel()
    if not STATE["confirm"]:
        amqp_call(ch.confirm_delivery)
        STATE["confirm"] = True
    return {}


# The reply codes of the messages returned to each transactional channel.
_RETURNS = {}


def op_txSelect(p, raw, v):
    ch = channel()
    amqp_call(ch.tx_select)
    # With no confirms, a returned message comes through the callback.
    if ch not in _RETURNS:
        _RETURNS[ch] = []
        ch.add_on_return_callback(lambda _, method, __, ___: _RETURNS[ch].append(method.reply_code))
    return {}


def tx_end(ch, call):
    before = len(_RETURNS.get(ch, []))
    amqp_call(call)
    amqp_call(lambda: STATE["conn"].process_data_events(0))
    codes = _RETURNS.get(ch, [])[before:]
    return {"returned": "true", "replyCode": codes[-1]} if codes else {"returned": "false"}


def op_txCommit(p, raw, v):
    ch = channel()
    return tx_end(ch, ch.tx_commit)


def op_txRollback(p, raw, v):
    ch = channel()
    return tx_end(ch, ch.tx_rollback)


def op_qos(p, raw, v):
    amqp_call(lambda: channel().basic_qos(prefetch_count=int(p["prefetch"]), global_qos=b(p, "global")))
    return {}


def op_declareQueue(p, raw, v):
    args = field_table(items(raw.get("args", ""), v)) or None
    r = amqp_call(lambda: channel().queue_declare(p.get("name", ""), passive=b(p, "passive"), durable=b(p, "durable"),
                                                  exclusive=b(p, "exclusive"), auto_delete=b(p, "autoDelete"),
                                                  arguments=args))
    return {"queue": r.method.queue, "messages": r.method.message_count, "consumers": r.method.consumer_count}


def op_deleteQueue(p, raw, v):
    r = amqp_call(lambda: channel().queue_delete(p["queue"], if_unused=b(p, "ifUnused"), if_empty=b(p, "ifEmpty")))
    return {"messages": r.method.message_count}


def op_purgeQueue(p, raw, v):
    r = amqp_call(lambda: channel().queue_purge(p["queue"]))
    return {"messages": r.method.message_count}


def op_declareExchange(p, raw, v):
    args = field_table(items(raw.get("args", ""), v)) or None
    amqp_call(lambda: channel().exchange_declare(p["name"], exchange_type=p.get("type", "direct"), passive=b(p, "passive"),
                                                 durable=b(p, "durable"), auto_delete=b(p, "autoDelete"),
                                                 internal=b(p, "internal"), arguments=args))
    return {}


def op_deleteExchange(p, raw, v):
    amqp_call(lambda: channel().exchange_delete(p["name"]))
    return {}


def op_bindQueue(p, raw, v):
    args = field_table(items(raw.get("args", ""), v)) or None
    amqp_call(lambda: channel().queue_bind(p["queue"], p["exchange"], routing_key=p.get("key", ""), arguments=args))
    return {}


def op_unbindQueue(p, raw, v):
    args = field_table(items(raw.get("args", ""), v)) or None
    amqp_call(lambda: channel().queue_unbind(p["queue"], p["exchange"], routing_key=p.get("key", ""), arguments=args))
    return {}


def op_bindExchange(p, raw, v):
    amqp_call(lambda: channel().exchange_bind(p["destination"], p["source"], routing_key=p.get("key", "")))
    return {}


def op_unbindExchange(p, raw, v):
    amqp_call(lambda: channel().exchange_unbind(p["destination"], p["source"], routing_key=p.get("key", "")))
    return {}


def publish_one(exchange, key, body, props, mandatory):
    """Publishes; with confirms on, waits for the confirm. Returns the result fields."""
    ch = channel()
    result = {"returned": "false"}
    try:
        amqp_call(lambda: ch.basic_publish(exchange, key, body, properties=props, mandatory=mandatory))
        result["confirmed"] = "true" if STATE["confirm"] else ""
    except pex.UnroutableError as e:
        result.update(confirmed="true", returned="true", replyCode=e.messages[0].method.reply_code)
    except pex.NackError:
        result["confirmed"] = "false"
    if not STATE["confirm"]:
        barrier()
    return result


def op_publish(p, raw, v):
    body = base64.b64decode(p["bodyB64"]) if "bodyB64" in p else p.get("body", "").encode("utf-8")
    return publish_one(p.get("exchange", ""), p.get("key", ""), body, properties(p, raw, v), b(p, "mandatory"))


def op_publishBig(p, raw, v):
    return publish_one(p.get("exchange", ""), p.get("key", ""), b"x" * int(p["size"]), properties(p, raw, v), False)


def op_publishMany(p, raw, v):
    ok = 0
    for body in items(raw["bodies"], v):
        r = publish_one(p.get("exchange", ""), p.get("key", ""), body.encode("utf-8"), properties(p, raw, v), False)
        ok += 1 if r.get("confirmed") == "true" else 0
    return {"ok": ok}


def op_get(p, raw, v):
    method, props, body = amqp_call(lambda: channel().basic_get(p["queue"], auto_ack=b(p, "noAck")))
    if method is None:
        return {"empty": "true"}
    result = message_fields(method, props, body, {})
    result["messageCount"] = method.message_count
    return result


def collect(queue, count, timeout, no_ack, args=None):
    """Consumes until `count` deliveries arrive or `timeout` seconds pass; the consumer is cancelled at the end and the
    deliveries stay unacknowledged (RabbitMQ does not requeue what a cancelled consumer holds)."""
    ch = channel()
    got = []
    ctag = amqp_call(lambda: ch.basic_consume(queue, lambda c, m, pr, bd: got.append((m, pr, bd)), auto_ack=no_ack,
                                              arguments=args))
    deadline = time.time() + timeout
    while len(got) < count and time.time() < deadline:
        amqp_call(lambda: STATE["conn"].process_data_events(time_limit=min(0.2, max(0.0, deadline - time.time()))))
    if STATE["ch"] is ch and ch.is_open:
        amqp_call(lambda: ch.basic_cancel(ctag))
    return got


def consumed(got):
    result = {"count": len(got)}
    bodies = [bd.decode("utf-8", errors="replace") for _, _, bd in got]
    result["bodies"] = ",".join(bodies)
    result["sorted"] = ",".join(sorted(bodies))
    result["_tags"] = [m.delivery_tag for m, _, _ in got]
    result["lastTag"] = max(result["_tags"]) if got else ""
    if got:
        m, pr, bd = got[0]
        message_fields(m, pr, bd, result)
        result["count"] = len(got)
    return result


def op_consume(p, raw, v):
    args = field_table(items(raw.get("args", ""), v)) or None
    return consumed(collect(p["queue"], int(p["count"]), float(p["timeout"]), b(p, "noAck"), args))


def op_drainAll(p, raw, v):
    want, deadline = int(p["count"]), time.time() + float(p["timeout"])
    got = []
    while len(got) < want and time.time() < deadline:
        batch = collect(p["queue"], want - len(got), min(1.0, max(0.1, deadline - time.time())), False)
        for m, _, _ in batch:
            amqp_call(lambda: STATE["ch"].basic_ack(m.delivery_tag))
        got += batch
    barrier()
    return consumed(got)


def op_directReply(p, raw, v):
    """An RPC with direct reply-to on one channel: the requester consumes amq.rabbitmq.reply-to (no ack) and publishes
    the request; the server takes it from the queue and answers to its reply_to; the requester receives the answer."""
    ch = channel()
    replies, requests = [], []
    reply_tag = amqp_call(lambda: ch.basic_consume("amq.rabbitmq.reply-to", lambda c, m, pr, bd: replies.append((pr, bd)),
                                                   auto_ack=True))
    request_tag = amqp_call(lambda: ch.basic_consume(p["queue"], lambda c, m, pr, bd: requests.append((pr, bd)),
                                                     auto_ack=True))
    request = pika.BasicProperties(reply_to="amq.rabbitmq.reply-to", correlation_id="rpc-1")
    amqp_call(lambda: ch.basic_publish("", p["queue"], p.get("body", "").encode("utf-8"), properties=request))

    def wait(box):
        deadline = time.time() + 10
        while not box and time.time() < deadline:
            amqp_call(lambda: STATE["conn"].process_data_events(time_limit=min(0.2, max(0.0, deadline - time.time()))))
        return box[0] if box else None

    got = wait(requests)
    if got is None:
        raise RuntimeError("the request never reached " + p["queue"])
    props, body = got
    answer = pika.BasicProperties(correlation_id=props.correlation_id)
    amqp_call(lambda: ch.basic_publish("", props.reply_to, b"re:" + body, properties=answer))
    result = {"replyTo": props.reply_to or "", "reply": "", "correlation": ""}
    reply = wait(replies)
    if reply is not None:
        result.update(reply=reply[1].decode("utf-8", errors="replace"), correlation=reply[0].correlation_id or "")
    if STATE["ch"] is ch and ch.is_open:
        amqp_call(lambda: ch.basic_cancel(request_tag))
        amqp_call(lambda: ch.basic_cancel(reply_tag))
    return result


def ack_like(fn):
    amqp_call(fn)
    barrier()
    return {}


def op_ack(p, raw, v):
    return ack_like(lambda: channel().basic_ack(int(p["tag"]), multiple=b(p, "multiple")))


def op_ackAll(p, raw, v):
    tags = v[p["from"].lstrip("$")]["_tags"]
    for tag in tags:
        amqp_call(lambda: channel().basic_ack(tag))
    barrier()
    return {"count": len(tags)}


def op_nack(p, raw, v):
    return ack_like(lambda: channel().basic_nack(int(p["tag"]), multiple=b(p, "multiple"), requeue=p.get("requeue") != "false"))


def op_reject(p, raw, v):
    return ack_like(lambda: channel().basic_reject(int(p["tag"]), requeue=p.get("requeue") != "false"))


CONTROL = ("useCredentials",)


def run_file(path, variables):
    counts = {"PASS": 0, "FAIL": 0, "CONNECT": 0}
    name = path.replace("\\", "/").rsplit("/", 1)[-1]
    for number, line in enumerate(open(path, encoding="utf-8"), 1):
        text = line.strip()
        if not text or text.startswith("#"):
            continue
        status, detail = "PASS", ""
        op = text.split()[0]
        try:
            op, params, raw, expects = parse_line(text, variables)
            expected_error = next((w for k, o, w in expects if k == "error"), None)
            if UNREACHABLE and op not in CONTROL:
                raise ConnectionError("unreachable")
            try:
                result = globals()["op_" + op](params, raw, variables)
                if expected_error is not None:
                    status, detail = "FAIL", "expected error %s but the call worked" % expected_error
                else:
                    problem = check(result, expects)
                    if problem:
                        status, detail = "FAIL", problem
                if "as" in params:
                    variables[params["as"]] = result
            except AmqpError as e:
                if expected_error is not None and e.code in expected_error.split("|"):
                    problem = check({"closed": e.closed}, expects)
                    if problem:
                        status, detail = "FAIL", "error %s, but %s" % (e.code, problem)
                else:
                    status, detail = "FAIL", "error %s (%s): %s" % (e.code, e.closed, e.text[:160])
        except Exception as e:  # noqa: BLE001 - anything else is a failure of the line
            if UNREACHABLE:
                status, detail = "CONNECT", type(e).__name__
            else:
                status, detail = "FAIL", "%s: %s" % (type(e).__name__, str(e)[:200])
                drop_connection()
        counts[status] += 1
        print("RESULT %s %s:%d %s%s" % (status, name, number, op, (" :: " + detail) if detail else ""), flush=True)
    return counts


def main():
    variables, total = {}, {"PASS": 0, "FAIL": 0, "CONNECT": 0}
    for path in ARGS["scenario"]:
        for k, val in run_file(path, variables).items():
            total[k] += val
    drop_connection()
    print("SUMMARY lang=%s variant=%s client=pika-%s pass=%d fail=%d connect=%d" % (
        ARGS["lang"], ARGS.get("variant", ""), pika.__version__, total["PASS"], total["FAIL"], total["CONNECT"]), flush=True)


main()

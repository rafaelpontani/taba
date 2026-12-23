// The Java driver of the broker gateway contract tests (connectors/gateway-contract-broker/README.md): reads the scenario
// files and runs each line through com.rabbitmq:amqp-client, the way an application would. Prints one `RESULT` line per
// scenario line. The same source builds against the 5.x and the 4.x series of the client.
//
//   java Main --uri amqp://user:password@host:5672 --cred name=user:password ... \
//       --prefix gb-java-0101 --lang java --variant current --scenario file.scn ...

import com.rabbitmq.client.AMQP;
import com.rabbitmq.client.AlreadyClosedException;
import com.rabbitmq.client.AuthenticationFailureException;
import com.rabbitmq.client.Channel;
import com.rabbitmq.client.Connection;
import com.rabbitmq.client.ConnectionFactory;
import com.rabbitmq.client.DefaultConsumer;
import com.rabbitmq.client.Envelope;
import com.rabbitmq.client.GetResponse;
import com.rabbitmq.client.LongString;
import com.rabbitmq.client.ShutdownSignalException;
import com.rabbitmq.client.impl.ClientVersion;

import java.io.IOException;
import java.math.BigDecimal;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.URI;
import java.net.URLDecoder;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Base64;
import java.util.Collections;
import java.util.Date;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class Main {
    static final Map<String, String> ARGS = new HashMap<>();
    static final List<String> FILES = new ArrayList<>();
    static final Map<String, String[]> CREDS = new HashMap<>();
    static URI base;

    /** An answer of the broker that closed the channel or the connection. */
    static class AmqpError extends Exception {
        final String code;
        final String closed;
        final String text;

        AmqpError(int code, String closed, String text) {
            super(code + " " + closed + ": " + text);
            this.code = String.valueOf(code);
            this.closed = closed;
            this.text = text == null ? "" : text;
        }
    }

    // ---- the connection the scenario lines share ------------------------------------------------------------------------

    static Connection conn;
    static Channel ch;
    static boolean confirm;
    static String user;
    static String password;
    static String vhost;
    static final List<Integer> RETURNED = Collections.synchronizedList(new ArrayList<>());

    static String enc(String s) throws Exception {
        return URLEncoder.encode(s, "UTF-8").replace("+", "%20");
    }

    static String uriNow() throws Exception {
        int port = base.getPort() < 0 ? 5672 : base.getPort();
        String u = "amqp://" + enc(user) + ":" + enc(password) + "@" + base.getHost() + ":" + port;
        if (vhost != null) {
            u += "/" + enc(vhost);
        }
        return u;
    }

    static void dropConnection() {
        Connection c = conn;
        conn = null;
        ch = null;
        confirm = false;
        if (c != null && c.isOpen()) {
            try {
                c.close(2000);
            } catch (Exception e) {
                // already gone
            }
        }
    }

    static AmqpError fromShutdown(ShutdownSignalException s) {
        Object reason = s.getReason();
        if (reason instanceof AMQP.Connection.Close) {
            AMQP.Connection.Close c = (AMQP.Connection.Close) reason;
            conn = null;
            ch = null;
            confirm = false;
            return new AmqpError(c.getReplyCode(), "connection", c.getReplyText());
        }
        if (reason instanceof AMQP.Channel.Close) {
            AMQP.Channel.Close c = (AMQP.Channel.Close) reason;
            ch = null;
            confirm = false;
            return new AmqpError(c.getReplyCode(), "channel", c.getReplyText());
        }
        boolean hard = s.isHardError();
        if (hard) {
            conn = null;
        }
        ch = null;
        confirm = false;
        return new AmqpError(0, hard ? "connection" : "channel", String.valueOf(s.getMessage()));
    }

    static ShutdownSignalException shutdownOf(Throwable t) {
        for (Throwable c = t; c != null; c = c.getCause()) {
            if (c instanceof ShutdownSignalException) {
                return (ShutdownSignalException) c;
            }
        }
        return null;
    }

    static Connection connection() throws Exception {
        if (conn == null || !conn.isOpen()) {
            conn = null;
            ch = null;
            confirm = false;
            ConnectionFactory f = new ConnectionFactory();
            f.setUri(uriNow());
            f.setConnectionTimeout(10000);
            f.setAutomaticRecoveryEnabled(false);
            f.setRequestedHeartbeat(10);
            try {
                conn = f.newConnection();
            } catch (AuthenticationFailureException e) {
                throw new AmqpError(403, "connection", e.getMessage());
            } catch (IOException e) {
                ShutdownSignalException s = shutdownOf(e);
                if (s != null) {
                    throw fromShutdown(s);
                }
                throw e;
            }
        }
        return conn;
    }

    static Channel channel() throws Exception {
        Connection c = connection();
        if (ch == null || !ch.isOpen()) {
            final Channel opened = c.createChannel();
            opened.addReturnListener((replyCode, replyText, exchange, routingKey, props, body) -> {
                if (ch == opened) {
                    RETURNED.add(replyCode);
                }
            });
            ch = opened;
            confirm = false;
        }
        return ch;
    }

    interface Call<T> {
        T run() throws Exception;
    }

    /** Runs fn and turns a channel or connection closed by the broker into an AmqpError. */
    static <T> T amqp(Call<T> fn) throws Exception {
        try {
            return fn.run();
        } catch (AmqpError e) {
            throw e;
        } catch (Exception e) {
            ShutdownSignalException s = shutdownOf(e);
            if (s != null) {
                throw fromShutdown(s);
            }
            throw e;
        }
    }

    /** A synchronous call after an asynchronous one (ack, nack, publish without confirms), so that a channel the broker
     *  closed in the meantime shows up on this line and not on the next one. It uses the channel of the call and never
     *  opens another: when the broker's close arrived first, channel() would open a new one, the declare would work
     *  there and the error would be lost (KI-043). */
    static void barrier() throws Exception {
        final Channel current = ch;
        if (current == null) {
            channel();
            return;
        }
        if (!current.isOpen()) {
            ShutdownSignalException s = current.getCloseReason();
            if (s == null && !conn.isOpen()) {
                s = conn.getCloseReason();
            }
            if (s != null) {
                throw fromShutdown(s);
            }
            throw new AmqpError(0, "channel", "the channel is closed");
        }
        amqp(() -> current.exchangeDeclarePassive("amq.direct"));
    }

    // ---- the scenario language -------------------------------------------------------------------------------------------

    static final Pattern VARIABLE = Pattern.compile("\\{p\\}|\\{lang\\}|\\{prev\\}|\\$([A-Za-z0-9_]+)\\.([A-Za-z0-9_]+)");
    static final Pattern EXPECT = Pattern.compile("^([A-Za-z0-9_.-]+)(>=|<=|!=|=|~)(.*)$");

    static String unquote(String s) {
        try {
            return URLDecoder.decode(s.replace("+", "%2B"), "UTF-8");
        } catch (Exception e) {
            return s;
        }
    }

    static String expand(String value, Map<String, Map<String, Object>> vars) {
        StringBuilder out = new StringBuilder();
        Matcher m = VARIABLE.matcher(value);
        int last = 0;
        while (m.find()) {
            out.append(unquote(value.substring(last, m.start())));
            String whole = m.group();
            if (whole.equals("{p}")) {
                out.append(ARGS.get("prefix"));
            } else if (whole.equals("{lang}")) {
                out.append(ARGS.get("lang"));
            } else if (whole.equals("{prev}")) {
                out.append(ARGS.getOrDefault("prev", ""));
            } else {
                Map<String, Object> r = vars.get(m.group(1));
                Object v = r == null ? null : r.get(m.group(2));
                out.append(v == null ? "" : String.valueOf(v));
            }
            last = m.end();
        }
        out.append(unquote(value.substring(last)));
        return out.toString();
    }

    static List<String> items(String raw, Map<String, Map<String, Object>> vars) {
        List<String> out = new ArrayList<>();
        if (raw == null || raw.isEmpty()) {
            return out;
        }
        for (String x : raw.split(",", -1)) {
            out.add(expand(x, vars));
        }
        return out;
    }

    static String check(Map<String, Object> r, List<String[]> expects) {
        for (String[] e : expects) {
            if (e[0].equals("error")) {
                continue;
            }
            Object v = r.get(e[0]);
            String got = v == null ? "" : String.valueOf(v);
            boolean ok;
            switch (e[1]) {
                case "=":
                    ok = e[2].equals("*") ? !got.isEmpty() : got.equals(e[2]);
                    break;
                case "!=":
                    ok = !got.equals(e[2]);
                    break;
                case "~":
                    ok = got.contains(e[2]);
                    break;
                default:
                    try {
                        double g = Double.parseDouble(got);
                        double w = Double.parseDouble(e[2]);
                        ok = e[1].equals(">=") ? g >= w : g <= w;
                    } catch (NumberFormatException ex) {
                        ok = false;
                    }
            }
            if (!ok) {
                return e[0] + e[1] + e[2] + " but was '" + (got.length() > 200 ? got.substring(0, 200) : got) + "'";
            }
        }
        return null;
    }

    // ---- values: from the scenario to AMQP, from AMQP to the text the scenario compares -----------------------------------

    static Object fieldValue(String type, String text) {
        switch (type) {
            case "str":
                return text;
            case "int":
                return Integer.parseInt(text);
            case "long":
                return Long.parseLong(text);
            case "bool":
                return text.equals("true");
            case "float":
                return Double.parseDouble(text);
            case "bytes":
                return Base64.getDecoder().decode(text);
            case "timestamp":
                return new Date(Long.parseLong(text) * 1000L);
            case "table":
            case "array":
                return Json.toField(Json.parse(text));
            default:
                throw new IllegalArgumentException("unknown field type " + type);
        }
    }

    static Map<String, Object> fieldTable(List<String> entries) {
        if (entries.isEmpty()) {
            return null;
        }
        Map<String, Object> t = new LinkedHashMap<>();
        for (String entry : entries) {
            String[] parts = entry.split(":", 3);
            t.put(parts[0], fieldValue(parts[1], parts[2]));
        }
        return t;
    }

    static Object plain(Object v) {
        if (v instanceof LongString) {
            return v.toString();
        }
        if (v instanceof byte[]) {
            return "b64:" + Base64.getEncoder().encodeToString((byte[]) v);
        }
        if (v instanceof Date) {
            return ((Date) v).getTime() / 1000L;
        }
        if (v instanceof BigDecimal) {
            return ((BigDecimal) v).toPlainString();
        }
        if (v instanceof Map) {
            Map<String, Object> out = new TreeMap<>();
            for (Map.Entry<?, ?> e : ((Map<?, ?>) v).entrySet()) {
                out.put(String.valueOf(e.getKey()), plain(e.getValue()));
            }
            return out;
        }
        if (v instanceof List) {
            List<Object> out = new ArrayList<>();
            for (Object x : (List<?>) v) {
                out.add(plain(x));
            }
            return out;
        }
        return v;
    }

    static String render(Object v) {
        if (v == null) {
            return "";
        }
        if (v instanceof LongString) {
            return v.toString();
        }
        if (v instanceof byte[]) {
            return "b64:" + Base64.getEncoder().encodeToString((byte[]) v);
        }
        if (v instanceof Date) {
            return String.valueOf(((Date) v).getTime() / 1000L);
        }
        if (v instanceof BigDecimal) {
            return ((BigDecimal) v).toPlainString();
        }
        if (v instanceof Double || v instanceof Float) {
            double d = ((Number) v).doubleValue();
            return d == Math.rint(d) && !Double.isInfinite(d) ? String.valueOf((long) d) : String.valueOf(d);
        }
        if (v instanceof Map || v instanceof List) {
            return Json.write(plain(v));
        }
        return String.valueOf(v);
    }

    static AMQP.BasicProperties properties(Map<String, String> p, Map<String, String> raw, Map<String, Map<String, Object>> vars) {
        AMQP.BasicProperties.Builder b = new AMQP.BasicProperties.Builder();
        if (p.containsKey("contentType") && !p.get("contentType").isEmpty()) {
            b.contentType(p.get("contentType"));
        }
        for (String entry : items(raw.get("props"), vars)) {
            String name = entry.substring(0, entry.indexOf(':'));
            String value = entry.substring(entry.indexOf(':') + 1);
            switch (name) {
                case "contentEncoding": b.contentEncoding(value); break;
                case "correlationId": b.correlationId(value); break;
                case "replyTo": b.replyTo(value); break;
                case "messageId": b.messageId(value); break;
                case "timestamp": b.timestamp(new Date(Long.parseLong(value) * 1000L)); break;
                case "type": b.type(value); break;
                case "appId": b.appId(value); break;
                case "deliveryMode": b.deliveryMode(Integer.parseInt(value)); break;
                case "priority": b.priority(Integer.parseInt(value)); break;
                case "expiration": b.expiration(value); break;
                case "userId": b.userId(value); break;
                default: throw new IllegalArgumentException("unknown property " + name);
            }
        }
        b.headers(fieldTable(items(raw.get("headers"), vars)));
        return b.build();
    }

    static Map<String, Object> messageFields(Envelope env, AMQP.BasicProperties pr, byte[] body, Map<String, Object> r) {
        r.put("empty", "false");
        r.put("tag", env.getDeliveryTag());
        r.put("redelivered", env.isRedeliver() ? "true" : "false");
        r.put("exchange", env.getExchange());
        r.put("routingKey", env.getRoutingKey());
        r.put("size", body.length);
        r.put("body", new String(body, StandardCharsets.UTF_8));
        r.put("bodyB64", Base64.getEncoder().encodeToString(body));
        r.put("contentType", pr.getContentType() == null ? "" : pr.getContentType());
        putProp(r, "contentEncoding", pr.getContentEncoding());
        putProp(r, "correlationId", pr.getCorrelationId());
        putProp(r, "replyTo", pr.getReplyTo());
        putProp(r, "messageId", pr.getMessageId());
        putProp(r, "timestamp", pr.getTimestamp() == null ? null : pr.getTimestamp().getTime() / 1000L);
        putProp(r, "type", pr.getType());
        putProp(r, "appId", pr.getAppId());
        putProp(r, "deliveryMode", pr.getDeliveryMode());
        putProp(r, "priority", pr.getPriority());
        putProp(r, "expiration", pr.getExpiration());
        putProp(r, "userId", pr.getUserId());
        Map<String, Object> headers = pr.getHeaders() == null ? Collections.<String, Object>emptyMap() : pr.getHeaders();
        // RabbitMQ.Client 7 with confirms marks each publish with a header of its own: the client's, not counted.
        r.put("headers", headers.size() - (headers.containsKey("x-dotnet-pub-seq-no") ? 1 : 0));
        for (Map.Entry<String, Object> e : headers.entrySet()) {
            r.put("header_" + e.getKey(), render(e.getValue()));
        }
        Object death = headers.get("x-death");
        if (death instanceof List && !((List<?>) death).isEmpty() && ((List<?>) death).get(0) instanceof Map) {
            Map<?, ?> first = (Map<?, ?>) ((List<?>) death).get(0);
            r.put("xdeathReason", render(first.get("reason")));
            r.put("xdeathQueue", render(first.get("queue")));
            r.put("xdeathCount", render(first.get("count")));
        }
        return r;
    }

    static void putProp(Map<String, Object> r, String name, Object value) {
        if (value != null) {
            r.put("prop_" + name, value);
        }
    }

    // ---- the operations --------------------------------------------------------------------------------------------------------

    static boolean flag(Map<String, String> p, String key) {
        return "true".equals(p.get(key));
    }

    static Map<String, Object> result() {
        return new HashMap<>();
    }

    static Map<String, Object> publishOne(String exchange, String key, byte[] body, AMQP.BasicProperties props, boolean mandatory) throws Exception {
        Channel c = channel();
        int before = RETURNED.size();
        Map<String, Object> r = result();
        r.put("returned", "false");
        amqp(() -> {
            c.basicPublish(exchange, key, mandatory, props, body);
            return null;
        });
        if (confirm) {
            boolean acked = amqp(() -> c.waitForConfirms(20000));
            r.put("confirmed", acked ? "true" : "false");
        } else {
            r.put("confirmed", "");
            barrier();
        }
        if (RETURNED.size() > before) {
            r.put("returned", "true");
            r.put("replyCode", RETURNED.get(RETURNED.size() - 1));
        }
        return r;
    }

    static class Delivery {
        final Envelope env;
        final AMQP.BasicProperties props;
        final byte[] body;

        Delivery(Envelope env, AMQP.BasicProperties props, byte[] body) {
            this.env = env;
            this.props = props;
            this.body = body;
        }
    }

    /** Consumes until `count` deliveries arrive or `timeout` seconds pass; the consumer is cancelled at the end and the
     *  deliveries stay unacknowledged (RabbitMQ does not requeue what a cancelled consumer holds). */
    static List<Delivery> collect(String queue, int count, double timeout, boolean noAck, Map<String, Object> args) throws Exception {
        Channel c = channel();
        LinkedBlockingQueue<Delivery> inbox = new LinkedBlockingQueue<>();
        String tag = amqp(() -> c.basicConsume(queue, noAck, args, new DefaultConsumer(c) {
            @Override
            public void handleDelivery(String consumerTag, Envelope envelope, AMQP.BasicProperties properties, byte[] body) {
                inbox.add(new Delivery(envelope, properties, body));
            }
        }));
        List<Delivery> got = new ArrayList<>();
        long deadline = System.nanoTime() + (long) (timeout * 1e9);
        while (got.size() < count) {
            long left = deadline - System.nanoTime();
            if (left <= 0 || !c.isOpen()) {
                break;
            }
            Delivery d = inbox.poll(Math.min(left, 200_000_000L), TimeUnit.NANOSECONDS);
            if (d != null) {
                got.add(d);
            }
        }
        if (c.isOpen()) {
            amqp(() -> {
                c.basicCancel(tag);
                return null;
            });
        }
        return got;
    }

    /** A request and its answer through direct reply-to: the channel consumes `amq.rabbitmq.reply-to` (no ack),
     *  publishes the request with that reply-to, takes it from `queue` as a server would and answers to the
     *  reply-to it carries, then waits for the answer on the reply consumer. */
    static Map<String, Object> directReply(String queue, String body) throws Exception {
        Channel c = channel();
        LinkedBlockingQueue<Delivery> replies = new LinkedBlockingQueue<>();
        LinkedBlockingQueue<Delivery> requests = new LinkedBlockingQueue<>();
        String replyTag = amqp(() -> c.basicConsume("amq.rabbitmq.reply-to", true, new DefaultConsumer(c) {
            @Override
            public void handleDelivery(String consumerTag, Envelope envelope, AMQP.BasicProperties properties, byte[] b) {
                replies.add(new Delivery(envelope, properties, b));
            }
        }));
        String requestTag = amqp(() -> c.basicConsume(queue, true, new DefaultConsumer(c) {
            @Override
            public void handleDelivery(String consumerTag, Envelope envelope, AMQP.BasicProperties properties, byte[] b) {
                requests.add(new Delivery(envelope, properties, b));
            }
        }));
        AMQP.BasicProperties request = new AMQP.BasicProperties.Builder().replyTo("amq.rabbitmq.reply-to").correlationId("rpc-1").build();
        amqp(() -> {
            c.basicPublish("", queue, request, body.getBytes(StandardCharsets.UTF_8));
            return null;
        });
        Delivery got = requests.poll(10, TimeUnit.SECONDS);
        if (got == null) {
            throw new IllegalStateException("the request never reached " + queue);
        }
        String replyTo = got.props.getReplyTo();
        AMQP.BasicProperties answer = new AMQP.BasicProperties.Builder().correlationId(got.props.getCorrelationId()).build();
        byte[] text = ("re:" + new String(got.body, StandardCharsets.UTF_8)).getBytes(StandardCharsets.UTF_8);
        amqp(() -> {
            c.basicPublish("", replyTo, answer, text);
            return null;
        });
        Delivery reply = replies.poll(10, TimeUnit.SECONDS);
        if (c.isOpen()) {
            amqp(() -> {
                c.basicCancel(requestTag);
                c.basicCancel(replyTag);
                return null;
            });
        }
        Map<String, Object> r = result();
        r.put("replyTo", replyTo == null ? "" : replyTo);
        r.put("reply", reply == null ? "" : new String(reply.body, StandardCharsets.UTF_8));
        r.put("correlation", reply == null || reply.props.getCorrelationId() == null ? "" : reply.props.getCorrelationId());
        return r;
    }

    static Map<String, Object> consumed(List<Delivery> got) {
        Map<String, Object> r = result();
        List<String> bodies = new ArrayList<>();
        List<Long> tags = new ArrayList<>();
        long last = 0;
        for (Delivery d : got) {
            bodies.add(new String(d.body, StandardCharsets.UTF_8));
            tags.add(d.env.getDeliveryTag());
            last = Math.max(last, d.env.getDeliveryTag());
        }
        if (!got.isEmpty()) {
            messageFields(got.get(0).env, got.get(0).props, got.get(0).body, r);
            r.put("lastTag", last);
        } else {
            r.put("lastTag", "");
        }
        r.put("count", got.size());
        r.put("bodies", String.join(",", bodies));
        List<String> sorted = new ArrayList<>(bodies);
        Collections.sort(sorted);
        r.put("sorted", String.join(",", sorted));
        r.put("_tags", tags);
        return r;
    }

    static Map<String, Object> run(String op, Map<String, String> p, Map<String, String> raw, Map<String, Map<String, Object>> vars) throws Exception {
        switch (op) {
            case "useCredentials": {
                dropConnection();
                String[] c = CREDS.get(p.get("name"));
                user = c[0];
                password = c[1];
                vhost = p.get("vhost");
                return result();
            }
            case "closeChannel": {
                Channel c = channel();
                ch = null;
                confirm = false;
                amqp(() -> {
                    c.close();
                    return null;
                });
                return result();
            }
            case "closeConnection":
                connection();
                dropConnection();
                return result();
            case "confirmSelect": {
                Channel c = channel();
                if (!confirm) {
                    amqp(c::confirmSelect);
                    confirm = true;
                }
                return result();
            }
            case "txSelect":
                amqp(() -> channel().txSelect());
                return result();
            case "txCommit": {
                int before = RETURNED.size();
                amqp(() -> channel().txCommit());
                Map<String, Object> r = result();
                r.put("returned", RETURNED.size() > before ? "true" : "false");
                if (RETURNED.size() > before) r.put("replyCode", RETURNED.get(RETURNED.size() - 1));
                return r;
            }
            case "txRollback":
                amqp(() -> channel().txRollback());
                return result();
            case "qos":
                amqp(() -> {
                    channel().basicQos(Integer.parseInt(p.get("prefetch")), flag(p, "global"));
                    return null;
                });
                return result();
            case "declareQueue": {
                Map<String, Object> args = fieldTable(items(raw.get("args"), vars));
                String name = p.getOrDefault("name", "");
                AMQP.Queue.DeclareOk ok = amqp(() -> flag(p, "passive") ? channel().queueDeclarePassive(name)
                        : channel().queueDeclare(name, flag(p, "durable"), flag(p, "exclusive"), flag(p, "autoDelete"), args));
                Map<String, Object> r = result();
                r.put("queue", ok.getQueue());
                r.put("messages", ok.getMessageCount());
                r.put("consumers", ok.getConsumerCount());
                return r;
            }
            case "deleteQueue": {
                AMQP.Queue.DeleteOk ok = amqp(() -> channel().queueDelete(p.get("queue"), flag(p, "ifUnused"), flag(p, "ifEmpty")));
                Map<String, Object> r = result();
                r.put("messages", ok.getMessageCount());
                return r;
            }
            case "purgeQueue": {
                AMQP.Queue.PurgeOk ok = amqp(() -> channel().queuePurge(p.get("queue")));
                Map<String, Object> r = result();
                r.put("messages", ok.getMessageCount());
                return r;
            }
            case "declareExchange": {
                Map<String, Object> args = fieldTable(items(raw.get("args"), vars));
                String type = p.getOrDefault("type", "direct");
                amqp(() -> flag(p, "passive") ? channel().exchangeDeclarePassive(p.get("name"))
                        : channel().exchangeDeclare(p.get("name"), type, flag(p, "durable"), flag(p, "autoDelete"), flag(p, "internal"), args));
                return result();
            }
            case "deleteExchange":
                amqp(() -> channel().exchangeDelete(p.get("name")));
                return result();
            case "bindQueue": {
                Map<String, Object> args = fieldTable(items(raw.get("args"), vars));
                amqp(() -> channel().queueBind(p.get("queue"), p.get("exchange"), p.getOrDefault("key", ""), args));
                return result();
            }
            case "unbindQueue": {
                Map<String, Object> args = fieldTable(items(raw.get("args"), vars));
                amqp(() -> channel().queueUnbind(p.get("queue"), p.get("exchange"), p.getOrDefault("key", ""), args));
                return result();
            }
            case "bindExchange":
                amqp(() -> channel().exchangeBind(p.get("destination"), p.get("source"), p.getOrDefault("key", "")));
                return result();
            case "unbindExchange":
                amqp(() -> channel().exchangeUnbind(p.get("destination"), p.get("source"), p.getOrDefault("key", "")));
                return result();
            case "publish": {
                byte[] body = p.containsKey("bodyB64") ? Base64.getDecoder().decode(p.get("bodyB64"))
                        : p.getOrDefault("body", "").getBytes(StandardCharsets.UTF_8);
                return publishOne(p.getOrDefault("exchange", ""), p.getOrDefault("key", ""), body, properties(p, raw, vars), flag(p, "mandatory"));
            }
            case "directReply":
                return directReply(p.get("queue"), p.getOrDefault("body", ""));
            case "publishBig": {
                byte[] body = new byte[Integer.parseInt(p.get("size"))];
                java.util.Arrays.fill(body, (byte) 'x');
                return publishOne(p.getOrDefault("exchange", ""), p.getOrDefault("key", ""), body, properties(p, raw, vars), false);
            }
            case "publishMany": {
                int ok = 0;
                for (String body : items(raw.get("bodies"), vars)) {
                    Map<String, Object> r = publishOne(p.getOrDefault("exchange", ""), p.getOrDefault("key", ""),
                            body.getBytes(StandardCharsets.UTF_8), properties(p, raw, vars), false);
                    if ("true".equals(r.get("confirmed"))) {
                        ok++;
                    }
                }
                Map<String, Object> r = result();
                r.put("ok", ok);
                return r;
            }
            case "get": {
                GetResponse g = amqp(() -> channel().basicGet(p.get("queue"), flag(p, "noAck")));
                Map<String, Object> r = result();
                if (g == null) {
                    r.put("empty", "true");
                    return r;
                }
                messageFields(g.getEnvelope(), g.getProps(), g.getBody(), r);
                r.put("messageCount", g.getMessageCount());
                return r;
            }
            case "consume":
                return consumed(collect(p.get("queue"), Integer.parseInt(p.get("count")), Double.parseDouble(p.get("timeout")), flag(p, "noAck"),
                        fieldTable(items(raw.get("args"), vars))));
            case "drainAll": {
                int want = Integer.parseInt(p.get("count"));
                long deadline = System.nanoTime() + (long) (Double.parseDouble(p.get("timeout")) * 1e9);
                List<Delivery> got = new ArrayList<>();
                while (got.size() < want && System.nanoTime() < deadline) {
                    double left = (deadline - System.nanoTime()) / 1e9;
                    List<Delivery> batch = collect(p.get("queue"), want - got.size(), Math.min(1.0, Math.max(0.1, left)), false, null);
                    for (Delivery d : batch) {
                        amqp(() -> {
                            ch.basicAck(d.env.getDeliveryTag(), false);
                            return null;
                        });
                    }
                    got.addAll(batch);
                }
                barrier();
                return consumed(got);
            }
            case "ack":
                amqp(() -> {
                    channel().basicAck(Long.parseLong(p.get("tag")), flag(p, "multiple"));
                    return null;
                });
                barrier();
                return result();
            case "ackAll": {
                @SuppressWarnings("unchecked")
                List<Long> tags = (List<Long>) vars.get(p.get("from").replaceFirst("^\\$", "")).get("_tags");
                Channel c = channel();
                for (Long tag : tags) {
                    amqp(() -> {
                        c.basicAck(tag, false);
                        return null;
                    });
                }
                barrier();
                Map<String, Object> r = result();
                r.put("count", tags.size());
                return r;
            }
            case "nack":
                amqp(() -> {
                    channel().basicNack(Long.parseLong(p.get("tag")), flag(p, "multiple"), !"false".equals(p.get("requeue")));
                    return null;
                });
                barrier();
                return result();
            case "reject":
                amqp(() -> {
                    channel().basicReject(Long.parseLong(p.get("tag")), !"false".equals(p.get("requeue")));
                    return null;
                });
                barrier();
                return result();
            default:
                throw new IllegalArgumentException("unknown operation " + op);
        }
    }

    static boolean reachable() {
        try (Socket s = new Socket()) {
            s.connect(new InetSocketAddress(base.getHost(), base.getPort() < 0 ? 5672 : base.getPort()), 3000);
            return true;
        } catch (IOException e) {
            return false;
        }
    }

    static int[] runFile(String path, Map<String, Map<String, Object>> vars, boolean unreachable) throws Exception {
        int[] counts = new int[3];
        String name = Paths.get(path).getFileName().toString();
        List<String> lines = Files.readAllLines(Paths.get(path), StandardCharsets.UTF_8);
        for (int i = 0; i < lines.size(); i++) {
            String text = lines.get(i).trim();
            if (text.isEmpty() || text.startsWith("#")) {
                continue;
            }
            String status = "PASS";
            String detail = "";
            int arrow = text.indexOf(" => ");
            String head = arrow >= 0 ? text.substring(0, arrow) : text;
            String tail = arrow >= 0 ? text.substring(arrow + 4) : "";
            String[] parts = head.split("\\s+");
            String op = parts[0];
            try {
                Map<String, String> params = new HashMap<>();
                Map<String, String> raw = new HashMap<>();
                for (int k = 1; k < parts.length; k++) {
                    int eq = parts[k].indexOf('=');
                    String key = eq >= 0 ? parts[k].substring(0, eq) : parts[k];
                    String value = eq >= 0 ? parts[k].substring(eq + 1) : "";
                    raw.put(key, value);
                    params.put(key, expand(value, vars));
                }
                List<String[]> expects = new ArrayList<>();
                String expected = null;
                for (String token : tail.trim().isEmpty() ? new String[0] : tail.trim().split("\\s+")) {
                    Matcher m = EXPECT.matcher(token);
                    if (!m.matches()) {
                        throw new IllegalArgumentException("bad expectation " + token);
                    }
                    String[] e = {m.group(1), m.group(2), expand(m.group(3), vars)};
                    expects.add(e);
                    if (e[0].equals("error")) {
                        expected = e[2];
                    }
                }
                if (unreachable && !op.equals("useCredentials")) {
                    throw new IOException("unreachable");
                }
                try {
                    Map<String, Object> r = run(op, params, raw, vars);
                    if (expected != null) {
                        status = "FAIL";
                        detail = "expected error " + expected + " but the call worked";
                    } else {
                        String problem = check(r, expects);
                        if (problem != null) {
                            status = "FAIL";
                            detail = problem;
                        }
                    }
                    if (params.containsKey("as")) {
                        vars.put(params.get("as"), r);
                    }
                } catch (AmqpError e) {
                    boolean matched = false;
                    if (expected != null) {
                        for (String code : expected.split("\\|")) {
                            matched = matched || code.equals(e.code);
                        }
                    }
                    if (matched) {
                        Map<String, Object> r = result();
                        r.put("closed", e.closed);
                        String problem = check(r, expects);
                        if (problem != null) {
                            status = "FAIL";
                            detail = "error " + e.code + ", but " + problem;
                        }
                    } else {
                        status = "FAIL";
                        detail = "error " + e.code + " (" + e.closed + "): " + (e.text.length() > 160 ? e.text.substring(0, 160) : e.text);
                    }
                }
            } catch (Exception e) {
                if (unreachable) {
                    status = "CONNECT";
                    detail = e.getClass().getSimpleName();
                } else {
                    String msg = String.valueOf(e.getMessage());
                    status = "FAIL";
                    detail = e.getClass().getSimpleName() + ": " + (msg.length() > 200 ? msg.substring(0, 200) : msg);
                    dropConnection();
                }
            }
            counts[status.equals("PASS") ? 0 : status.equals("FAIL") ? 1 : 2]++;
            System.out.println("RESULT " + status + " " + name + ":" + (i + 1) + " " + op + (detail.isEmpty() ? "" : " :: " + detail));
            System.out.flush();
        }
        return counts;
    }

    public static void main(String[] argv) throws Exception {
        for (int i = 0; i + 1 < argv.length; i += 2) {
            String key = argv[i].substring(2);
            String value = argv[i + 1];
            if (key.equals("scenario")) {
                FILES.add(value);
            } else if (key.equals("cred")) {
                String name = value.substring(0, value.indexOf('='));
                String pair = value.substring(value.indexOf('=') + 1);
                CREDS.put(name, new String[] {pair.substring(0, pair.indexOf(':')), pair.substring(pair.indexOf(':') + 1)});
            } else {
                ARGS.put(key, value);
            }
        }
        base = new URI(ARGS.get("uri"));
        String info = base.getRawUserInfo();
        user = unquote(info.substring(0, info.indexOf(':')));
        password = unquote(info.substring(info.indexOf(':') + 1));
        boolean unreachable = !reachable();
        Map<String, Map<String, Object>> vars = new HashMap<>();
        int[] total = new int[3];
        for (String f : FILES) {
            int[] c = runFile(f, vars, unreachable);
            for (int k = 0; k < 3; k++) {
                total[k] += c[k];
            }
        }
        dropConnection();
        System.out.println("SUMMARY lang=" + ARGS.get("lang") + " variant=" + ARGS.getOrDefault("variant", "") + " client=amqp-client-"
                + ClientVersion.VERSION + " pass=" + total[0] + " fail=" + total[1] + " connect=" + total[2]);
        System.exit(0);
    }
}

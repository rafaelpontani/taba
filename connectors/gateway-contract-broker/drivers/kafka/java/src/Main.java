// The Kafka driver of the broker gateway contract tests in Java (connectors/gateway-contract-broker/README.md): reads the
// scenario files and runs each line through kafka-clients, the way an application would. Prints one `RESULT` line per
// scenario line and a `SUMMARY`.
//
//   java Main --uri kafka://host:9092 --prefix P --lang java --variant current --cred ok=user:password [--prev LANG] --scenario FILE...

import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Properties;
import java.util.Set;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;

import org.apache.kafka.clients.admin.Admin;
import org.apache.kafka.clients.admin.AlterConfigOp;
import org.apache.kafka.clients.admin.Config;
import org.apache.kafka.clients.admin.ConfigEntry;
import org.apache.kafka.clients.admin.ConsumerGroupDescription;
import org.apache.kafka.clients.admin.NewPartitions;
import org.apache.kafka.clients.admin.NewTopic;
import org.apache.kafka.clients.consumer.ConsumerRecord;
import org.apache.kafka.clients.consumer.KafkaConsumer;
import org.apache.kafka.clients.consumer.OffsetAndMetadata;
import org.apache.kafka.clients.producer.KafkaProducer;
import org.apache.kafka.clients.producer.ProducerRecord;
import org.apache.kafka.clients.producer.RecordMetadata;
import org.apache.kafka.common.TopicPartition;
import org.apache.kafka.common.config.ConfigResource;
import org.apache.kafka.common.errors.ApiException;
import org.apache.kafka.common.errors.TimeoutException;
import org.apache.kafka.common.header.Header;
import org.apache.kafka.common.protocol.Errors;
import org.apache.kafka.common.serialization.ByteArrayDeserializer;
import org.apache.kafka.common.serialization.ByteArraySerializer;

public class Main {
    static final int TIMEOUT_MS = 15000;
    static final Map<String, String> ARGS = new HashMap<>();
    static final Map<String, String[]> CREDS = new HashMap<>();
    static final List<String> FILES = new ArrayList<>();
    static Admin admin;
    static final Map<String, KafkaProducer<byte[], byte[]>> PRODUCERS = new HashMap<>();

    /** A refusal with the Kafka error name. */
    static class OpError extends Exception {
        final String name;
        OpError(String name) { super(name); this.name = name; }
    }

    /** Nothing answers at the bootstrap address. */
    static class Unreachable extends Exception {
        Unreachable(String detail) { super(detail); }
    }

    interface Op { Map<String, String> run(Map<String, String> f) throws Exception; }

    static Properties common() {
        Properties p = new Properties();
        String[] c = CREDS.get("ok");
        p.put("bootstrap.servers", ARGS.get("uri").split("://", 2)[1]);
        p.put("security.protocol", "SASL_PLAINTEXT");
        p.put("sasl.mechanism", "PLAIN");
        p.put("sasl.jaas.config", "org.apache.kafka.common.security.plain.PlainLoginModule required username=\""
            + c[0] + "\" password=\"" + c[1] + "\";");
        p.put("request.timeout.ms", "10000");
        p.put("default.api.timeout.ms", String.valueOf(TIMEOUT_MS));
        return p;
    }

    /** The Kafka name of a client error. */
    static Exception kafkaError(Throwable e) {
        Throwable cur = e;
        while ((cur instanceof ExecutionException || cur instanceof org.apache.kafka.common.KafkaException)
            && cur.getCause() != null && !(cur instanceof ApiException)) {
            cur = cur.getCause();
        }
        if (cur instanceof TimeoutException && String.valueOf(cur.getMessage()).contains("node assignment")) {
            return new Unreachable(cur.getMessage());
        }
        if (cur instanceof ApiException) {
            Errors error = Errors.forException(cur);
            if (error != Errors.UNKNOWN_SERVER_ERROR || cur.getClass() == org.apache.kafka.common.errors.UnknownServerException.class) {
                return new OpError(error.name());
            }
        }
        return new OpError(cur.getClass().getSimpleName() + ": " + cur.getMessage());
    }

    static <T> T get(org.apache.kafka.common.KafkaFuture<T> future) throws Exception {
        try {
            return future.get(TIMEOUT_MS, TimeUnit.MILLISECONDS);
        } catch (Exception e) {
            throw kafkaError(e);
        }
    }

    static String text(byte[] b) { return b == null ? "-" : new String(b, StandardCharsets.UTF_8); }

    static String decode(String s) { return URLDecoder.decode(s.replace("+", "%2B"), StandardCharsets.UTF_8); }

    static Map<String, String> createTopic(Map<String, String> f) throws Exception {
        Map<String, String> configs = new HashMap<>();
        for (String pair : f.getOrDefault("config", "").split(",")) {
            int i = pair.indexOf(':');
            if (i > 0) configs.put(pair.substring(0, i), pair.substring(i + 1));
        }
        NewTopic topic = new NewTopic(f.get("name"), Optional.of(Integer.parseInt(f.get("partitions"))), Optional.of((short) 1))
            .configs(configs);
        get(admin.createTopics(List.of(topic)).all());
        return Map.of();
    }

    static Map<String, String> describeTopic(Map<String, String> f) throws Exception {
        var topics = get(admin.describeTopics(List.of(f.get("name"))).allTopicNames());
        return Map.of("partitions", String.valueOf(topics.get(f.get("name")).partitions().size()));
    }

    static Map<String, String> createPartitions(Map<String, String> f) throws Exception {
        get(admin.createPartitions(Map.of(f.get("name"), NewPartitions.increaseTo(Integer.parseInt(f.get("count"))))).all());
        return Map.of();
    }

    static Map<String, String> deleteTopic(Map<String, String> f) throws Exception {
        get(admin.deleteTopics(List.of(f.get("name"))).all());
        return Map.of();
    }

    static KafkaProducer<byte[], byte[]> producer(String compression) {
        return PRODUCERS.computeIfAbsent(compression == null ? "none" : compression, c -> {
            Properties p = common();
            p.put("acks", "all");
            p.put("linger.ms", "0");
            p.put("compression.type", c);
            p.put("delivery.timeout.ms", String.valueOf(TIMEOUT_MS));
            p.put("max.block.ms", String.valueOf(TIMEOUT_MS));
            return new KafkaProducer<>(p, new ByteArraySerializer(), new ByteArraySerializer());
        });
    }

    static Map<String, String> produce(Map<String, String> f) throws Exception {
        byte[] key = f.containsKey("key") ? f.get("key").getBytes(StandardCharsets.UTF_8) : null;
        ProducerRecord<byte[], byte[]> record = new ProducerRecord<>(f.get("topic"), Integer.parseInt(f.get("partition")), key,
            decode(f.get("value")).getBytes(StandardCharsets.UTF_8));
        for (String pair : f.getOrDefault("headers", "").split(",")) {
            int i = pair.indexOf(':');
            if (i > 0) record.headers().add(pair.substring(0, i), pair.substring(i + 1).getBytes(StandardCharsets.UTF_8));
        }
        try {
            RecordMetadata meta = producer(f.get("compression")).send(record).get(TIMEOUT_MS, TimeUnit.MILLISECONDS);
            return Map.of("offset", String.valueOf(meta.offset()));
        } catch (Exception e) {
            throw kafkaError(e);
        }
    }

    static KafkaConsumer<byte[], byte[]> consumer(String group) { return consumer(group, null); }

    static KafkaConsumer<byte[], byte[]> consumer(String group, String isolation) {
        Properties p = common();
        if (isolation != null) p.put("isolation.level", isolation);
        p.put("enable.auto.commit", "false");
        p.put("auto.offset.reset", "earliest");
        if (group != null) p.put("group.id", group);
        return new KafkaConsumer<>(p, new ByteArrayDeserializer(), new ByteArrayDeserializer());
    }

    static List<ConsumerRecord<byte[], byte[]>> poll(KafkaConsumer<byte[], byte[]> c, int count, long ms) {
        List<ConsumerRecord<byte[], byte[]>> out = new ArrayList<>();
        long deadline = System.currentTimeMillis() + ms;
        while (out.size() < count && System.currentTimeMillis() < deadline) {
            for (ConsumerRecord<byte[], byte[]> r : c.poll(Duration.ofMillis(500))) {
                if (out.size() < count) out.add(r);
            }
        }
        return out;
    }

    static Map<String, String> fetch(Map<String, String> f) throws Exception {
        TopicPartition tp = new TopicPartition(f.get("topic"), Integer.parseInt(f.get("partition")));
        List<ConsumerRecord<byte[], byte[]>> records;
        try (KafkaConsumer<byte[], byte[]> c = consumer(null, f.get("isolation"))) {
            c.assign(List.of(tp));
            c.seek(tp, Long.parseLong(f.get("offset")));
            records = poll(c, Integer.parseInt(f.get("count")), Long.parseLong(f.getOrDefault("wait", String.valueOf(TIMEOUT_MS))));
        } catch (Exception e) {
            throw kafkaError(e);
        }
        List<String> values = new ArrayList<>(), keys = new ArrayList<>(), headers = new ArrayList<>();
        for (ConsumerRecord<byte[], byte[]> r : records) {
            values.add(text(r.value()));
            keys.add(text(r.key()));
        }
        if (!records.isEmpty()) {
            for (Header h : records.get(records.size() - 1).headers()) headers.add(h.key() + ":" + text(h.value()));
        }
        return Map.of("values", String.join(",", values), "keys", String.join(",", keys), "headers", String.join(",", headers));
    }

    static Map<String, String> listOffset(Map<String, String> f) throws Exception {
        TopicPartition tp = new TopicPartition(f.get("topic"), Integer.parseInt(f.get("partition")));
        try (KafkaConsumer<byte[], byte[]> c = consumer(null)) {
            Map<TopicPartition, Long> offsets = "earliest".equals(f.get("at"))
                ? c.beginningOffsets(List.of(tp)) : c.endOffsets(List.of(tp));
            return Map.of("offset", String.valueOf(offsets.get(tp)));
        } catch (Exception e) {
            throw kafkaError(e);
        }
    }

    static Map<String, String> groupConsume(Map<String, String> f) throws Exception {
        List<String> values = new ArrayList<>();
        try (KafkaConsumer<byte[], byte[]> c = consumer(f.get("group"))) {
            c.subscribe(List.of(f.get("topic")));
            for (ConsumerRecord<byte[], byte[]> r : poll(c, Integer.parseInt(f.get("count")), 2L * TIMEOUT_MS)) {
                values.add(text(r.value()));
            }
            c.commitSync();
        } catch (Exception e) {
            throw kafkaError(e);
        }
        Collections.sort(values);
        return Map.of("values", String.join(",", values));
    }

    static Map<String, String> committed(Map<String, String> f) throws Exception {
        TopicPartition tp = new TopicPartition(f.get("topic"), Integer.parseInt(f.get("partition")));
        try (KafkaConsumer<byte[], byte[]> c = consumer(f.get("group"))) {
            Set<TopicPartition> one = new HashSet<>(List.of(tp));
            OffsetAndMetadata o = c.committed(one).get(tp);
            return Map.of("offset", String.valueOf(o == null ? -1 : o.offset()));
        } catch (Exception e) {
            throw kafkaError(e);
        }
    }

    static final Map<String, KafkaProducer<byte[], byte[]>> TXN_PRODUCERS = new HashMap<>();

    /** A producer that lost its transactional.id: the clients name it in more than one way. */
    static Exception txnError(Throwable e) {
        for (Throwable cur = e; cur != null; cur = cur.getCause()) {
            if (cur instanceof org.apache.kafka.common.errors.ProducerFencedException
                || cur instanceof org.apache.kafka.common.errors.InvalidProducerEpochException) return new OpError("FENCED");
        }
        return kafkaError(e);
    }

    static KafkaProducer<byte[], byte[]> txnProducer(String id, String timeout) {
        Properties p = common();
        p.put("transactional.id", id);
        p.put("transaction.timeout.ms", timeout == null ? "60000" : timeout);
        p.put("linger.ms", "0");
        p.put("delivery.timeout.ms", String.valueOf(TIMEOUT_MS));
        p.put("max.block.ms", String.valueOf(TIMEOUT_MS));
        KafkaProducer<byte[], byte[]> producer = new KafkaProducer<>(p, new ByteArraySerializer(), new ByteArraySerializer());
        producer.initTransactions();
        return producer;
    }

    static Map<String, String> txnBegin(Map<String, String> f) throws Exception {
        try {
            if (!TXN_PRODUCERS.containsKey(f.get("name"))) TXN_PRODUCERS.put(f.get("name"), txnProducer(f.get("id"), f.get("timeout")));
            TXN_PRODUCERS.get(f.get("name")).beginTransaction();
            return Map.of();
        } catch (Exception e) {
            throw txnError(e);
        }
    }

    static Map<String, String> txnProduce(Map<String, String> f) throws Exception {
        ProducerRecord<byte[], byte[]> record = new ProducerRecord<>(f.get("topic"), Integer.parseInt(f.get("partition")), null,
            decode(f.get("value")).getBytes(StandardCharsets.UTF_8));
        try {
            RecordMetadata meta = TXN_PRODUCERS.get(f.get("name")).send(record).get(TIMEOUT_MS, TimeUnit.MILLISECONDS);
            return Map.of("offset", String.valueOf(meta.offset()));
        } catch (Exception e) {
            throw txnError(e);
        }
    }

    static Map<String, String> txnCommit(Map<String, String> f) throws Exception {
        try {
            TXN_PRODUCERS.get(f.get("name")).commitTransaction();
            return Map.of();
        } catch (Exception e) {
            throw txnError(e);
        }
    }

    static Map<String, String> txnAbort(Map<String, String> f) throws Exception {
        try {
            TXN_PRODUCERS.get(f.get("name")).abortTransaction();
            return Map.of();
        } catch (Exception e) {
            throw txnError(e);
        }
    }

    static Map<String, String> txnTransform(Map<String, String> f) throws Exception {
        List<String> values = new ArrayList<>();
        try (KafkaProducer<byte[], byte[]> out = txnProducer(f.get("id"), null);
             KafkaConsumer<byte[], byte[]> in = consumer(f.get("group"), "read_committed")) {
            in.subscribe(List.of(f.get("from")));
            Map<TopicPartition, OffsetAndMetadata> next = new HashMap<>();
            List<ConsumerRecord<byte[], byte[]>> records = poll(in, Integer.parseInt(f.get("count")), 2L * TIMEOUT_MS);
            out.beginTransaction();
            for (ConsumerRecord<byte[], byte[]> r : records) {
                values.add(text(r.value()));
                out.send(new ProducerRecord<>(f.get("to"), 0, null, ("t-" + text(r.value())).getBytes(StandardCharsets.UTF_8)));
                next.put(new TopicPartition(r.topic(), r.partition()), new OffsetAndMetadata(r.offset() + 1));
            }
            out.sendOffsetsToTransaction(next, in.groupMetadata());
            if ("commit".equals(f.get("end"))) out.commitTransaction();
            else out.abortTransaction();
        } catch (Exception e) {
            throw txnError(e);
        }
        return Map.of("values", String.join(",", values));
    }

    static Map<String, String> describeConfig(Map<String, String> f) throws Exception {
        ConfigResource resource = new ConfigResource(ConfigResource.Type.TOPIC, f.get("topic"));
        Config config = get(admin.describeConfigs(List.of(resource)).all()).get(resource);
        ConfigEntry entry = config.get(f.get("key"));
        return Map.of("value", entry == null || entry.value() == null ? "-" : entry.value());
    }

    static Map<String, String> alterConfig(Map<String, String> f) throws Exception {
        ConfigResource resource = new ConfigResource(ConfigResource.Type.TOPIC, f.get("topic"));
        AlterConfigOp op = new AlterConfigOp(new ConfigEntry(f.get("key"), f.get("value")), AlterConfigOp.OpType.SET);
        get(admin.incrementalAlterConfigs(Map.of(resource, List.of(op))).all());
        return Map.of();
    }

    @SuppressWarnings("deprecation")
    static Map<String, String> listGroups(Map<String, String> f) throws Exception {
        boolean listed = get(admin.listConsumerGroups().all()).stream().anyMatch(g -> g.groupId().equals(f.get("group")));
        return Map.of("listed", listed ? "yes" : "no");
    }

    @SuppressWarnings("deprecation")
    static Map<String, String> describeGroup(Map<String, String> f) throws Exception {
        ConsumerGroupDescription g = get(admin.describeConsumerGroups(List.of(f.get("group"))).all()).get(f.get("group"));
        return Map.of("state", g.state().toString().toLowerCase(java.util.Locale.ROOT), "members", String.valueOf(g.members().size()));
    }

    static final Map<String, Op> OPS = Map.ofEntries(
        Map.entry("createTopic", Main::createTopic), Map.entry("describeTopic", Main::describeTopic),
        Map.entry("createPartitions", Main::createPartitions), Map.entry("deleteTopic", Main::deleteTopic),
        Map.entry("produce", Main::produce), Map.entry("fetch", Main::fetch), Map.entry("listOffset", Main::listOffset),
        Map.entry("groupConsume", Main::groupConsume), Map.entry("committed", Main::committed),
        Map.entry("describeConfig", Main::describeConfig), Map.entry("alterConfig", Main::alterConfig),
        Map.entry("txnBegin", Main::txnBegin), Map.entry("txnProduce", Main::txnProduce),
        Map.entry("txnCommit", Main::txnCommit), Map.entry("txnAbort", Main::txnAbort),
        Map.entry("txnTransform", Main::txnTransform),
        Map.entry("listGroups", Main::listGroups), Map.entry("describeGroup", Main::describeGroup));
    // Metadata travels to the other parts of a cluster: a describe after a create or a delete may see the old state for a moment.
    static final Set<String> EVENTUAL = Set.of("describeTopic", "describeConfig", "listGroups", "describeGroup");

    static String substitute(String s) {
        return s.replace("{p}", ARGS.get("prefix")).replace("{lang}", ARGS.get("lang")).replace("{prev}", ARGS.getOrDefault("prev", ""));
    }

    static Map<String, String> fields(String text) {
        Map<String, String> out = new HashMap<>();
        for (String t : text.trim().split("\\s+")) {
            if (t.isEmpty()) continue;
            int i = t.indexOf('=');
            out.put(t.substring(0, i), t.substring(i + 1));
        }
        return out;
    }

    static String compare(String op, Map<String, String> expected, Map<String, String> got) {
        for (Map.Entry<String, String> e : expected.entrySet()) {
            String want = decode(e.getValue());
            if (op.equals("groupConsume") && e.getKey().equals("values")) {
                List<String> parts = new ArrayList<>(List.of(want.split(",")));
                Collections.sort(parts);
                want = String.join(",", parts);
            }
            if (!want.equals(got.get(e.getKey()))) {
                return e.getKey() + ": expected '" + want + "', got '" + got.get(e.getKey()) + "'";
            }
        }
        return null;
    }

    static String[] runLine(String op, Map<String, String> f, Map<String, String> expected) throws Exception {
        String wantError = expected.remove("error");
        long deadline = System.currentTimeMillis() + (EVENTUAL.contains(op) || "yes".equals(f.get("stable")) ? 60000 : 0);
        while (true) {
            String detail;
            try {
                Map<String, String> got = OPS.get(op).run(f);
                detail = wantError != null ? "expected error " + wantError + ", it succeeded" : compare(op, expected, got);
            } catch (OpError e) {
                detail = e.name.equals(wantError) ? null : "error " + e.name;
            }
            if (detail == null) return new String[] {"PASS", ""};
            if (System.currentTimeMillis() >= deadline) return new String[] {"FAIL", detail};
            Thread.sleep(500);
        }
    }

    public static void main(String[] argv) throws Exception {
        for (int i = 0; i + 1 < argv.length; i += 2) {
            String key = argv[i].substring(2), value = argv[i + 1];
            if (key.equals("cred")) {
                int eq = value.indexOf('='), colon = value.indexOf(':', eq);
                CREDS.put(value.substring(0, eq), new String[] {value.substring(eq + 1, colon), value.substring(colon + 1)});
            } else if (key.equals("scenario")) {
                FILES.add(value);
            } else {
                ARGS.put(key, value);
            }
        }
        admin = Admin.create(common());
        Map<String, Integer> total = new HashMap<>(Map.of("PASS", 0, "FAIL", 0, "CONNECT", 0));
        for (String file : FILES) {
            List<String> lines = Files.readAllLines(Paths.get(file), StandardCharsets.UTF_8);
            String name = Paths.get(file).getFileName().toString();
            for (int n = 0; n < lines.size(); n++) {
                String line = lines.get(n).trim();
                if (line.isEmpty() || line.startsWith("#")) continue;
                String[] sides = substitute(line).split(" => ", 2);
                String left = sides[0].trim();
                int space = left.indexOf(' ');
                String op = space < 0 ? left : left.substring(0, space);
                String[] result;
                try {
                    result = runLine(op, fields(space < 0 ? "" : left.substring(space)), fields(sides.length > 1 ? sides[1] : ""));
                } catch (Unreachable e) {
                    result = new String[] {"CONNECT", e.getMessage()};
                } catch (Exception e) {
                    result = new String[] {"FAIL", e.getClass().getSimpleName() + ": " + e.getMessage()};
                }
                total.merge(result[0], 1, Integer::sum);
                System.out.println("RESULT " + result[0] + " " + name + ":" + (n + 1) + " " + op + (result[1].isEmpty() ? "" : " :: " + result[1]));
            }
        }
        System.out.println("SUMMARY lang=" + ARGS.get("lang") + " variant=" + ARGS.getOrDefault("variant", "") + " client=kafka-clients-"
            + org.apache.kafka.common.utils.AppInfoParser.getVersion() + " pass=" + total.get("PASS") + " fail=" + total.get("FAIL")
            + " connect=" + total.get("CONNECT"));
        System.exit(0);
    }
}

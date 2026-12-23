// Kafka Streams in the ecosystem contract (connectors/gateway-contract-broker/README.md, "Kafka Streams"): an application
// that counts words, with a repartition topic and a changelog, killed in the middle of its work and started again.
//
//   java -cp <kafka libs> Streams.java check <guarantee>     guarantee: at_least_once | exactly_once_v2
//   env: BOOTSTRAP, JAAS
//
// `check` writes the words, runs the application as another process, kills it (SIGKILL) once it has written part of the
// counts, writes more words, starts it again and reads the output with read_committed. Each count of a word goes to the
// output, so with exactly_once_v2 the counts of a word must be 1, 2, 3... with none repeated and none missing; with
// at_least_once the last count of each word is at least the number of times it was written. One `RESULT` line per check;
// each waits for a state (a safety net of WAIT_MS), never for a fixed time.

import java.io.File;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.TreeMap;
import org.apache.kafka.clients.admin.Admin;
import org.apache.kafka.clients.admin.NewTopic;
import org.apache.kafka.clients.consumer.ConsumerRecord;
import org.apache.kafka.clients.consumer.KafkaConsumer;
import org.apache.kafka.clients.producer.KafkaProducer;
import org.apache.kafka.clients.producer.ProducerRecord;
import org.apache.kafka.common.TopicPartition;
import org.apache.kafka.common.serialization.LongDeserializer;
import org.apache.kafka.common.serialization.Serdes;
import org.apache.kafka.common.serialization.StringDeserializer;
import org.apache.kafka.common.serialization.StringSerializer;
import org.apache.kafka.streams.KafkaStreams;
import org.apache.kafka.streams.StreamsBuilder;
import org.apache.kafka.streams.errors.StreamsUncaughtExceptionHandler;
import org.apache.kafka.streams.kstream.Consumed;
import org.apache.kafka.streams.kstream.Grouped;
import org.apache.kafka.streams.kstream.Materialized;
import org.apache.kafka.streams.kstream.Produced;
import org.apache.kafka.streams.state.Stores;

public class Streams {
    static final int WORDS = 5;
    static final int ROUNDS = 40;
    static final long WAIT_MS = 180_000;

    static Properties connection() {
        Properties p = new Properties();
        p.put("bootstrap.servers", System.getenv("BOOTSTRAP"));
        p.put("security.protocol", "SASL_PLAINTEXT");
        p.put("sasl.mechanism", "PLAIN");
        p.put("sasl.jaas.config", System.getenv("JAAS"));
        return p;
    }

    static String input(String guarantee) {
        return "gb-streams-" + guarantee + "-in";
    }

    static String output(String guarantee) {
        return "gb-streams-" + guarantee + "-out";
    }

    static void app(String guarantee) throws Exception {
        StreamsBuilder builder = new StreamsBuilder();
        builder.stream(input(guarantee), Consumed.with(Serdes.String(), Serdes.String()))
            .groupBy((key, word) -> word, Grouped.with(Serdes.String(), Serdes.String()))
            .count(Materialized.<String, Long>as(Stores.inMemoryKeyValueStore("counts"))
                .withKeySerde(Serdes.String()).withValueSerde(Serdes.Long()))
            .toStream()
            .to(output(guarantee), Produced.with(Serdes.String(), Serdes.Long()));
        Properties p = connection();
        p.put("application.id", "gb-streams-" + guarantee);
        p.put("processing.guarantee", guarantee);
        p.put("replication.factor", "1");
        // Every update of a count goes to the output, instead of the last one of each commit.
        p.put("statestore.cache.max.bytes", "0");
        p.put("commit.interval.ms", "200");
        p.put("state.dir", new File(System.getProperty("java.io.tmpdir"), "streams-" + ProcessHandle.current().pid()).getPath());
        // The killed instance is out of the group after this.
        p.put("consumer.session.timeout.ms", "10000");
        p.put("consumer.heartbeat.interval.ms", "1000");
        p.put("consumer.auto.offset.reset", "earliest");
        KafkaStreams streams = new KafkaStreams(builder.build(), p);
        streams.setUncaughtExceptionHandler(e -> {
            e.printStackTrace();
            return StreamsUncaughtExceptionHandler.StreamThreadExceptionResponse.REPLACE_THREAD;
        });
        Runtime.getRuntime().addShutdownHook(new Thread(() -> streams.close(Duration.ofSeconds(20))));
        streams.start();
        Thread.currentThread().join();
    }

    static void write(String guarantee, int from, int to) throws Exception {
        try (KafkaProducer<String, String> producer =
                 new KafkaProducer<>(connection(), new StringSerializer(), new StringSerializer())) {
            for (int round = from; round < to; round++) {
                for (int word = 0; word < WORDS; word++) {
                    producer.send(new ProducerRecord<>(input(guarantee), "k" + round + "-" + word, "word" + word)).get();
                }
            }
        }
    }

    /** The counts of each word in the order of the output, read until `enough` or the safety net. */
    static Map<String, List<Long>> read(String guarantee, java.util.function.Predicate<Map<String, List<Long>>> enough, Process app) {
        Properties p = connection();
        p.put("isolation.level", "read_committed");
        Map<String, List<Long>> counts = new TreeMap<>();
        try (KafkaConsumer<String, Long> consumer = new KafkaConsumer<>(p, new StringDeserializer(), new LongDeserializer())) {
            TopicPartition partition = new TopicPartition(output(guarantee), 0);
            consumer.assign(Collections.singletonList(partition));
            consumer.seek(partition, 0);
            long deadline = System.currentTimeMillis() + WAIT_MS;
            while (!enough.test(counts) && System.currentTimeMillis() < deadline && app.isAlive()) {
                for (ConsumerRecord<String, Long> record : consumer.poll(Duration.ofMillis(500))) {
                    counts.computeIfAbsent(record.key(), k -> new ArrayList<>()).add(record.value());
                }
            }
        }
        return counts;
    }

    static Process start(String guarantee) throws Exception {
        List<String> command = new ArrayList<>();
        command.add(ProcessHandle.current().info().command().orElse("java"));
        command.add("-cp");
        command.add(System.getProperty("java.class.path"));
        command.add(System.getenv("SOURCE"));
        command.add("app");
        command.add(guarantee);
        return new ProcessBuilder(command).inheritIO().redirectOutput(ProcessBuilder.Redirect.DISCARD).start();
    }

    static boolean all(Map<String, List<Long>> counts, long last) {
        return counts.size() == WORDS
            && counts.values().stream().allMatch(c -> c.stream().mapToLong(Long::longValue).max().orElse(0) >= last);
    }

    static void result(boolean ok, String name, Object detail) {
        String text = String.valueOf(detail);
        System.out.println("RESULT " + (ok ? "PASS" : "FAIL") + " ecosystem " + name
            + (ok ? "" : " :: " + text.substring(0, Math.min(600, text.length()))));
    }

    static void check(String guarantee) throws Exception {
        String name = "streams-" + guarantee;
        try (Admin admin = Admin.create(connection())) {
            admin.createTopics(List.of(new NewTopic(input(guarantee), 2, (short) 1),
                new NewTopic(output(guarantee), 1, (short) 1))).all().get();
        }
        write(guarantee, 0, ROUNDS / 2);
        Process first = start(guarantee);
        Map<String, List<Long>> counts = read(guarantee, c -> !c.isEmpty(), first);
        result(!counts.isEmpty(), name + "-counts-before-the-kill", "no count in the output");
        first.destroyForcibly().waitFor();
        write(guarantee, ROUNDS / 2, ROUNDS);
        Process second = start(guarantee);
        Map<String, List<Long>> read = read(guarantee, c -> all(c, ROUNDS), second);
        result(all(read, ROUNDS), name + "-counts-everything-after-the-kill", read);
        if (guarantee.equals("exactly_once_v2")) {
            List<Long> expected = new ArrayList<>();
            for (long n = 1; n <= ROUNDS; n++) {
                expected.add(n);
            }
            result(read.size() == WORDS && read.values().stream().allMatch(expected::equals), name + "-each-count-once", read);
        }
        second.destroy();
        second.waitFor();
    }

    public static void main(String[] args) throws Exception {
        if (args[0].equals("app")) {
            app(args[1]);
        } else {
            check(args[1]);
        }
        System.exit(0);
    }
}

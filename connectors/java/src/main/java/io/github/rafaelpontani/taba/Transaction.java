package io.github.rafaelpontani.taba;

import java.nio.ByteBuffer;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;

/**
 * A transaction being put together (doc 55): messages to acknowledge and messages to publish that take effect all or
 * none, in one call. It lives only in memory until {@link #commit()}: a process that stops before it left nothing
 * behind. It is born with its {@link #getId() id}, so a commit that got no answer is sent again, by the connector or by
 * the caller, and is applied once. It is not safe for concurrent use.
 */
public final class Transaction {
    private static final SecureRandom RANDOM = new SecureRandom();

    private final TabaClient client;
    private final String id = newId();
    private final List<String> settle = new ArrayList<>();
    private final List<String> publish = new ArrayList<>();

    Transaction(TabaClient client) {
        this.client = client;
    }

    /** GUID v7. The server remembers what became of it for {@code transactions.retention} (1 h). */
    public String getId() {
        return id;
    }

    /** Nothing was added to it. */
    public boolean isEmpty() {
        return settle.isEmpty() && publish.isEmpty();
    }

    /** The message leaves the queue. */
    public Transaction ack(String topic, Message message) {
        return settle(topic, message, "ack");
    }

    /** The message goes back to the queue, ready at once. */
    public Transaction release(String topic, Message message) {
        return settle(topic, message, "release");
    }

    /** The message goes to the queue's dead-letter. Not on a FIFO queue. */
    public Transaction deadLetter(String topic, Message message) {
        return settle(topic, message, "deadLetter");
    }

    private Transaction settle(String topic, Message message, String action) {
        settle.add("{\"topic\":" + Json.quote(topic) + ",\"id\":" + Json.quote(message.getId())
                + ",\"receiptToken\":" + Json.quote(message.getReceiptToken()) + ",\"action\":\"" + action + "\"}");
        return this;
    }

    /** Publishes on a queue, a FIFO queue or a distributor. */
    public Transaction publish(String topic, BatchMessage message) {
        publish.add("{\"topic\":" + Json.quote(topic) + "," + message.toJson().substring(1));
        return this;
    }

    /**
     * Serializes {@code value} now, with the {@link TabaConfig#jsonSerializer(TabaJsonSerializer) jsonSerializer}: what
     * changes in it later does not change the message.
     */
    public Transaction publishJson(String topic, Object value) {
        return publish(topic, BatchMessage.json(client.serialize(value)));
    }

    /** Publishes a JSON text the application already built, without serializing. */
    public Transaction publishRawJson(String topic, String json) {
        return publish(topic, BatchMessage.json(json));
    }

    /** Publishes a text ({@code text/plain; charset=utf-8}). */
    public Transaction publishText(String topic, String text) {
        return publish(topic, BatchMessage.text(text));
    }

    /**
     * {@code POST /transactions}. A 503, a 502, a 504 and a failure of the network are retried with the same id, and
     * calling it again after an exception is safe while the server remembers it. {@code 409 transaction.aborted} says
     * that nothing was applied: a message was no longer this consumer's.
     */
    public TransactionResult commit() {
        return client.commitTransaction("{\"id\":\"" + id + "\",\"settle\":[" + String.join(",", settle)
                + "],\"publish\":[" + String.join(",", publish) + "]}");
    }

    public CompletableFuture<TransactionResult> commitAsync() {
        return client.async(this::commit);
    }

    /** A GUID v7: the instant, and random bits. */
    static String newId() {
        byte[] random = new byte[16];
        RANDOM.nextBytes(random);
        ByteBuffer bits = ByteBuffer.wrap(random);
        long high = System.currentTimeMillis() << 16 | 0x7000 | bits.getLong() & 0xfff;
        long low = bits.getLong() & 0x3fffffffffffffffL | 0x8000000000000000L;
        return new UUID(high, low).toString();
    }
}

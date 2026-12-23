package io.github.rafaelpontani.taba;

import static io.github.rafaelpontani.taba.ScriptedServer.HANG;
import static io.github.rafaelpontani.taba.ScriptedServer.reply;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.time.Duration;
import java.util.HashSet;
import java.util.Set;
import java.util.UUID;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

class TransactionTest {
    private static final String DONE = "{\"id\":\"t\",\"status\":\"committed\",\"results\":[{\"topic\":\"invoices\",\"id\":\"m9\"},"
            + "{\"topic\":\"events\",\"deliveries\":[{\"topic\":\"log\",\"partition\":2,\"offset\":7}]}]}";
    private static final String ABORTED = "{\"code\":\"transaction.aborted\",\"message\":\"m\"}";

    private ScriptedServer server;
    private TabaClient client;

    @BeforeEach
    void setUp() {
        server = new ScriptedServer();
        client = newClient(TabaConfig.of(server.url()));
    }

    /** The renewal of a handler asks for 40 s and never wakes up; the wait between two attempts is over at once. */
    private static TabaClient newClient(TabaConfig config) {
        return new TabaClient(config, wait -> {
            if (wait.getSeconds() > 30) {
                Thread.sleep(Long.MAX_VALUE);
            }
        });
    }

    @AfterEach
    void tearDown() throws Exception {
        client.close();
        server.close();
    }

    private static String messageJson(String id) {
        return "{\"id\":\"" + id + "\",\"body\":{},\"contentType\":\"application/json\",\"receiptToken\":\"rt-" + id + "\"}";
    }

    private static Message message(String id) {
        return ModelParser.parseMessage(messageJson(id));
    }

    private static ScriptedServer.Reply poll(String id) {
        return reply(200, "{\"messages\":[" + messageJson(id) + "]}");
    }

    private String sent(int request) {
        return server.requests.get(request).text();
    }

    /// UC: UC-CNT-049
    @Test
    void aTransactionIsOneCallWithEverythingInIt() {
        server.reply(reply(200, DONE));
        Transaction tx = client.transaction();
        assertTrue(tx.isEmpty());
        tx.ack("orders", message("m1"))
                .release("orders", message("m2"))
                .deadLetter("orders", message("m3"))
                .publish("invoices", BatchMessage.text("a").groupId("g").deduplicationId("d"))
                .publishRawJson("events", "{}");
        assertEquals(0, server.requests.size(), "nothing leaves before the commit");
        TransactionResult result = tx.commit();

        assertEquals(1, server.requests.size());
        assertEquals("POST", server.requests.get(0).method);
        assertEquals("{\"id\":\"" + tx.getId() + "\",\"settle\":["
                + "{\"topic\":\"orders\",\"id\":\"m1\",\"receiptToken\":\"rt-m1\",\"action\":\"ack\"},"
                + "{\"topic\":\"orders\",\"id\":\"m2\",\"receiptToken\":\"rt-m2\",\"action\":\"release\"},"
                + "{\"topic\":\"orders\",\"id\":\"m3\",\"receiptToken\":\"rt-m3\",\"action\":\"deadLetter\"}],\"publish\":["
                + "{\"topic\":\"invoices\",\"body\":\"YQ==\",\"bodyEncoding\":\"base64\",\"contentType\":\"text/plain; charset=utf-8\","
                + "\"groupId\":\"g\",\"deduplicationId\":\"d\"},"
                + "{\"topic\":\"events\",\"body\":\"e30=\",\"bodyEncoding\":\"base64\",\"contentType\":\"application/json\"}]}", sent(0));
        assertEquals(TransactionResult.Status.COMMITTED, result.getStatus());
        assertEquals("m9", result.getResults().get(0).getId());
        TransactionResult.Item copy = result.getResults().get(1).getDeliveries().get(0);
        assertEquals(2, copy.getPartition());
        assertEquals(7L, copy.getOffset());
    }

    /// UC: UC-CNT-049
    @Test
    void theIdIsAGuidV7OfNowAndNoTwoAreTheSame() {
        Set<String> ids = new HashSet<>();
        for (int i = 0; i < 1000; i++) {
            ids.add(client.transaction().getId());
        }
        assertEquals(1000, ids.size());
        for (String id : ids) {
            UUID guid = UUID.fromString(id);
            assertEquals(7, guid.version(), id);
            assertEquals(2, guid.variant(), id);
            long age = System.currentTimeMillis() - (guid.getMostSignificantBits() >>> 16);
            assertTrue(age >= 0 && age < 60000, id);
        }
    }

    /// UC: UC-CNT-049
    @Test
    void aCommitWithNoAnswerIsSentAgainWithTheSameIdAndContent() {
        client.close();
        client = newClient(TabaConfig.of(server.url()).requestTimeout(Duration.ofMillis(300)));
        server.reply(
                reply(503, "{\"code\":\"cluster.quorum-lost\"}"),
                HANG,
                reply(202, "{\"id\":\"t\",\"status\":\"committing\",\"results\":[]}"));
        Transaction tx = client.transaction().publishText("invoices", "a");
        assertEquals(TransactionResult.Status.COMMITTING, tx.commit().getStatus(), "not an error");
        assertEquals(3, server.requests.size());
        assertEquals(sent(0), sent(1));
        assertEquals(sent(0), sent(2));

        // A refusal is not sent again.
        server.reply(reply(409, ABORTED));
        TabaException refused = assertThrows(TabaException.class, tx::commit);
        assertEquals("transaction.aborted", refused.getCode());
        assertEquals(4, server.requests.size());

        server.reply(reply(200, "{\"id\":\"t\",\"status\":\"aborted\",\"results\":[]}"));
        assertEquals(TransactionResult.Status.ABORTED, client.getTransaction(tx.getId()).getStatus());
    }

    /// UC: UC-CNT-050
    @Test
    void aHandlerThatUsesTheTransactionAcknowledgesInIt() {
        server.reply(poll("m1"), reply(200, DONE));
        client.consume("orders", context -> context.getTransaction().publishText("invoices", "a"));
        assertEquals(2, server.requests.size(), "no ack of its own");
        assertTrue(sent(1).contains("\"receiptToken\":\"rt-m1\",\"action\":\"ack\""), sent(1));
        assertTrue(sent(1).contains("\"topic\":\"invoices\""), sent(1));

        // The message stays, and what was published goes out.
        server.reply(poll("m2"), reply(200, DONE));
        client.consume("orders", context -> {
            context.getTransaction().publishText("invoices", "a");
            context.setDelete(false);
        });
        assertTrue(sent(3).contains("\"settle\":[]"), sent(3));

        // An exception publishes nothing, and an aborted transaction is an exception of the call.
        server.reply(poll("m3"));
        assertThrows(IllegalStateException.class, () -> client.consume("orders", context -> {
            context.getTransaction().publishText("invoices", "a");
            throw new IllegalStateException("no");
        }));
        assertEquals(5, server.requests.size());
        server.reply(poll("m4"), reply(409, ABORTED));
        TabaException refused = assertThrows(TabaException.class, () -> client.consume(
                "orders", context -> context.getTransaction().publishText("invoices", "a")));
        assertEquals("transaction.aborted", refused.getCode());
    }
}

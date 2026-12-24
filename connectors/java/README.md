# taba-client (Java)

The Java client of [Taba](https://github.com/rafaelpontani/taba): the nine operations of the client API in a blocking form and as `CompletableFuture`, `subscribe`, consuming with a handler (with automatic renewal of the invisibility) and the call retries of the common contract. **No runtime dependencies**: the JDK's `java.net.http.HttpClient` and its own minimal JSON reader.

> Other languages: [Português (Brasil)](https://github.com/rafaelpontani/taba/blob/main/doc/pt-BR/21-conectores.md) · [all languages](https://github.com/rafaelpontani/taba/blob/main/doc/README.md)

- **Java 11 or later.** On [Maven Central](https://central.sonatype.com/artifact/io.github.rafaelpontani/taba-client) as `io.github.rafaelpontani:taba-client`, with the version of the Taba release.
- Safe for concurrent use: one `TabaClient` serves several threads.

```java
TabaConfig config = TabaConfig.of("http://localhost:8080").token(System.getenv("TABA_TOKEN"));

try (TabaClient client = new TabaClient(config)) {
    client.createTopic(TopicRequest.queue("orders"));
    client.publishText("orders", "hello");

    // Consume with a handler: the message is deleted if the handler does not throw.
    client.consume("orders", new ConsumeOptions().waitTime(20), context -> {
        System.out.println(context.getMessage().getBodyText());
    });

    // Or the whole loop, on its own thread, until it is closed.
    try (Subscription subscription = client.subscribe("orders", null, message -> {
        System.out.println(message.getBodyText());
    })) {
        Thread.sleep(60_000);
    }

    // Asynchronous: every operation has a ...Async form.
    CompletableFuture<Topic> topic = client.getTopicAsync("orders");
}
```

## Installing

Maven (`<version>` is the version of a Taba release, such as `0.3.22`; a candidate is `0.3.22-rc.1`):

```xml
<dependency>
  <groupId>io.github.rafaelpontani</groupId>
  <artifactId>taba-client</artifactId>
  <version><version></version>
</dependency>
```

Gradle: `implementation 'io.github.rafaelpontani:taba-client:<version>'`. The jar has no dependencies.

Every file on Maven Central is signed with GPG. Each [Release](https://github.com/rafaelpontani/taba/releases) also has the jar (`taba-client-<version>.jar`), with its checksum in `SHA256SUMS` and its provenance (`gh attestation verify <file> -R rafaelpontani/taba`), to put on the classpath. From the source: `cd connectors/java && mvn install`.

## JSON

The JDK has no JSON library, so the connector does not guess one. `publishJson` and the typed `consume(topic, Order.class, handler)` use the `TabaJsonSerializer` you put in the configuration; without it they fail with `client.invalid-config`. With Jackson:

```java
ObjectMapper mapper = new ObjectMapper();
config.jsonSerializer(new TabaJsonSerializer() {
    public String serialize(Object value) throws Exception { return mapper.writeValueAsString(value); }
    public <T> T deserialize(String json, Class<T> type) throws Exception { return mapper.readValue(json, type); }
});
```

`publish(topic, bytes)`, `publishRawJson` and `publishText` need no serializer.

## Declaring a topic

`createOrUpdateTopic(TopicRequest, Recreate)` (`PUT /topics/{topic}`, and the `...Async` form) creates the topic or brings it to the declared state, and returns a `TopicPut` with `getTopic()` and `getOutcome()` (`TopicOutcome.CREATED`, `UPDATED` or `RECREATED`). What is left out goes back to the server default (a full replacement, unlike the update); another type, `fifo` or `volatile` is the error `409 topic.immutable-mismatch` unless `recreate` is `if-empty` (only when the queue and its dead-letter are empty, `409 topic.not-empty` otherwise) or `always` (drops the messages; new `id`). After a `503` the call is repeated like the others. `deleteTopicIfEmpty(name)` only removes a queue with no message. `createTopic` does not change (`409` when it exists). Details: [Create or update a topic](https://github.com/rafaelpontani/taba/blob/main/doc/en-US/16-client-api.md#create-or-update-a-topic-put-topicstopic).

## Batches

Many messages in one request, next to the single calls (optional): `publishBatch(topic, List<BatchMessage>)`, `ackBatch(topic, messages)` and `changeVisibilityBatch(topic, messages, seconds)` (and the `...Async` forms) return one `BatchResult` per item (`isOk()`, `getStatus()`, `getId()`, `getErrorCode()`). Each item is answered as its single call, in order, and an item that failed comes back with its `status` and error code instead of throwing. The bodies go in base64, so any type fits. Details: [Messages in batch](https://github.com/rafaelpontani/taba/blob/main/doc/en-US/16-client-api.md#messages-in-batch-post-messagesbatch-ack-and-visibility).

## Transactions

Acknowledge a message and publish what its processing produced, **all or none**. In a handler, what goes in the transaction of the context goes out with the acknowledgement of the message; if the handler fails, nothing is published and the message comes back.

```java
client.consume("orders", new ConsumeOptions().waitTime(20), context -> {
    context.getTransaction().publishText("invoices", invoice(context.getMessage()));
});

// Outside a handler
TransactionResult result = client.transaction()
    .ack("orders", message)
    .publishText("invoices", "...")
    .commit();
```

A transaction is an object in memory until the commit, which is one request and is repeated by itself with the same `id` when the answer is lost: committing again is safe. The status `committing` is not an error: it is committed and still being applied. It needs a server with transactions (every node updated). Details: [Transactions](https://github.com/rafaelpontani/taba/blob/main/doc/en-US/55-transactions.md).

## Configuration

One object (the client does not read environment variables: `TABA_*` belongs to the server).

| Method | Default | |
|---|---|---|
| `baseUrl` | required | `http://host:port` or `https://...` |
| `token` | none | `Authorization: Bearer` |
| `connectTimeout` | 5 s | `Duration` |
| `requestTimeout` | 30 s | `Duration`, up to the response headers; `consume` uses `waitTime + 10 s` |
| `maxAttempts` | 3 | counting the first |
| `userAgent` | `taba-java/<version>` | |
| `jsonSerializer` | none | see above |
| `executor` | daemon threads of the client | where the `...Async` calls run |
| `sslContext` | the JVM's | an own `SSLContext` (a private CA, for example) |

## What differs from the other connectors

- `TabaException` is **unchecked** and carries `getStatus()`, `getCode()`, `getMessage()`, `getRequestId()`, `getRetryAfter()`, `getDetails()`. Test the code (`client.network`, `client.timeout`, `topic.not-found`...), never the message.
- **Cancelling:** interrupt the thread of a blocking call, or `future.cancel(true)` on an async one; either ends with a `CancellationException` (never a `TabaException`) and leaves the interrupted flag set. `Subscription.close()` stops the loop and waits for it; `Subscription.completion()` ends exceptionally if the server failed while consuming.
- Handlers are a `ThrowingConsumer`: they may throw a checked exception, which comes out of `consume` as `TabaClient.HandlerFailedException`.
- `Message.getBody()` is a copy of the bytes; `getBodyText()` is the UTF-8 text.
- TLS is the JVM's; the certificate is always verified.

## Tests

```
cd connectors/java
mvn test
```

The tests (JUnit 5) start a local server with the JDK's `com.sun.net.httpserver` that records every request and answers from a script (the equivalent of the C# `ScriptedHandler`). The **contract tests** run the same scenario against a real Taba (one node in Docker), on the oldest supported version: `contract/run.sh` (`../contract/run.sh` for all the connectors; [how it works](https://github.com/rafaelpontani/taba/blob/main/connectors/contract/README.md)).

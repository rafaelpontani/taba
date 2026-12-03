// connectors/java/examples/Batches.java
import io.github.rafaelpontani.taba.BatchMessage;
import io.github.rafaelpontani.taba.BatchResult;
import io.github.rafaelpontani.taba.ConsumeOptions;
import io.github.rafaelpontani.taba.Message;
import io.github.rafaelpontani.taba.TabaClient;
import io.github.rafaelpontani.taba.TabaConfig;
import io.github.rafaelpontani.taba.TopicRequest;
import java.util.ArrayList;
import java.util.List;

public class Batches {
    public static void main(String[] args) {
        String url = System.getenv().getOrDefault("TABA_URL", "http://localhost:8080");
        try (TabaClient client = new TabaClient(TabaConfig.of(url).token(System.getenv("TABA_TOKEN")))) {
            client.createOrUpdateTopic(new TopicRequest().name("readings").type("queue"));

            // Ten messages in one request; each item has its own result.
            List<BatchMessage> batch = new ArrayList<>();
            for (int i = 1; i <= 10; i++) {
                batch.add(BatchMessage.text("reading-" + i));
            }
            List<BatchResult> results = client.publishBatch("readings", batch);
            System.out.println("published " + results.stream().filter(BatchResult::isOk).count() + " messages in one call");

            long confirmed = 0;
            while (confirmed < 10) {
                List<Message> messages = client.consume("readings", new ConsumeOptions().maxMessages(10).waitTime(5));
                if (messages.isEmpty()) {
                    continue;
                }
                List<BatchResult> acks = client.ackBatch("readings", messages); // one request for all of them
                confirmed += acks.stream().filter(BatchResult::isOk).count();
                System.out.println("confirmed " + messages.size() + " in one call");
            }
            System.out.println("all " + confirmed + " confirmed");
        }
    }
}

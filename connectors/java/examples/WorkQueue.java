// connectors/java/examples/WorkQueue.java
import io.github.rafaelpontani.taba.ConsumeOptions;
import io.github.rafaelpontani.taba.Message;
import io.github.rafaelpontani.taba.TabaClient;
import io.github.rafaelpontani.taba.TabaConfig;
import io.github.rafaelpontani.taba.TopicRequest;

public class WorkQueue {
    public static void main(String[] args) {
        String url = System.getenv().getOrDefault("TABA_URL", "http://localhost:8080");
        try (TabaClient client = new TabaClient(TabaConfig.of(url).token(System.getenv("TABA_TOKEN")))) {
            // A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
            client.createOrUpdateTopic(new TopicRequest().name("jobs").type("queue").maxDeliveries(3L));
            for (String job : new String[] {"job-1", "job-2", "job-3"}) {
                client.publishText("jobs", job);
            }

            int done = 0;
            while (done < 3) {
                // Each message taken stays invisible to the other consumers for 2 s.
                ConsumeOptions options = new ConsumeOptions().maxMessages(10).waitTime(5).visibilityTimeout(2);
                for (Message message : client.consume("jobs", options)) {
                    if (message.getBodyText().equals("job-2") && message.getDeliveryCount() == 1) {
                        System.out.println("job-2 failed, it will come back"); // no ack: back in the queue when the 2 s are over
                        continue;
                    }
                    System.out.println("done " + message.getBodyText() + " (delivery " + message.getDeliveryCount() + ")");
                    client.ack("jobs", message);
                    done++;
                }
            }
        }
    }
}

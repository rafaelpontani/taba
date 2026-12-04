// connectors/java/examples/FirstApp.java
import io.github.rafaelpontani.taba.ConsumeOptions;
import io.github.rafaelpontani.taba.Message;
import io.github.rafaelpontani.taba.PublishResponse;
import io.github.rafaelpontani.taba.TabaClient;
import io.github.rafaelpontani.taba.TabaConfig;
import io.github.rafaelpontani.taba.TopicRequest;

public class FirstApp {
    public static void main(String[] args) {
        String url = System.getenv().getOrDefault("TABA_URL", "http://localhost:8080");
        try (TabaClient client = new TabaClient(TabaConfig.of(url).token(System.getenv("TABA_TOKEN")))) {
            // 1. Declare the queue: creates it, or leaves it as it is when it already exists.
            client.createOrUpdateTopic(new TopicRequest().name("orders").type("queue"));

            // 2. Publish a JSON message.
            PublishResponse published = client.publishRawJson("orders", "{\"order\": 9001}");
            System.out.println("published " + published.getId());

            // 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
            for (Message message : client.consume("orders", new ConsumeOptions().waitTime(5))) {
                System.out.println("received " + message.getBodyText() + " (delivery " + message.getDeliveryCount() + ")");
                client.ack("orders", message);
                System.out.println("confirmed");
            }
        }
    }
}

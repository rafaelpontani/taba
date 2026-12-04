// connectors/java/examples/PubSub.java
import io.github.rafaelpontani.taba.ConsumeOptions;
import io.github.rafaelpontani.taba.Message;
import io.github.rafaelpontani.taba.PublishResponse;
import io.github.rafaelpontani.taba.TabaClient;
import io.github.rafaelpontani.taba.TabaConfig;
import io.github.rafaelpontani.taba.TopicRequest;
import java.util.Arrays;

public class PubSub {
    public static void main(String[] args) {
        String url = System.getenv().getOrDefault("TABA_URL", "http://localhost:8080");
        try (TabaClient client = new TabaClient(TabaConfig.of(url).token(System.getenv("TABA_TOKEN")))) {
            // One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
            client.createOrUpdateTopic(new TopicRequest().name("events-billing").type("queue"));
            client.createOrUpdateTopic(new TopicRequest().name("events-shipping").type("queue"));
            client.createOrUpdateTopic(new TopicRequest().name("events").type("distributor").prefixes(Arrays.asList("events-")));

            PublishResponse published = client.publishRawJson("events", "{\"event\": \"order-created\", \"order\": 9001}");
            System.out.println("copied to " + published.getMatched() + " queues");

            for (String queue : new String[] {"events-billing", "events-shipping"}) {
                for (Message message : client.consume(queue, new ConsumeOptions().waitTime(5))) {
                    System.out.println(queue + " got " + message.getBodyText());
                    client.ack(queue, message);
                }
            }
        }
    }
}

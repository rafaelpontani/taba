// connectors/java/examples/Fifo.java
import io.github.rafaelpontani.taba.ConsumeOptions;
import io.github.rafaelpontani.taba.Message;
import io.github.rafaelpontani.taba.PublishOptions;
import io.github.rafaelpontani.taba.PublishResponse;
import io.github.rafaelpontani.taba.TabaClient;
import io.github.rafaelpontani.taba.TabaConfig;
import io.github.rafaelpontani.taba.TopicRequest;
import java.nio.charset.StandardCharsets;

public class Fifo {
    public static void main(String[] args) {
        String url = System.getenv().getOrDefault("TABA_URL", "http://localhost:8080");
        try (TabaClient client = new TabaClient(TabaConfig.of(url).token(System.getenv("TABA_TOKEN")))) {
            client.createOrUpdateTopic(new TopicRequest().name("payments").type("queue").fifo(true));

            // The order holds within a group; the deduplication id makes a repeated publication count once.
            String[][] payments = {{"p1", "debit 10"}, {"p2", "credit 5"}, {"p3", "debit 3"}};
            for (String[] payment : payments) {
                client.publish("payments", payment[1].getBytes(StandardCharsets.UTF_8), text("customer-42", payment[0]));
            }
            PublishResponse again = client.publish("payments", "debit 10".getBytes(StandardCharsets.UTF_8), text("customer-42", "p1"));
            if (Boolean.TRUE.equals(again.getDuplicate())) {
                System.out.println("the repeated publication was recognized as a duplicate");
            }

            int received = 0;
            while (received < 3) {
                for (Message message : client.consume("payments", new ConsumeOptions().maxMessages(10).waitTime(5))) {
                    System.out.println("received " + message.getBodyText());
                    client.ack("payments", message); // the next one of the group is only delivered after this ack
                    received++;
                }
            }
        }
    }

    private static PublishOptions text(String groupId, String deduplicationId) {
        return new PublishOptions().contentType("text/plain; charset=utf-8").groupId(groupId).deduplicationId(deduplicationId);
    }
}

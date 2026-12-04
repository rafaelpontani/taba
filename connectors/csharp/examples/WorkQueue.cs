// connectors/csharp/examples/WorkQueue.cs
using System;
using System.Threading.Tasks;
using Taba;

public static class WorkQueue
{
    public static async Task Main()
    {
        var config = new TabaConfig(Environment.GetEnvironmentVariable("TABA_URL") ?? "http://localhost:8080")
        {
            Token = Environment.GetEnvironmentVariable("TABA_TOKEN"),
        };
        using var client = new TabaClient(config);

        // A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "jobs", Type = "queue", MaxDeliveries = 3 });
        foreach (string job in new[] { "job-1", "job-2", "job-3" })
        {
            await client.PublishTextAsync("jobs", job);
        }

        int done = 0;
        while (done < 3)
        {
            // Each message taken stays invisible to the other consumers for 2 s.
            var options = new ConsumeOptions { MaxMessages = 10, WaitTime = 5, VisibilityTimeout = 2 };
            foreach (Message message in await client.ConsumeAsync("jobs", options))
            {
                if (message.BodyText == "job-2" && message.DeliveryCount == 1)
                {
                    Console.WriteLine("job-2 failed, it will come back"); // no ack: back in the queue when the 2 s are over
                    continue;
                }
                Console.WriteLine($"done {message.BodyText} (delivery {message.DeliveryCount})");
                await client.AckAsync("jobs", message);
                done++;
            }
        }
    }
}

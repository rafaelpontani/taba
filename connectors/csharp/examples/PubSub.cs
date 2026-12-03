// connectors/csharp/examples/PubSub.cs
using System;
using System.Threading.Tasks;
using Taba;

public static class PubSub
{
    public static async Task Main()
    {
        var config = new TabaConfig(Environment.GetEnvironmentVariable("TABA_URL") ?? "http://localhost:8080")
        {
            Token = Environment.GetEnvironmentVariable("TABA_TOKEN"),
        };
        using var client = new TabaClient(config);

        // One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "events-billing", Type = "queue" });
        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "events-shipping", Type = "queue" });
        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "events", Type = "distributor", Prefixes = new[] { "events-" } });

        PublishResponse published = await client.PublishJsonAsync("events", new { @event = "order-created", order = 9001 });
        Console.WriteLine($"copied to {published.Matched} queues");

        foreach (string queue in new[] { "events-billing", "events-shipping" })
        {
            foreach (Message message in await client.ConsumeAsync(queue, new ConsumeOptions { WaitTime = 5 }))
            {
                Console.WriteLine($"{queue} got {message.BodyText}");
                await client.AckAsync(queue, message);
            }
        }
    }
}

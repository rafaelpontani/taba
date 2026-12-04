// connectors/csharp/examples/FirstApp.cs
using System;
using System.Threading.Tasks;
using Taba;

public static class FirstApp
{
    public static async Task Main()
    {
        var config = new TabaConfig(Environment.GetEnvironmentVariable("TABA_URL") ?? "http://localhost:8080")
        {
            Token = Environment.GetEnvironmentVariable("TABA_TOKEN"),
        };
        using var client = new TabaClient(config);

        // 1. Declare the queue: creates it, or leaves it as it is when it already exists.
        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "orders", Type = "queue" });

        // 2. Publish a JSON message.
        PublishResponse published = await client.PublishJsonAsync("orders", new { order = 9001 });
        Console.WriteLine($"published {published.Id}");

        // 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
        foreach (Message message in await client.ConsumeAsync("orders", new ConsumeOptions { WaitTime = 5 }))
        {
            Console.WriteLine($"received {message.BodyText} (delivery {message.DeliveryCount})");
            await client.AckAsync("orders", message);
            Console.WriteLine("confirmed");
        }
    }
}

// connectors/csharp/examples/Batches.cs
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Taba;

public static class Batches
{
    public static async Task Main()
    {
        var config = new TabaConfig(Environment.GetEnvironmentVariable("TABA_URL") ?? "http://localhost:8080")
        {
            Token = Environment.GetEnvironmentVariable("TABA_TOKEN"),
        };
        using var client = new TabaClient(config);

        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "readings", Type = "queue" });

        // Ten messages in one request; each item has its own result.
        var batch = Enumerable.Range(1, 10).Select(i => BatchMessage.Text($"reading-{i}")).ToList();
        IList<BatchResult> results = await client.PublishBatchAsync("readings", batch);
        Console.WriteLine($"published {results.Count(r => r.IsOk)} messages in one call");

        int confirmed = 0;
        while (confirmed < 10)
        {
            IList<Message> messages = await client.ConsumeAsync("readings", new ConsumeOptions { MaxMessages = 10, WaitTime = 5 });
            if (messages.Count == 0)
            {
                continue;
            }
            IList<BatchResult> acks = await client.AckBatchAsync("readings", messages); // one request for all of them
            confirmed += acks.Count(r => r.IsOk);
            Console.WriteLine($"confirmed {messages.Count} in one call");
        }
        Console.WriteLine($"all {confirmed} confirmed");
    }
}

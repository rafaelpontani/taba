// connectors/csharp/examples/Fifo.cs
using System;
using System.Text;
using System.Threading.Tasks;
using Taba;

public static class Fifo
{
    public static async Task Main()
    {
        var config = new TabaConfig(Environment.GetEnvironmentVariable("TABA_URL") ?? "http://localhost:8080")
        {
            Token = Environment.GetEnvironmentVariable("TABA_TOKEN"),
        };
        using var client = new TabaClient(config);

        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "payments", Type = "queue", Fifo = true });

        // The order holds within a group; the deduplication id makes a repeated publication count once.
        foreach (var (id, body) in new[] { ("p1", "debit 10"), ("p2", "credit 5"), ("p3", "debit 3") })
        {
            await client.PublishAsync("payments", Encoding.UTF8.GetBytes(body), Text("customer-42", id));
        }
        PublishResponse again = await client.PublishAsync("payments", Encoding.UTF8.GetBytes("debit 10"), Text("customer-42", "p1"));
        if (again.Duplicate == true)
        {
            Console.WriteLine("the repeated publication was recognized as a duplicate");
        }

        int received = 0;
        while (received < 3)
        {
            foreach (Message message in await client.ConsumeAsync("payments", new ConsumeOptions { MaxMessages = 10, WaitTime = 5 }))
            {
                Console.WriteLine($"received {message.BodyText}");
                await client.AckAsync("payments", message); // the next one of the group is only delivered after this ack
                received++;
            }
        }
    }

    private static PublishOptions Text(string groupId, string deduplicationId) =>
        new PublishOptions { ContentType = "text/plain; charset=utf-8", GroupId = groupId, DeduplicationId = deduplicationId };
}

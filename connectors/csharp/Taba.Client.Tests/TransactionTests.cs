using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using NUnit.Framework;

namespace Taba.Tests
{
    [TestFixture]
    public class TransactionTests
    {
        private const string Done = "{\"id\":\"t\",\"status\":\"committed\",\"results\":[{\"topic\":\"invoices\",\"id\":\"m9\"},"
            + "{\"topic\":\"events\",\"deliveries\":[{\"topic\":\"log\",\"partition\":2,\"offset\":7}]}]}";

        private ScriptedHandler _handler;
        private TabaClient _client;

        /// <summary>The renewal of a handler never wakes up; the wait between two attempts is over at once.</summary>
        private static Task Delay(TimeSpan span, CancellationToken token)
        {
            return span.TotalSeconds > 30 ? Task.Delay(Timeout.Infinite, token) : Task.FromResult(0);
        }

        [SetUp]
        public void SetUp()
        {
            _handler = new ScriptedHandler();
            _client = new TabaClient(new TabaConfig("http://taba.test:8080") { MaxAttempts = 3 }, _handler, Delay);
        }

        private static string MessageJson(string id)
        {
            return "{\"id\":\"" + id + "\",\"body\":{\"n\":1},\"contentType\":\"application/json\",\"receiptToken\":\"rt_" + id + "\"}";
        }

        private static StreamMessage Record(int partition, long offset)
        {
            return StreamParser.Messages("[{\"id\":\"r\",\"body\":1,\"contentType\":\"application/json\",\"partition\":" + partition
                + ",\"offset\":" + offset + ",\"receiptToken\":\"g" + offset + "\"}]")[0];
        }

        /// UC: UC-CNT-049
        [Test]
        public async Task a_transaction_is_one_call_with_everything_in_it()
        {
            _handler.Reply(200, Done);
            ITabaTransactionClient client = _client;
            ITabaTransaction tx = client.CreateTransaction();
            Assert.That(tx.IsEmpty, Is.True);
            tx.Ack("orders", ModelParser.ParseMessage(MessageJson("m1")))
                .Release("orders", ModelParser.ParseMessage(MessageJson("m2")))
                .DeadLetter("orders", ModelParser.ParseMessage(MessageJson("m3")))
                .PublishText("invoices", "a", new PublishOptions { GroupId = "g", DeduplicationId = "d" })
                .PublishJson("invoices", new Dictionary<string, int> { { "n", 1 } })
                .PublishRecord("events", new StreamRecord(new byte[] { 49 }) { Partition = 2 })
                .CommitOffset("clicks", "billing", Record(0, 5))
                .CommitOffset("clicks", "billing", Record(0, 3))
                .CommitOffset("clicks", "billing", Record(1, 8));
            Assert.That(_handler.Requests, Is.Empty, "nothing leaves before the commit");

            TransactionResult result = await tx.CommitAsync();

            Seen seen = _handler.Requests.Single();
            Assert.That(seen.Method + " " + seen.Path, Is.EqualTo("POST /transactions"));
            Assert.That(seen.BodyText, Is.EqualTo(
                "{\"id\":\"" + tx.Id + "\",\"settle\":["
                + "{\"topic\":\"orders\",\"id\":\"m1\",\"receiptToken\":\"rt_m1\",\"action\":\"ack\"},"
                + "{\"topic\":\"orders\",\"id\":\"m2\",\"receiptToken\":\"rt_m2\",\"action\":\"release\"},"
                + "{\"topic\":\"orders\",\"id\":\"m3\",\"receiptToken\":\"rt_m3\",\"action\":\"deadLetter\"}],\"publish\":["
                + "{\"topic\":\"invoices\",\"body\":\"YQ==\",\"bodyEncoding\":\"base64\",\"contentType\":\"text/plain; charset=utf-8\",\"groupId\":\"g\",\"deduplicationId\":\"d\"},"
                + "{\"topic\":\"invoices\",\"body\":\"" + Convert.ToBase64String(System.Text.Encoding.UTF8.GetBytes("{\"n\":1}")) + "\",\"bodyEncoding\":\"base64\"},"
                + "{\"topic\":\"events\",\"body\":\"MQ==\",\"bodyEncoding\":\"base64\",\"partition\":2}],\"offsets\":["
                + "{\"topic\":\"clicks\",\"partition\":0,\"consumerGroup\":\"billing\",\"receiptToken\":\"g5\",\"offset\":6},"
                + "{\"topic\":\"clicks\",\"partition\":1,\"consumerGroup\":\"billing\",\"receiptToken\":\"g8\",\"offset\":9}]}"));
            Assert.That(result.Status, Is.EqualTo(TransactionStatus.Committed));
            Assert.That(result.Results[0].Id, Is.EqualTo("m9"));
            Assert.That(result.Results[1].Deliveries[0].Partition, Is.EqualTo(2));
            Assert.That(result.Results[1].Deliveries[0].Offset, Is.EqualTo(7));
        }

        /// UC: UC-CNT-049
        [Test]
        public void the_id_is_a_guid_v7_of_now_and_no_two_are_the_same()
        {
            var ids = new HashSet<string>(Enumerable.Range(0, 1000).Select(_ => _client.CreateTransaction().Id));
            Assert.That(ids.Count, Is.EqualTo(1000));
            long now = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            foreach (string id in ids)
            {
                Assert.That(Regex.IsMatch(id, "^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$"), Is.True, id);
                long at = long.Parse(id.Substring(0, 8) + id.Substring(9, 4), NumberStyles.HexNumber, CultureInfo.InvariantCulture);
                Assert.That(now - at, Is.InRange(0, 60000), id);
            }
        }

        /// UC: UC-CNT-049
        [Test]
        public void a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content()
        {
            _handler
                .Reply(503, "{\"code\":\"cluster.quorum-lost\"}")
                .Fail(new HttpRequestException("reset"))
                .Fail(new IOException("reset"))
                .Reply(202, "{\"id\":\"t\",\"status\":\"committing\",\"results\":[]}");
            ITabaTransaction tx = _client.CreateTransaction().PublishText("invoices", "a");
            Assert.That(tx.Commit().Status, Is.EqualTo(TransactionStatus.Committing), "not an error");
            Assert.That(_handler.Requests.Count, Is.EqualTo(4));
            Assert.That(_handler.Requests.Select(r => r.BodyText).Distinct().Count(), Is.EqualTo(1));

            // A refusal is not sent again.
            _handler.Reply(409, "{\"code\":\"transaction.aborted\",\"message\":\"m\"}");
            TabaException error = Assert.Throws<TabaException>(() => tx.Commit());
            Assert.That(error.Code, Is.EqualTo("transaction.aborted"));
            Assert.That(_handler.Requests.Count, Is.EqualTo(5));
        }

        /// UC: UC-CNT-050
        [Test]
        public async Task a_handler_that_uses_the_transaction_acknowledges_in_it()
        {
            Func<string, string> one = id => "{\"messages\":[" + MessageJson(id) + "]}";
            _handler.Reply(200, one("m1")).Reply(200, Done);
            await _client.ConsumeAsync<Dictionary<string, int>>("orders", context =>
            {
                context.Transaction.PublishText("invoices", "a");
                return Task.FromResult(0);
            });
            Assert.That(_handler.Requests.Select(r => r.Method), Is.EqualTo(new[] { "GET", "POST" }), "no ack of its own");
            Assert.That(_handler.Last.BodyText, Does.Contain("\"receiptToken\":\"rt_m1\",\"action\":\"ack\"").And.Contain("\"topic\":\"invoices\""));

            // The message stays, and what was published goes out.
            _handler.Reply(200, one("m2")).Reply(200, Done);
            await _client.ConsumeAsync("orders", context =>
            {
                context.Transaction.PublishText("invoices", "a");
                context.Delete = false;
                return Task.FromResult(0);
            });
            Assert.That(_handler.Last.BodyText, Does.Contain("\"settle\":[]"));

            // An exception publishes nothing, and an aborted transaction is an exception of the call.
            _handler.Reply(200, one("m3"));
            Assert.ThrowsAsync<InvalidOperationException>(() => _client.ConsumeAsync("orders", context =>
            {
                context.Transaction.PublishText("invoices", "a");
                throw new InvalidOperationException("no");
            }));
            Assert.That(_handler.Requests.Count, Is.EqualTo(5));
            _handler.Reply(200, one("m4")).Reply(409, "{\"code\":\"transaction.aborted\",\"message\":\"m\"}");
            TabaException error = Assert.ThrowsAsync<TabaException>(() => _client.ConsumeAsync("orders", context =>
            {
                context.Transaction.PublishText("invoices", "a");
                return Task.FromResult(0);
            }));
            Assert.That(error.Code, Is.EqualTo("transaction.aborted"));
        }
    }
}

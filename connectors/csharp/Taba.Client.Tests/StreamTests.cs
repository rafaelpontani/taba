using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using NUnit.Framework;

namespace Taba.Tests
{
    /// <summary>The stream calls (doc 53) over the fake transport.</summary>
    [TestFixture]
    public class StreamTests
    {
        private static TabaClient Client(ScriptedHandler handler)
        {
            return new TabaClient(new TabaConfig("http://taba.test:8080"), handler, (span, token) => Task.FromResult(0));
        }

        private static int Int32At(byte[] buf, int at)
        {
            return (buf[at] << 24) | (buf[at + 1] << 16) | (buf[at + 2] << 8) | buf[at + 3];
        }

        /// UC: UC-CNT-045
        [Test]
        public void create_stream_and_publish_a_record_send_the_type_key_headers_partition_and_acks()
        {
            var handler = new ScriptedHandler()
                .Reply(201, "{\"id\":\"t1\",\"name\":\"events\",\"type\":\"stream\",\"partitions\":6}")
                .Reply(201, "{\"id\":\"r1\",\"partition\":2,\"offset\":7}")
                .Reply(200, "{\"results\":[{\"status\":201,\"partition\":0,\"offset\":0}]}");
            ITabaStreamClient client = Client(handler);
            Topic topic = client.CreateStreamAsync(new StreamRequest("events") { Partitions = 6, Ttl = 60 }).Result;
            Assert.That(topic.Type, Is.EqualTo("stream"));
            Assert.That(handler.Requests[0].BodyText, Is.EqualTo("{\"name\":\"events\",\"type\":\"stream\",\"partitions\":6,\"ttl\":60}"));

            var record = new StreamRecord(Encoding.UTF8.GetBytes("{\"a\":1}")) { GroupId = "order-1", Partition = 2 };
            record.Headers["source"] = "web";
            StreamProduced produced = client.PublishRecordAsync("events", record, StreamAcks.Leader).Result;
            Assert.That(produced.Partition, Is.EqualTo(2));
            Assert.That(produced.Offset, Is.EqualTo(7));
            Assert.That(produced.Id, Is.EqualTo("r1"));
            string query = handler.Requests[1].PathAndQuery;
            foreach (string part in new[] { "groupId=order-1", "partition=2", "acks=leader", "headers=" })
            {
                Assert.That(query, Does.Contain(part));
            }

            var text = StreamRecord.Text("hi");
            text.Headers["k"] = "v";
            text.Partition = 0;
            IList<BatchResult> results = client.PublishRecordsAsync("events", new[] { text }).Result;
            Assert.That(results[0].IsOk, Is.True);
            Assert.That(handler.Requests[2].BodyText, Does.Contain("\"headers\":{\"k\":\"v\"}"));
            Assert.That(handler.Requests[2].BodyText, Does.Contain("\"partition\":0"));
            Assert.That(handler.Requests[2].PathAndQuery, Does.Not.Contain("acks"));
        }

        /// UC: UC-CNT-046
        [Test]
        public void murmur2_the_crc_and_the_batch_match_kafka()
        {
            Assert.That(RecordBatch.Murmur2(Encoding.UTF8.GetBytes("21")), Is.EqualTo(-973932308));
            Assert.That(RecordBatch.Murmur2(Encoding.UTF8.GetBytes("foobar")), Is.EqualTo(-790332482));
            Assert.That(RecordBatch.Murmur2(Encoding.UTF8.GetBytes("a-little-bit-long-string")), Is.EqualTo(-985981536));
            Assert.That(RecordBatch.Murmur2(Encoding.UTF8.GetBytes("abc")), Is.EqualTo(479470107));
            Assert.That(RecordBatch.Crc32C(Encoding.ASCII.GetBytes("123456789"), 0, 9), Is.EqualTo(0xE3069283u));

            var withKey = new StreamRecord(Encoding.UTF8.GetBytes("{}")) { GroupId = "k" };
            var withHeader = StreamRecord.Text("hello");
            withHeader.Headers["h"] = "1";
            byte[] bytes = RecordBatch.Encode(new[] { withKey, withHeader }, 1700000000000, 7, 0, 3);
            Assert.That(Int32At(bytes, 8) + 12, Is.EqualTo(bytes.Length));
            Assert.That(bytes[16], Is.EqualTo(2));
            Assert.That(Int32At(bytes, 57), Is.EqualTo(2));
            Assert.That(Int32At(bytes, 23), Is.EqualTo(1));
            Assert.That(Int32At(bytes, 53), Is.EqualTo(3));
            Assert.That((uint)Int32At(bytes, 17), Is.EqualTo(RecordBatch.Crc32C(bytes, 21, bytes.Length - 21)));
            Assert.That(Encoding.ASCII.GetString(bytes), Does.Contain(RecordBatch.ContentTypeHeader));
        }

        /// UC: UC-CNT-046
        [Test]
        public void an_idempotent_producer_numbers_its_batches_per_partition()
        {
            var handler = new ScriptedHandler()
                .Reply(200, "{\"id\":\"t1\",\"name\":\"events\",\"type\":\"stream\",\"partitions\":4}")
                .Reply(201, "{\"producerId\":42,\"producerEpoch\":0}")
                .Reply(201, "{\"partition\":1,\"offsets\":[{\"base\":0,\"last\":1}]}")
                .Reply(201, "{\"partition\":1,\"offsets\":[{\"base\":2,\"last\":3}]}");
            TabaClient client = Client(handler);
            IdempotentProducer producer = client.CreateIdempotentProducerAsync("events").Result;
            Assert.That(producer.ProducerId, Is.EqualTo(42));
            var records = new[] { new StreamRecord(new byte[] { 1 }) { Partition = 1 }, new StreamRecord(new byte[] { 2 }) { Partition = 1 } };
            IList<StreamProduced> first = producer.SendAsync(records).Result;
            Assert.That(first[0].Offsets[0], Is.EqualTo(new KeyValuePair<long, long>(0, 1)));
            producer.SendAsync(records).Wait();
            var sequences = handler.Requests.Skip(2).Select(s => Int32At(s.Body, 53)).ToList();
            Assert.That(sequences, Is.EqualTo(new[] { 0, 2 }));
            Assert.That(handler.Requests[2].Header("Content-Type"), Does.StartWith(TabaClient.BatchMediaType));
            Assert.That(handler.Requests[2].PathAndQuery, Does.Contain("partition=1"));
            Assert.That(producer.PartitionOf(new StreamRecord(new byte[0]) { GroupId = "21" }),
                Is.EqualTo((-973932308 & 0x7fffffff) % 4));
        }

        /// UC: UC-CNT-047
        [Test]
        public void reads_commit_reset_leave_and_partitions_use_the_stream_routes()
        {
            var handler = new ScriptedHandler()
                .Reply(200, "{\"messages\":[{\"id\":\"r1\",\"body\":{\"a\":1},\"contentType\":\"application/json\",\"publishedAt\":\"t\",\"partition\":0,\"offset\":5,\"groupId\":\"k\",\"headers\":{\"h\":\"1\",\"n\":null}}],\"partition\":0,\"nextOffset\":6}")
                .Reply(200, "{\"messages\":[{\"id\":\"g1\",\"body\":1,\"contentType\":\"application/json\",\"publishedAt\":\"t\",\"partition\":3,\"offset\":0,\"headers\":{},\"receiptToken\":\"tok\"}],\"partitions\":[1,3]}")
                .Reply(204)
                .Reply(200, "{\"offsets\":{\"0\":0,\"1\":4}}")
                .Reply(204)
                .Reply(200, "{\"partitions\":[{\"partition\":0,\"primary\":\"n1\",\"replicas\":[\"n2\"],\"startOffset\":0,\"endOffset\":9,\"groups\":{\"g\":{\"committed\":4,\"lag\":5}}}]}");
            ITabaStreamClient client = Client(handler);
            StreamPage page = client.ReadPartitionAsync("events", new StreamReadOptions { Partition = 0, Offset = 5, MaxMessages = 10 }).Result;
            Assert.That(page.NextOffset, Is.EqualTo(6));
            Assert.That(page.Messages[0].Offset, Is.EqualTo(5));
            Assert.That(Encoding.UTF8.GetString(page.Messages[0].Body), Is.EqualTo("{\"a\":1}"));
            Assert.That(page.Messages[0].Headers["h"], Is.EqualTo("1"));
            Assert.That(page.Messages[0].Headers["n"], Is.Null);
            Assert.That(page.Messages[0].ReceiptToken, Is.Null);
            Assert.That(handler.Requests[0].PathAndQuery, Is.EqualTo("/topics/events/messages?partition=0&offset=5&maxMessages=10"));

            GroupPage group = client.ConsumeGroupAsync("events", new GroupReadOptions("billing", "w1") { AutoOffsetReset = "earliest" }).Result;
            Assert.That(group.Partitions, Is.EqualTo(new[] { 1, 3 }));
            client.CommitAsync("events", group.Messages[0]).Wait();
            IDictionary<int, long> moved = client.ResetOffsetsAsync("events", "billing", "earliest").Result;
            Assert.That(moved[1], Is.EqualTo(4));
            client.LeaveGroupAsync("events", "billing", "w1").Wait();
            IList<PartitionInfo> partitions = client.GetPartitionsAsync("events").Result;
            Assert.That(partitions[0].Groups["g"].Lag, Is.EqualTo(5));
            Assert.That(partitions[0].Replicas, Is.EqualTo(new[] { "n2" }));

            Assert.That(handler.Requests[1].PathAndQuery, Is.EqualTo("/topics/events/messages?consumerGroup=billing&consumerId=w1&autoOffsetReset=earliest"));
            Assert.That(handler.Requests[2].Method, Is.EqualTo("DELETE"));
            Assert.That(handler.Requests[2].PathAndQuery, Is.EqualTo("/topics/events/messages/g1?receiptToken=tok"));
            Assert.That(handler.Requests[3].BodyText, Is.EqualTo("{\"consumerGroup\":\"billing\",\"to\":\"earliest\"}"));
            Assert.That(handler.Requests[4].PathAndQuery, Is.EqualTo("/topics/events/leases/w1?consumerGroup=billing"));
            Assert.Throws<TabaException>(() => ((TabaClient)client).Commit("events", page.Messages[0]));
        }
    }
}

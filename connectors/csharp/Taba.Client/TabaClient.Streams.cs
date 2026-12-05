using System;
using System.Collections.Generic;
using System.Globalization;
using System.Net.Http;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace Taba
{
    /// <summary>
    /// Stream topics (doc 53): create a stream, publish records (one, a JSON batch, or RecordBatch v2 bytes with an
    /// idempotent producer), read a partition by offset, read as a member of a consumer group and commit, move a
    /// group and list the partitions. Nothing here changes the queue and distributor calls.
    /// </summary>
    public sealed partial class TabaClient : ITabaStreamClient
    {
        /// <summary>The media type of RecordBatch v2 bytes, in a publication and in a read.</summary>
        public const string BatchMediaType = "application/vnd.taba.batch";

        /// <summary><c>POST /topics</c> with <c>type: "stream"</c>. A stream that already exists after a <c>503</c> is read back.</summary>
        public async Task<Topic> CreateStreamAsync(StreamRequest request, CancellationToken cancellationToken = default(CancellationToken))
        {
            if (request == null)
            {
                throw new ArgumentNullException("request");
            }
            var json = new StringBuilder("{\"name\":").Append(Json.Quote(request.Name)).Append(",\"type\":\"stream\"");
            AppendNumber(json, "partitions", request.Partitions);
            AppendNumber(json, "ttl", request.Ttl);
            AppendNumber(json, "maxBytes", request.MaxBytes);
            AppendNumber(json, "maxMessageBytes", request.MaxMessageBytes);
            if (request.Tags != null && request.Tags.Count > 0)
            {
                json.Append(",\"tags\":").Append(StringMap(request.Tags));
            }
            var call = new ApiCall(HttpMethod.Post, "/topics").Json(json.Append('}').ToString());
            call.Recover.Add(new KeyValuePair<int, string>(409, "topic.already-exists"));
            ApiReply reply = await SendAsync(call, cancellationToken).ConfigureAwait(false);
            if (reply.Recovered)
            {
                return await GetTopicAsync(request.Name, cancellationToken).ConfigureAwait(false);
            }
            return ModelParser.ParseTopic(reply.Text);
        }

        /// <summary><c>PATCH /topics/{topic}</c> with <c>partitions</c>: the number only goes up.</summary>
        public async Task<Topic> AddPartitionsAsync(string topic, int partitions, CancellationToken cancellationToken = default(CancellationToken))
        {
            var call = new ApiCall(Patch, "/topics/" + Segment(topic))
                .Json("{\"partitions\":" + partitions.ToString(CultureInfo.InvariantCulture) + "}");
            ApiReply reply = await SendAsync(call, cancellationToken).ConfigureAwait(false);
            return ModelParser.ParseTopic(reply.Text);
        }

        /// <summary>The number of partitions of a stream (<c>GET /topics/{topic}</c>).</summary>
        public async Task<int> GetStreamPartitionsAsync(string topic, CancellationToken cancellationToken = default(CancellationToken))
        {
            Topic t = await GetTopicAsync(topic, cancellationToken).ConfigureAwait(false);
            long? partitions = ModelParser.Fields(t.Raw, "topic").Integer("partitions");
            if (!partitions.HasValue)
            {
                throw TabaException.Client("client.invalid-response", "the topic is not a stream");
            }
            return (int)partitions.Value;
        }

        /// <summary><c>POST /topics/{topic}/messages</c>: one record.</summary>
        public async Task<StreamProduced> PublishRecordAsync(
            string topic,
            StreamRecord record,
            StreamAcks acks = StreamAcks.Quorum,
            CancellationToken cancellationToken = default(CancellationToken))
        {
            if (record == null)
            {
                throw new ArgumentNullException("record");
            }
            var call = new ApiCall(HttpMethod.Post, "/topics/" + Segment(topic) + "/messages")
            {
                Body = record.Body,
                ContentType = record.ContentType ?? "application/json",
            };
            if (record.GroupId != null)
            {
                call.With("groupId", record.GroupId);
            }
            if (record.Headers.Count > 0)
            {
                call.With("headers", StringMap(record.Headers));
            }
            if (record.Partition.HasValue)
            {
                call.With("partition", record.Partition.Value);
            }
            WithAcks(call, acks);
            ApiReply reply = await SendAsync(call, cancellationToken).ConfigureAwait(false);
            return StreamParser.Produced(reply.Status, reply.Text);
        }

        /// <summary>
        /// <c>POST /topics/{topic}/messages/batch</c>: many records in one request; the server groups them per
        /// partition and answers each item on its own (<c>partition</c> and <c>offset</c> are in <see cref="BatchResult.Raw"/>).
        /// </summary>
        public async Task<IList<BatchResult>> PublishRecordsAsync(
            string topic,
            IList<StreamRecord> records,
            StreamAcks acks = StreamAcks.Quorum,
            CancellationToken cancellationToken = default(CancellationToken))
        {
            if (records == null)
            {
                throw new ArgumentNullException("records");
            }
            var json = new StringBuilder("{\"messages\":[");
            for (int i = 0; i < records.Count; i++)
            {
                StreamRecord record = records[i];
                if (i > 0)
                {
                    json.Append(',');
                }
                json.Append("{\"body\":\"").Append(Convert.ToBase64String(record.Body)).Append("\",\"bodyEncoding\":\"base64\"");
                AppendField(json, "contentType", record.ContentType);
                AppendField(json, "groupId", record.GroupId);
                if (record.Headers.Count > 0)
                {
                    json.Append(",\"headers\":").Append(StringMap(record.Headers));
                }
                AppendNumber(json, "partition", record.Partition);
                json.Append('}');
            }
            var call = new ApiCall(HttpMethod.Post, "/topics/" + Segment(topic) + "/messages/batch")
                .Json(json.Append("]}").ToString());
            WithAcks(call, acks);
            ApiReply reply = await SendAsync(call, cancellationToken).ConfigureAwait(false);
            return ModelParser.ParseBatchResults(reply.Text);
        }

        /// <summary>
        /// <c>POST /topics/{topic}/messages</c> with RecordBatch v2 bytes (<c>application/vnd.taba.batch</c>), the fast
        /// path: one batch, to <paramref name="partition"/> (else the partition of the first record's key). With
        /// <paramref name="idempotent"/> a failed hand-off is retried (the producer makes it safe).
        /// </summary>
        public async Task<StreamProduced> PublishBatchBytesAsync(
            string topic,
            int? partition,
            byte[] bytes,
            StreamAcks acks = StreamAcks.Quorum,
            bool idempotent = false,
            CancellationToken cancellationToken = default(CancellationToken))
        {
            var call = new ApiCall(HttpMethod.Post, "/topics/" + Segment(topic) + "/messages")
            {
                Body = bytes ?? new byte[0],
                ContentType = BatchMediaType,
                RetryGateway = idempotent,
            };
            if (partition.HasValue)
            {
                call.With("partition", partition.Value);
            }
            WithAcks(call, acks);
            ApiReply reply = await SendAsync(call, cancellationToken).ConfigureAwait(false);
            return StreamParser.Produced(reply.Status, reply.Text);
        }

        /// <summary><c>POST /topics/{topic}/producers</c>, then a producer that numbers its batches per partition (D298).</summary>
        public async Task<IdempotentProducer> CreateIdempotentProducerAsync(string topic, CancellationToken cancellationToken = default(CancellationToken))
        {
            int partitions = await GetStreamPartitionsAsync(topic, cancellationToken).ConfigureAwait(false);
            ApiReply reply = await SendAsync(new ApiCall(HttpMethod.Post, "/topics/" + Segment(topic) + "/producers"), cancellationToken)
                .ConfigureAwait(false);
            JsonFields f = ModelParser.Fields(reply.Text, "producer");
            long id;
            if (!long.TryParse(f.Raw("producerId"), NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out id))
            {
                throw TabaException.Client("client.invalid-response", "no producerId");
            }
            short epoch;
            short.TryParse(f.Raw("producerEpoch") ?? "0", NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out epoch);
            return new IdempotentProducer(this, topic, id, epoch, partitions);
        }

        /// <summary>A plain read of one partition: it moves nothing.</summary>
        public async Task<StreamPage> ReadPartitionAsync(string topic, StreamReadOptions options, CancellationToken cancellationToken = default(CancellationToken))
        {
            options = options ?? new StreamReadOptions();
            var call = new ApiCall(HttpMethod.Get, "/topics/" + Segment(topic) + "/messages");
            if (options.Partition.HasValue)
            {
                call.With("partition", options.Partition.Value);
            }
            if (options.Offset.HasValue)
            {
                call.With("offset", options.Offset.Value);
            }
            else if (options.From != null)
            {
                call.With("from", options.From);
            }
            if (options.MaxMessages.HasValue)
            {
                call.With("maxMessages", options.MaxMessages.Value);
            }
            if (options.WaitTime.HasValue)
            {
                call.With("waitTime", options.WaitTime.Value);
            }
            call.Timeout = TimeSpan.FromSeconds(options.WaitTime ?? 0) + LongPollSlack;
            ApiReply reply = await SendAsync(call, cancellationToken).ConfigureAwait(false);
            JsonFields f = ModelParser.Fields(reply.Text, "read");
            return new StreamPage
            {
                Messages = StreamParser.Messages(f.Raw("messages")),
                Partition = (int)(f.Integer("partition") ?? 0),
                NextOffset = f.Integer("nextOffset") ?? 0,
                Raw = reply.Text,
            };
        }

        /// <summary>A read as a member of a consumer group: the member's partitions, from the group's position.</summary>
        public async Task<GroupPage> ConsumeGroupAsync(string topic, GroupReadOptions options, CancellationToken cancellationToken = default(CancellationToken))
        {
            if (options == null)
            {
                throw new ArgumentNullException("options");
            }
            var call = new ApiCall(HttpMethod.Get, "/topics/" + Segment(topic) + "/messages")
                .With("consumerGroup", options.ConsumerGroup)
                .With("consumerId", options.ConsumerId);
            if (options.AutoOffsetReset != null)
            {
                call.With("autoOffsetReset", options.AutoOffsetReset);
            }
            if (options.AutoCommit)
            {
                call.With("autoCommit", true);
            }
            if (options.MaxMessages.HasValue)
            {
                call.With("maxMessages", options.MaxMessages.Value);
            }
            if (options.WaitTime.HasValue)
            {
                call.With("waitTime", options.WaitTime.Value);
            }
            call.Timeout = TimeSpan.FromSeconds(options.WaitTime ?? 0) + LongPollSlack;
            ApiReply reply = await SendAsync(call, cancellationToken).ConfigureAwait(false);
            JsonFields f = ModelParser.Fields(reply.Text, "read");
            var partitions = new List<int>();
            foreach (string item in StreamParser.Items(f.Raw("partitions")))
            {
                int p;
                if (int.TryParse(item, NumberStyles.None, CultureInfo.InvariantCulture, out p))
                {
                    partitions.Add(p);
                }
            }
            return new GroupPage
            {
                Messages = StreamParser.Messages(f.Raw("messages")),
                Partitions = partitions,
                Raw = reply.Text,
            };
        }

        /// <summary>
        /// Commits the record and every one before it in its partition (the ack route of a queue, D309). A lease that
        /// ended answers <c>409 message.stale-receipt</c>.
        /// </summary>
        public Task CommitAsync(string topic, StreamMessage message, CancellationToken cancellationToken = default(CancellationToken))
        {
            if (message == null)
            {
                throw new ArgumentNullException("message");
            }
            if (message.ReceiptToken == null)
            {
                throw TabaException.Client("client.invalid-argument", "the record was not read by a consumer group");
            }
            return AckAsync(topic, message.Id, message.ReceiptToken, cancellationToken);
        }

        /// <summary>
        /// <c>PUT /topics/{topic}/offsets</c> (<c>manage</c>): moves a group to <paramref name="to"/> (<c>earliest</c>,
        /// <c>latest</c> or an RFC 3339 instant), also backwards, and ends its leases. Answers the new offset of each partition.
        /// </summary>
        public Task<IDictionary<int, long>> ResetOffsetsAsync(string topic, string consumerGroup, string to, CancellationToken cancellationToken = default(CancellationToken))
        {
            return ResetAsync(topic, consumerGroup, ",\"to\":" + Json.Quote(to), cancellationToken);
        }

        /// <summary><c>PUT /topics/{topic}/offsets</c> with an offset per partition.</summary>
        public Task<IDictionary<int, long>> ResetOffsetsAsync(string topic, string consumerGroup, IDictionary<int, long> offsets, CancellationToken cancellationToken = default(CancellationToken))
        {
            if (offsets == null)
            {
                throw new ArgumentNullException("offsets");
            }
            var json = new StringBuilder(",\"offsets\":{");
            bool first = true;
            foreach (var pair in offsets)
            {
                if (!first)
                {
                    json.Append(',');
                }
                first = false;
                json.Append('"').Append(pair.Key.ToString(CultureInfo.InvariantCulture)).Append("\":")
                    .Append(pair.Value.ToString(CultureInfo.InvariantCulture));
            }
            return ResetAsync(topic, consumerGroup, json.Append('}').ToString(), cancellationToken);
        }

        private async Task<IDictionary<int, long>> ResetAsync(string topic, string consumerGroup, string target, CancellationToken cancellationToken)
        {
            var call = new ApiCall(HttpMethod.Put, "/topics/" + Segment(topic) + "/offsets")
                .Json("{\"consumerGroup\":" + Json.Quote(consumerGroup) + target + "}");
            ApiReply reply = await SendAsync(call, cancellationToken).ConfigureAwait(false);
            JsonFields f = ModelParser.Fields(reply.Text, "offsets");
            var result = new SortedDictionary<int, long>();
            try
            {
                foreach (var pair in Json.ObjectFields(f.Raw("offsets") ?? "{}"))
                {
                    int p;
                    long o;
                    if (int.TryParse(pair.Key, NumberStyles.None, CultureInfo.InvariantCulture, out p)
                        && long.TryParse(pair.Value, NumberStyles.None, CultureInfo.InvariantCulture, out o))
                    {
                        result[p] = o;
                    }
                }
            }
            catch (JsonException e)
            {
                throw TabaException.Client("client.invalid-response", "offsets: " + e.Message);
            }
            return result;
        }

        /// <summary><c>DELETE /topics/{topic}/leases/{consumerId}</c>: the member leaves its group at once.</summary>
        public async Task LeaveGroupAsync(string topic, string consumerGroup, string consumerId, CancellationToken cancellationToken = default(CancellationToken))
        {
            var call = new ApiCall(HttpMethod.Delete, "/topics/" + Segment(topic) + "/leases/" + Segment(consumerId))
                .With("consumerGroup", consumerGroup);
            await SendAsync(call, cancellationToken).ConfigureAwait(false);
        }

        /// <summary><c>GET /topics/{topic}/partitions</c>.</summary>
        public async Task<IList<PartitionInfo>> GetPartitionsAsync(string topic, CancellationToken cancellationToken = default(CancellationToken))
        {
            ApiReply reply = await SendAsync(new ApiCall(HttpMethod.Get, "/topics/" + Segment(topic) + "/partitions"), cancellationToken)
                .ConfigureAwait(false);
            return StreamParser.Partitions(reply.Text);
        }

        public Topic CreateStream(StreamRequest request)
        {
            return Wait(CreateStreamAsync(request));
        }

        public StreamProduced PublishRecord(string topic, StreamRecord record, StreamAcks acks = StreamAcks.Quorum)
        {
            return Wait(PublishRecordAsync(topic, record, acks));
        }

        public IList<BatchResult> PublishRecords(string topic, IList<StreamRecord> records, StreamAcks acks = StreamAcks.Quorum)
        {
            return Wait(PublishRecordsAsync(topic, records, acks));
        }

        public StreamPage ReadPartition(string topic, StreamReadOptions options)
        {
            return Wait(ReadPartitionAsync(topic, options));
        }

        public GroupPage ConsumeGroup(string topic, GroupReadOptions options)
        {
            return Wait(ConsumeGroupAsync(topic, options));
        }

        public void Commit(string topic, StreamMessage message)
        {
            Wait(CommitAsync(topic, message));
        }

        public IList<PartitionInfo> GetPartitions(string topic)
        {
            return Wait(GetPartitionsAsync(topic));
        }

        private static void WithAcks(ApiCall call, StreamAcks acks)
        {
            if (acks == StreamAcks.Leader)
            {
                call.With("acks", "leader");
            }
            else if (acks == StreamAcks.None)
            {
                call.With("acks", "none");
            }
        }

        private static void AppendNumber(StringBuilder json, string name, long? value)
        {
            if (value.HasValue)
            {
                json.Append(",\"").Append(name).Append("\":").Append(value.Value.ToString(CultureInfo.InvariantCulture));
            }
        }

        private static string StringMap(IDictionary<string, string> map)
        {
            var json = new StringBuilder("{");
            bool first = true;
            foreach (var pair in map)
            {
                if (!first)
                {
                    json.Append(',');
                }
                first = false;
                json.Append(Json.Quote(pair.Key)).Append(':').Append(Json.Quote(pair.Value ?? string.Empty));
            }
            return json.Append('}').ToString();
        }
    }

    /// <summary>
    /// A producer whose batches a stream writes once even when they are sent again (D298). It numbers the records of
    /// each partition from 0 and keeps the sequences, so one instance is not shared between threads.
    /// </summary>
    public sealed class IdempotentProducer
    {
        private readonly TabaClient _client;
        private readonly string _topic;
        private readonly short _epoch;
        private readonly int _partitions;
        private readonly Dictionary<int, int> _sequences = new Dictionary<int, int>();
        private int _next;

        internal IdempotentProducer(TabaClient client, string topic, long id, short epoch, int partitions)
        {
            _client = client;
            _topic = topic;
            ProducerId = id;
            _epoch = epoch;
            _partitions = Math.Max(1, partitions);
        }

        public long ProducerId { get; private set; }

        /// <summary>The partition a record goes to: its own, else the one of its key (murmur2), else the next in turn.</summary>
        public int PartitionOf(StreamRecord record)
        {
            if (record.Partition.HasValue)
            {
                return record.Partition.Value;
            }
            if (record.GroupId != null)
            {
                return RecordBatch.PartitionOf(Utf8.Encoding.GetBytes(record.GroupId), _partitions);
            }
            int p = _next % _partitions;
            _next = (_next + 1) & int.MaxValue;
            return p;
        }

        /// <summary>
        /// Publishes the records with the quorum, one batch per partition, in the order of each partition's first
        /// record. The sequence only moves when the batch was written, so a failed send can be repeated.
        /// </summary>
        public async Task<IList<StreamProduced>> SendAsync(IList<StreamRecord> records, CancellationToken cancellationToken = default(CancellationToken))
        {
            if (records == null)
            {
                throw new ArgumentNullException("records");
            }
            var order = new List<int>();
            var byPartition = new Dictionary<int, List<StreamRecord>>();
            foreach (StreamRecord record in records)
            {
                int p = PartitionOf(record);
                List<StreamRecord> list;
                if (!byPartition.TryGetValue(p, out list))
                {
                    list = new List<StreamRecord>();
                    byPartition[p] = list;
                    order.Add(p);
                }
                list.Add(record);
            }
            long now = (long)(DateTime.UtcNow - new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc)).TotalMilliseconds;
            var result = new List<StreamProduced>();
            foreach (int p in order)
            {
                List<StreamRecord> batch = byPartition[p];
                int sequence;
                _sequences.TryGetValue(p, out sequence);
                byte[] bytes = RecordBatch.Encode(batch, now, ProducerId, _epoch, sequence);
                StreamProduced produced = await _client
                    .PublishBatchBytesAsync(_topic, p, bytes, StreamAcks.Quorum, true, cancellationToken)
                    .ConfigureAwait(false);
                _sequences[p] = unchecked(sequence + batch.Count);
                result.Add(produced);
            }
            return result;
        }
    }

    /// <summary>Kafka's RecordBatch v2 (no compression) and the murmur2 partitioner, as the server reads them.</summary>
    public static class RecordBatch
    {
        /// <summary>The record header that keeps a content type other than JSON.</summary>
        public const string ContentTypeHeader = "taba.content-type";

        private const int HeaderLength = 61;

        private static readonly uint[] CrcTable = BuildCrcTable();

        /// <summary>
        /// One batch with base offset 0 and leader epoch -1 (the server sets both). The key is the <c>GroupId</c>, the
        /// value the body; a content type other than JSON goes in <c>taba.content-type</c>. <paramref name="producerId"/>
        /// -1 is no producer.
        /// </summary>
        public static byte[] Encode(IList<StreamRecord> records, long timestamp, long producerId = -1, short producerEpoch = -1, int baseSequence = -1)
        {
            if (records == null)
            {
                throw new ArgumentNullException("records");
            }
            var outBytes = new List<byte>(new byte[HeaderLength]);
            var record = new List<byte>();
            for (int i = 0; i < records.Count; i++)
            {
                StreamRecord r = records[i];
                record.Clear();
                record.Add(0);
                WriteVarlong(record, 0);
                WriteVarint(record, i);
                WriteBytes(record, r.GroupId == null ? null : Utf8.Encoding.GetBytes(r.GroupId));
                WriteBytes(record, r.Body);
                string contentType = r.ContentType != null && r.ContentType != "application/json" ? r.ContentType : null;
                WriteVarint(record, r.Headers.Count + (contentType != null ? 1 : 0));
                foreach (var pair in r.Headers)
                {
                    WriteBytes(record, Utf8.Encoding.GetBytes(pair.Key));
                    WriteBytes(record, Utf8.Encoding.GetBytes(pair.Value ?? string.Empty));
                }
                if (contentType != null)
                {
                    WriteBytes(record, Utf8.Encoding.GetBytes(ContentTypeHeader));
                    WriteBytes(record, Utf8.Encoding.GetBytes(contentType));
                }
                WriteVarint(outBytes, record.Count);
                outBytes.AddRange(record);
            }
            byte[] buf = outBytes.ToArray();
            PutInt32(buf, 8, buf.Length - 12);
            PutInt32(buf, 12, -1);
            buf[16] = 2;
            PutInt32(buf, 23, Math.Max(records.Count - 1, 0));
            PutInt64(buf, 27, timestamp);
            PutInt64(buf, 35, timestamp);
            PutInt64(buf, 43, producerId);
            buf[51] = (byte)(producerEpoch >> 8);
            buf[52] = (byte)producerEpoch;
            PutInt32(buf, 53, baseSequence);
            PutInt32(buf, 57, records.Count);
            PutInt32(buf, 17, unchecked((int)Crc32C(buf, 21, buf.Length - 21)));
            return buf;
        }

        /// <summary>CRC-32C (Castagnoli) of <paramref name="count"/> bytes from <paramref name="offset"/>.</summary>
        public static uint Crc32C(byte[] data, int offset, int count)
        {
            uint crc = 0xFFFFFFFF;
            for (int i = offset; i < offset + count; i++)
            {
                crc = CrcTable[(crc ^ data[i]) & 0xFF] ^ (crc >> 8);
            }
            return ~crc;
        }

        /// <summary>Kafka's <c>Utils.murmur2</c>, the hash of the Java client's default partitioner (D288).</summary>
        public static int Murmur2(byte[] data)
        {
            const uint Seed = 0x9747b28c;
            const uint M = 0x5bd1e995;
            const int R = 24;
            int length = data.Length;
            uint h = Seed ^ (uint)length;
            int whole = length / 4 * 4;
            unchecked
            {
                for (int i = 0; i < whole; i += 4)
                {
                    uint k = (uint)(data[i] | (data[i + 1] << 8) | (data[i + 2] << 16) | (data[i + 3] << 24));
                    k *= M;
                    k ^= k >> R;
                    k *= M;
                    h *= M;
                    h ^= k;
                }
                int tail = length - whole;
                if (tail >= 3)
                {
                    h ^= (uint)data[whole + 2] << 16;
                }
                if (tail >= 2)
                {
                    h ^= (uint)data[whole + 1] << 8;
                }
                if (tail >= 1)
                {
                    h ^= data[whole];
                    h *= M;
                }
                h ^= h >> 13;
                h *= M;
                h ^= h >> 15;
                return (int)h;
            }
        }

        /// <summary>The partition of a key: <c>murmur2(key) &amp; 0x7fffffff % partitions</c>, as the server computes it.</summary>
        public static int PartitionOf(byte[] key, int partitions)
        {
            return (Murmur2(key) & 0x7fffffff) % Math.Max(1, partitions);
        }

        private static uint[] BuildCrcTable()
        {
            var table = new uint[256];
            for (uint i = 0; i < 256; i++)
            {
                uint crc = i;
                for (int bit = 0; bit < 8; bit++)
                {
                    crc = (crc & 1) != 0 ? (crc >> 1) ^ 0x82F63B78 : crc >> 1;
                }
                table[i] = crc;
            }
            return table;
        }

        private static void WriteUnsigned(List<byte> outBytes, ulong value)
        {
            while (value >= 0x80)
            {
                outBytes.Add((byte)(value | 0x80));
                value >>= 7;
            }
            outBytes.Add((byte)value);
        }

        private static void WriteVarint(List<byte> outBytes, int value)
        {
            WriteUnsigned(outBytes, (uint)((value << 1) ^ (value >> 31)));
        }

        private static void WriteVarlong(List<byte> outBytes, long value)
        {
            WriteUnsigned(outBytes, (ulong)((value << 1) ^ (value >> 63)));
        }

        private static void WriteBytes(List<byte> outBytes, byte[] bytes)
        {
            if (bytes == null)
            {
                WriteVarint(outBytes, -1);
                return;
            }
            WriteVarint(outBytes, bytes.Length);
            outBytes.AddRange(bytes);
        }

        private static void PutInt32(byte[] buf, int at, int value)
        {
            buf[at] = (byte)(value >> 24);
            buf[at + 1] = (byte)(value >> 16);
            buf[at + 2] = (byte)(value >> 8);
            buf[at + 3] = (byte)value;
        }

        private static void PutInt64(byte[] buf, int at, long value)
        {
            PutInt32(buf, at, (int)(value >> 32));
            PutInt32(buf, at + 4, (int)value);
        }
    }

    /// <summary>Reads the stream answers.</summary>
    internal static class StreamParser
    {
        public static List<string> Items(string raw)
        {
            try
            {
                return Json.ArrayItems(raw ?? "[]");
            }
            catch (JsonException e)
            {
                throw TabaException.Client("client.invalid-response", "list: " + e.Message);
            }
        }

        public static StreamProduced Produced(int status, string raw)
        {
            JsonFields f = ModelParser.Fields(raw, "publication");
            var offsets = new List<KeyValuePair<long, long>>();
            foreach (string item in Items(f.Raw("offsets")))
            {
                JsonFields o = ModelParser.Fields(item, "offsets");
                offsets.Add(new KeyValuePair<long, long>(o.Integer("base") ?? 0, o.Integer("last") ?? 0));
            }
            return new StreamProduced
            {
                Status = status,
                Partition = (int)(f.Integer("partition") ?? 0),
                Id = f.String("id"),
                Offset = f.Integer("offset"),
                Offsets = offsets,
                Duplicate = f.Boolean("duplicate") ?? false,
                Raw = raw,
            };
        }

        public static IList<StreamMessage> Messages(string raw)
        {
            var result = new List<StreamMessage>();
            foreach (string item in Items(raw))
            {
                Message message = ModelParser.ParseMessage(item);
                JsonFields f = ModelParser.Fields(item, "record");
                var headers = new Dictionary<string, string>();
                try
                {
                    foreach (var pair in Json.ObjectFields(f.Raw("headers") ?? "{}"))
                    {
                        headers[pair.Key] = pair.Value == "null" ? null : Json.DecodeString(pair.Value);
                    }
                }
                catch (JsonException e)
                {
                    throw TabaException.Client("client.invalid-response", "headers: " + e.Message);
                }
                result.Add(new StreamMessage
                {
                    Id = message.Id,
                    Body = message.Body,
                    ContentType = message.ContentType,
                    Partition = (int)(f.Integer("partition") ?? 0),
                    Offset = f.Integer("offset") ?? 0,
                    GroupId = message.GroupId,
                    Headers = headers,
                    PublishedAt = message.PublishedAt,
                    ReceiptToken = f.String("receiptToken"),
                    Raw = item,
                });
            }
            return result;
        }

        public static IList<PartitionInfo> Partitions(string raw)
        {
            JsonFields f = ModelParser.Fields(raw, "partitions");
            var result = new List<PartitionInfo>();
            foreach (string item in Items(f.Raw("partitions")))
            {
                JsonFields p = ModelParser.Fields(item, "partition");
                var replicas = new List<string>();
                foreach (string r in Items(p.Raw("replicas")))
                {
                    replicas.Add(Json.DecodeString(r));
                }
                var groups = new SortedDictionary<string, GroupLag>(StringComparer.Ordinal);
                foreach (var pair in Json.ObjectFields(p.Raw("groups") ?? "{}"))
                {
                    JsonFields g = ModelParser.Fields(pair.Value, "group");
                    groups[pair.Key] = new GroupLag { Committed = g.Integer("committed") ?? 0, Lag = g.Integer("lag") ?? 0 };
                }
                result.Add(new PartitionInfo
                {
                    Partition = (int)(p.Integer("partition") ?? 0),
                    Primary = p.String("primary"),
                    Replicas = replicas,
                    StartOffset = p.Integer("startOffset"),
                    EndOffset = p.Integer("endOffset"),
                    Groups = groups,
                });
            }
            return result;
        }
    }
}

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Net.Http;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace Taba
{
    public sealed partial class TabaClient : ITabaTransactionClient
    {
        /// <summary>A transaction to put together in memory and commit (doc 55).</summary>
        public ITabaTransaction CreateTransaction()
        {
            return new TabaTransaction(this);
        }

        /// <summary><c>GET /transactions/{id}</c>: what became of a transaction this token sent.</summary>
        public async Task<TransactionResult> GetTransactionAsync(string id, CancellationToken cancellationToken = default(CancellationToken))
        {
            var call = new ApiCall(HttpMethod.Get, "/transactions/" + Segment(id));
            ApiReply reply = await SendAsync(call, cancellationToken).ConfigureAwait(false);
            return ParseTransaction(reply.Text);
        }

        /// <summary>The same content with the same <c>id</c> is applied once, so also a lost answer is sent again.</summary>
        private async Task<TransactionResult> CommitTransactionAsync(string json, CancellationToken cancellationToken)
        {
            int max = Math.Max(1, _config.MaxAttempts);
            for (int attempt = 1; ; attempt++)
            {
                var call = new ApiCall(HttpMethod.Post, "/transactions") { RetryGateway = true }.Json(json);
                try
                {
                    ApiReply reply = await SendAsync(call, cancellationToken).ConfigureAwait(false);
                    return ParseTransaction(reply.Text);
                }
                catch (TabaException e) when (attempt < max && (e.Code == "client.network" || e.Code == "client.timeout"))
                {
                }
                await _transport.Delay(TimeSpan.FromSeconds(1 << Math.Min(attempt - 1, 6)), cancellationToken).ConfigureAwait(false);
            }
        }

        private static TransactionResult ParseTransaction(string raw)
        {
            JsonFields f = ModelParser.Fields(raw, "transaction");
            string status = f.String("status");
            return new TransactionResult
            {
                Id = f.String("id"),
                Status = status == "committed" ? TransactionStatus.Committed
                    : status == "aborted" ? TransactionStatus.Aborted
                    : TransactionStatus.Committing,
                Results = TransactionItems(f.Raw("results")),
                Raw = raw,
            };
        }

        private static IList<TransactionItem> TransactionItems(string raw)
        {
            var items = new List<TransactionItem>();
            foreach (string item in StreamParser.Items(raw))
            {
                JsonFields f = ModelParser.Fields(item, "results");
                items.Add(new TransactionItem
                {
                    Topic = f.String("topic"),
                    Id = f.String("id"),
                    Duplicate = f.Boolean("duplicate"),
                    Partition = (int?)f.Integer("partition"),
                    Offset = f.Integer("offset"),
                    Deliveries = TransactionItems(f.Raw("deliveries")),
                });
            }
            return items;
        }

        private static void AppendMessage(StringBuilder json, BatchMessage message)
        {
            json.Append("\"body\":\"").Append(Convert.ToBase64String(message.Body)).Append("\",\"bodyEncoding\":\"base64\"");
            AppendField(json, "contentType", message.ContentType);
            AppendField(json, "groupId", message.GroupId);
            AppendField(json, "deduplicationId", message.DeduplicationId);
            json.Append('}');
        }

        private static void AppendRecord(StringBuilder json, StreamRecord record)
        {
            json.Append("\"body\":\"").Append(Convert.ToBase64String(record.Body)).Append("\",\"bodyEncoding\":\"base64\"");
            AppendField(json, "contentType", record.ContentType);
            AppendField(json, "groupId", record.GroupId);
            if (record.Headers.Count > 0)
            {
                json.Append(",\"headers\":").Append(StringMap(record.Headers));
            }
            AppendNumber(json, "partition", record.Partition);
            json.Append('}');
        }

        private sealed class TabaTransaction : ITabaTransaction
        {
            private readonly TabaClient _client;
            private readonly List<string> _settle = new List<string>();
            private readonly List<string> _publish = new List<string>();
            private readonly List<Position> _offsets = new List<Position>();

            public TabaTransaction(TabaClient client)
            {
                _client = client;
                Id = NewId();
            }

            public string Id { get; private set; }

            public bool IsEmpty
            {
                get { return _settle.Count == 0 && _publish.Count == 0 && _offsets.Count == 0; }
            }

            public ITabaTransaction Ack(string topic, Message message)
            {
                return Settle(topic, message, "ack");
            }

            public ITabaTransaction Release(string topic, Message message)
            {
                return Settle(topic, message, "release");
            }

            public ITabaTransaction DeadLetter(string topic, Message message)
            {
                return Settle(topic, message, "deadLetter");
            }

            private ITabaTransaction Settle(string topic, Message message, string action)
            {
                Required(message, "message");
                _settle.Add(Item(topic).Append("\"id\":").Append(Json.Quote(message.Id))
                    .Append(",\"receiptToken\":").Append(Json.Quote(message.ReceiptToken))
                    .Append(",\"action\":\"").Append(action).Append("\"}").ToString());
                return this;
            }

            public ITabaTransaction Publish(string topic, BatchMessage message)
            {
                Required(message, "message");
                StringBuilder json = Item(topic);
                AppendMessage(json, message);
                _publish.Add(json.ToString());
                return this;
            }

            public ITabaTransaction PublishJson<T>(string topic, T value, PublishOptions options = null)
            {
                if (value == null)
                {
                    throw new ArgumentNullException("value");
                }
                string json = (_client._config.JsonSerializer ?? DefaultSerializer).Serialize(value);
                return Publish(topic, With(new BatchMessage(Utf8.Encoding.GetBytes(json)), options));
            }

            public ITabaTransaction PublishText(string topic, string text, PublishOptions options = null)
            {
                return Publish(topic, With(BatchMessage.Text(text), options));
            }

            private static BatchMessage With(BatchMessage message, PublishOptions options)
            {
                if (options != null)
                {
                    message.ContentType = options.ContentType ?? message.ContentType;
                    message.GroupId = options.GroupId;
                    message.DeduplicationId = options.DeduplicationId;
                }
                return message;
            }

            public ITabaTransaction PublishRecord(string topic, StreamRecord record)
            {
                Required(record, "record");
                StringBuilder json = Item(topic);
                AppendRecord(json, record);
                _publish.Add(json.ToString());
                return this;
            }

            public ITabaTransaction CommitOffset(string topic, string consumerGroup, StreamMessage record)
            {
                Required(record, "record");
                Position known = _offsets.Find(p => p.Topic == topic && p.Group == consumerGroup && p.Partition == record.Partition);
                if (known == null)
                {
                    known = new Position { Topic = topic, Group = consumerGroup, Partition = record.Partition };
                    _offsets.Add(known);
                }
                if (record.Offset + 1 > known.Offset)
                {
                    known.Offset = record.Offset + 1;
                    known.Receipt = record.ReceiptToken ?? string.Empty;
                }
                return this;
            }

            public Task<TransactionResult> CommitAsync(CancellationToken cancellationToken = default(CancellationToken))
            {
                var offsets = new List<string>();
                foreach (Position p in _offsets)
                {
                    offsets.Add(Item(p.Topic).Append("\"partition\":").Append(p.Partition.ToString(CultureInfo.InvariantCulture))
                        .Append(",\"consumerGroup\":").Append(Json.Quote(p.Group))
                        .Append(",\"receiptToken\":").Append(Json.Quote(p.Receipt))
                        .Append(",\"offset\":").Append(p.Offset.ToString(CultureInfo.InvariantCulture)).Append('}').ToString());
                }
                string json = "{\"id\":\"" + Id + "\",\"settle\":[" + string.Join(",", _settle.ToArray())
                    + "],\"publish\":[" + string.Join(",", _publish.ToArray())
                    + "],\"offsets\":[" + string.Join(",", offsets.ToArray()) + "]}";
                return _client.CommitTransactionAsync(json, cancellationToken);
            }

            public TransactionResult Commit()
            {
                return Wait(CommitAsync());
            }

            private static StringBuilder Item(string topic)
            {
                Required(topic, "topic");
                return new StringBuilder("{\"topic\":").Append(Json.Quote(topic)).Append(',');
            }

            private static void Required(object value, string name)
            {
                if (value == null)
                {
                    throw new ArgumentNullException(name);
                }
            }

            /// <summary>A GUID v7: the instant, and the random bits of a <see cref="Guid.NewGuid"/>.</summary>
            private static string NewId()
            {
                long ms = (long)(DateTime.UtcNow - new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc)).TotalMilliseconds;
                string time = ms.ToString("x12", CultureInfo.InvariantCulture);
                string random = Guid.NewGuid().ToString("N");
                // The digit 16 of a random GUID already is its variant.
                return time.Substring(0, 8) + "-" + time.Substring(8) + "-7" + random.Substring(0, 3)
                    + "-" + random.Substring(16, 4) + "-" + random.Substring(20);
            }

            private sealed class Position
            {
                public string Topic;
                public string Group;
                public int Partition;
                public long Offset;
                public string Receipt;
            }
        }
    }
}

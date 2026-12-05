using System;
using System.Collections.Generic;

namespace Taba
{
    /// <summary>How long a publication to a stream waits (D299).</summary>
    public enum StreamAcks
    {
        /// <summary><c>write.quorum</c> owners have the batch (the server default).</summary>
        Quorum,

        /// <summary>The primary wrote it.</summary>
        Leader,

        /// <summary>The answer comes before writing; no offsets.</summary>
        None,
    }

    /// <summary><c>POST /topics</c> with <c>type: "stream"</c> (doc 53): only what was filled in is sent.</summary>
    public sealed class StreamRequest
    {
        public StreamRequest(string name)
        {
            if (name == null)
            {
                throw new ArgumentNullException("name");
            }
            Name = name;
        }

        public string Name { get; private set; }

        /// <summary>1 to 1000; <c>null</c> is the server's <c>stream.partitions.default</c> (1). Only grows.</summary>
        public int? Partitions { get; set; }

        /// <summary>Seconds a record is kept.</summary>
        public long? Ttl { get; set; }

        /// <summary>The size kept per partition.</summary>
        public long? MaxBytes { get; set; }

        public long? MaxMessageBytes { get; set; }

        public IDictionary<string, string> Tags { get; set; }
    }

    /// <summary>
    /// A record to publish to a stream: the body, its key (<see cref="GroupId"/>, which chooses the partition), its
    /// headers and, optionally, the partition.
    /// </summary>
    public sealed class StreamRecord
    {
        public StreamRecord(byte[] body)
        {
            if (body == null)
            {
                throw new ArgumentNullException("body");
            }
            Body = body;
            Headers = new Dictionary<string, string>();
        }

        /// <summary>A text (<c>text/plain; charset=utf-8</c>).</summary>
        public static StreamRecord Text(string text)
        {
            return new StreamRecord(Utf8.Encoding.GetBytes(text)) { ContentType = "text/plain; charset=utf-8" };
        }

        public byte[] Body { get; private set; }

        /// <summary>What the bytes are (default <c>application/json</c>).</summary>
        public string ContentType { get; set; }

        /// <summary>The key: records of one key keep their order inside their partition.</summary>
        public string GroupId { get; set; }

        /// <summary>The record headers (names starting with <c>taba.</c> are reserved).</summary>
        public IDictionary<string, string> Headers { get; private set; }

        /// <summary>Overrides the partition of the key.</summary>
        public int? Partition { get; set; }
    }

    /// <summary>The answer of a publication to a stream.</summary>
    public sealed class StreamProduced
    {
        internal StreamProduced()
        {
        }

        /// <summary><c>201</c> written, <c>200</c> a batch an idempotent producer had already sent, <c>202</c> with <see cref="StreamAcks.None"/>.</summary>
        public int Status { get; internal set; }

        public int Partition { get; internal set; }

        /// <summary>One record of the JSON API: its id.</summary>
        public string Id { get; internal set; }

        /// <summary>One record of the JSON API: its offset.</summary>
        public long? Offset { get; internal set; }

        /// <summary>RecordBatch bytes: the first and last offset of each batch.</summary>
        public IList<KeyValuePair<long, long>> Offsets { get; internal set; }

        public bool Duplicate { get; internal set; }

        public string Raw { get; internal set; }
    }

    /// <summary>A record as a read of a stream delivers it.</summary>
    public sealed class StreamMessage
    {
        internal StreamMessage()
        {
        }

        public string Id { get; internal set; }

        public byte[] Body { get; internal set; }

        public string ContentType { get; internal set; }

        public int Partition { get; internal set; }

        public long Offset { get; internal set; }

        public string GroupId { get; internal set; }

        /// <summary>The record headers; a header with no value is <c>null</c>.</summary>
        public IDictionary<string, string> Headers { get; internal set; }

        public string PublishedAt { get; internal set; }

        /// <summary>Only when read by a consumer group: commits this record and every one before it in its partition.</summary>
        public string ReceiptToken { get; internal set; }

        public string Raw { get; internal set; }
    }

    /// <summary>A plain read of one partition (<c>GET /topics/{topic}/messages?partition=&amp;offset=</c>): it moves nothing.</summary>
    public sealed class StreamReadOptions
    {
        /// <summary>Required when the stream has more than one partition.</summary>
        public int? Partition { get; set; }

        /// <summary>The first offset to read; or use <see cref="From"/>.</summary>
        public long? Offset { get; set; }

        /// <summary><c>earliest</c>, <c>latest</c> (the server default) or an RFC 3339 instant.</summary>
        public string From { get; set; }

        public int? MaxMessages { get; set; }

        public int? WaitTime { get; set; }
    }

    /// <summary>One page of a plain read.</summary>
    public sealed class StreamPage
    {
        internal StreamPage()
        {
        }

        public IList<StreamMessage> Messages { get; internal set; }

        public int Partition { get; internal set; }

        /// <summary>Where the next read of this partition starts.</summary>
        public long NextOffset { get; internal set; }

        public string Raw { get; internal set; }
    }

    /// <summary>A read as a member of a consumer group (<c>consumerGroup</c> and <c>consumerId</c>).</summary>
    public sealed class GroupReadOptions
    {
        public GroupReadOptions(string consumerGroup, string consumerId)
        {
            if (consumerGroup == null)
            {
                throw new ArgumentNullException("consumerGroup");
            }
            if (consumerId == null)
            {
                throw new ArgumentNullException("consumerId");
            }
            ConsumerGroup = consumerGroup;
            ConsumerId = consumerId;
        }

        public string ConsumerGroup { get; private set; }

        public string ConsumerId { get; private set; }

        /// <summary>Where a group with no committed offset starts: <c>earliest</c> or <c>latest</c> (the server default).</summary>
        public string AutoOffsetReset { get; set; }

        /// <summary>Commits what each read delivered.</summary>
        public bool AutoCommit { get; set; }

        public int? MaxMessages { get; set; }

        public int? WaitTime { get; set; }
    }

    /// <summary>One page of a group read: the records and the partitions this member holds now.</summary>
    public sealed class GroupPage
    {
        internal GroupPage()
        {
        }

        public IList<StreamMessage> Messages { get; internal set; }

        public IList<int> Partitions { get; internal set; }

        public string Raw { get; internal set; }
    }

    /// <summary>A consumer group's position in one partition.</summary>
    public sealed class GroupLag
    {
        internal GroupLag()
        {
        }

        public long Committed { get; internal set; }

        public long Lag { get; internal set; }
    }

    /// <summary>A partition of <c>GET /topics/{topic}/partitions</c>.</summary>
    public sealed class PartitionInfo
    {
        internal PartitionInfo()
        {
        }

        public int Partition { get; internal set; }

        public string Primary { get; internal set; }

        public IList<string> Replicas { get; internal set; }

        public long? StartOffset { get; internal set; }

        public long? EndOffset { get; internal set; }

        /// <summary>Per consumer group: its committed offset and its lag.</summary>
        public IDictionary<string, GroupLag> Groups { get; internal set; }
    }
}

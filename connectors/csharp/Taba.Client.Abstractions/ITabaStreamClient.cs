using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;

namespace Taba
{
    /// <summary>
    /// The calls of a stream topic (doc 53): create, publish records, read a partition by offset, read as a member of a
    /// consumer group and commit, move a group and list the partitions. A separate interface, so whoever implements
    /// <see cref="ITabaClient"/> (a mock in tests) is not broken by it.
    /// </summary>
    public interface ITabaStreamClient
    {
        /// <summary><c>POST /topics</c> with <c>type: "stream"</c>.</summary>
        Task<Topic> CreateStreamAsync(StreamRequest request, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary><c>PATCH /topics/{topic}</c> with <c>partitions</c>: the number only goes up.</summary>
        Task<Topic> AddPartitionsAsync(string topic, int partitions, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary><c>POST /topics/{topic}/messages</c>: one record, with its key, headers and partition.</summary>
        Task<StreamProduced> PublishRecordAsync(string topic, StreamRecord record, StreamAcks acks = StreamAcks.Quorum, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary><c>POST /topics/{topic}/messages/batch</c>: many records; each item is answered on its own.</summary>
        Task<IList<BatchResult>> PublishRecordsAsync(string topic, IList<StreamRecord> records, StreamAcks acks = StreamAcks.Quorum, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary><c>POST /topics/{topic}/messages</c> with RecordBatch v2 bytes (<c>application/vnd.taba.batch</c>).</summary>
        Task<StreamProduced> PublishBatchBytesAsync(string topic, int? partition, byte[] bytes, StreamAcks acks = StreamAcks.Quorum, bool idempotent = false, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary>A plain read of one partition: it moves nothing.</summary>
        Task<StreamPage> ReadPartitionAsync(string topic, StreamReadOptions options, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary>A read as a member of a consumer group.</summary>
        Task<GroupPage> ConsumeGroupAsync(string topic, GroupReadOptions options, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary>Commits the record and every one before it in its partition (D309).</summary>
        Task CommitAsync(string topic, StreamMessage message, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary><c>PUT /topics/{topic}/offsets</c>: <c>earliest</c>, <c>latest</c> or an RFC 3339 instant.</summary>
        Task<IDictionary<int, long>> ResetOffsetsAsync(string topic, string consumerGroup, string to, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary><c>PUT /topics/{topic}/offsets</c> with an offset per partition.</summary>
        Task<IDictionary<int, long>> ResetOffsetsAsync(string topic, string consumerGroup, IDictionary<int, long> offsets, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary><c>DELETE /topics/{topic}/leases/{consumerId}</c>: the member leaves its group at once.</summary>
        Task LeaveGroupAsync(string topic, string consumerGroup, string consumerId, CancellationToken cancellationToken = default(CancellationToken));

        /// <summary><c>GET /topics/{topic}/partitions</c>.</summary>
        Task<IList<PartitionInfo>> GetPartitionsAsync(string topic, CancellationToken cancellationToken = default(CancellationToken));
    }
}

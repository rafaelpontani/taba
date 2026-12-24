using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;

namespace Taba
{
    /// <summary>
    /// Transactions (doc 55): messages to acknowledge and messages to publish that take effect all or none, in one call.
    /// A separate interface, so whoever implements <see cref="ITabaClient"/> (a mock in tests) is not broken by it.
    /// </summary>
    public interface ITabaTransactionClient
    {
        /// <summary>A transaction to put together in memory and commit; nothing reaches the server before the commit.</summary>
        ITabaTransaction CreateTransaction();

        /// <summary><c>GET /transactions/{id}</c>: what became of a transaction this token sent.</summary>
        Task<TransactionResult> GetTransactionAsync(string id, CancellationToken cancellationToken = default(CancellationToken));
    }

    /// <summary>
    /// A transaction being put together. It is born with its <see cref="Id"/>, so a commit that got no answer is sent
    /// again, by the connector or by the caller, and is applied once. It is not safe for concurrent use.
    /// </summary>
    public interface ITabaTransaction
    {
        /// <summary>GUID v7. The server remembers what became of it for <c>transactions.retention</c> (1 h).</summary>
        string Id { get; }

        /// <summary>Nothing was added to it.</summary>
        bool IsEmpty { get; }

        /// <summary>The message leaves the queue.</summary>
        ITabaTransaction Ack(string topic, Message message);

        /// <summary>The message goes back to the queue, ready at once.</summary>
        ITabaTransaction Release(string topic, Message message);

        /// <summary>The message goes to the queue's dead-letter. Not on a FIFO queue.</summary>
        ITabaTransaction DeadLetter(string topic, Message message);

        /// <summary>Publishes on a queue, a FIFO queue or a distributor.</summary>
        ITabaTransaction Publish(string topic, BatchMessage message);

        /// <summary>
        /// Serializes <paramref name="value"/> to JSON now (what changes in it later does not change the message). Of the
        /// options, <c>GroupId</c> and <c>DeduplicationId</c> count.
        /// </summary>
        ITabaTransaction PublishJson<T>(string topic, T value, PublishOptions options = null);

        /// <summary>Publishes a text (<c>text/plain; charset=utf-8</c>).</summary>
        ITabaTransaction PublishText(string topic, string text, PublishOptions options = null);

        /// <summary>Publishes a record on a stream.</summary>
        ITabaTransaction PublishRecord(string topic, StreamRecord record);

        /// <summary>
        /// Moves <paramref name="consumerGroup"/> past <paramref name="record"/>, which it read, in the partition of the
        /// record. Of several records of one partition, the furthest counts.
        /// </summary>
        ITabaTransaction CommitOffset(string topic, string consumerGroup, StreamMessage record);

        /// <summary>
        /// <c>POST /transactions</c>. A <c>503</c>, a <c>502</c>, a <c>504</c> and a failure of the network are retried
        /// with the same <see cref="Id"/>, and calling it again after an exception is safe while the server remembers it.
        /// <c>409 transaction.aborted</c> says that nothing was applied: a message was no longer this consumer's.
        /// </summary>
        Task<TransactionResult> CommitAsync(CancellationToken cancellationToken = default(CancellationToken));

        /// <summary>The synchronous form of <see cref="CommitAsync"/>.</summary>
        TransactionResult Commit();
    }

    public enum TransactionStatus
    {
        /// <summary>Committed and applied.</summary>
        Committed,

        /// <summary>Committed, and still being applied by the server, which goes on by itself. Not an error.</summary>
        Committing,

        /// <summary>Nothing of it was applied. Only <see cref="ITabaTransactionClient.GetTransactionAsync"/> answers it: a commit throws.</summary>
        Aborted,
    }

    public sealed class TransactionResult
    {
        internal TransactionResult()
        {
        }

        public string Id { get; internal set; }

        public TransactionStatus Status { get; internal set; }

        /// <summary>One per publication, in the order they were added.</summary>
        public IList<TransactionItem> Results { get; internal set; }

        /// <summary>The JSON of the response, as the server returned it.</summary>
        public string Raw { get; internal set; }
    }

    /// <summary>Where a publication of a transaction went.</summary>
    public sealed class TransactionItem
    {
        internal TransactionItem()
        {
        }

        public string Topic { get; internal set; }

        /// <summary>The message id (queues; on a FIFO queue or a stream, once it was applied).</summary>
        public string Id { get; internal set; }

        /// <summary>FIFO queue only.</summary>
        public bool? Duplicate { get; internal set; }

        /// <summary>Stream only.</summary>
        public int? Partition { get; internal set; }

        /// <summary>Stream only, once it was applied.</summary>
        public long? Offset { get; internal set; }

        /// <summary>Distributor only: one per queue and stream the message reached.</summary>
        public IList<TransactionItem> Deliveries { get; internal set; }
    }
}

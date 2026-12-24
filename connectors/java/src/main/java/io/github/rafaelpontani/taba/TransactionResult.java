package io.github.rafaelpontani.taba;

import java.util.List;

/** What became of a {@link Transaction}. */
public final class TransactionResult {
    public enum Status {
        /** Committed and applied. */
        COMMITTED,
        /** Committed, and still being applied by the server, which goes on by itself. Not an error. */
        COMMITTING,
        /** Nothing of it was applied. Only {@link TabaClient#getTransaction(String)} answers it: a commit throws. */
        ABORTED
    }

    /** Where a publication of the transaction went. */
    public static final class Item {
        private final String topic;
        private final String id;
        private final Boolean duplicate;
        private final Integer partition;
        private final Long offset;
        private final List<Item> deliveries;

        Item(String topic, String id, Boolean duplicate, Integer partition, Long offset, List<Item> deliveries) {
            this.topic = topic;
            this.id = id;
            this.duplicate = duplicate;
            this.partition = partition;
            this.offset = offset;
            this.deliveries = deliveries;
        }

        public String getTopic() {
            return topic;
        }

        /** The message id (queues; on a FIFO queue or a stream, once it was applied), or null. */
        public String getId() {
            return id;
        }

        /** FIFO queue only. */
        public Boolean getDuplicate() {
            return duplicate;
        }

        /** Stream only. */
        public Integer getPartition() {
            return partition;
        }

        /** Stream only, once it was applied. */
        public Long getOffset() {
            return offset;
        }

        /** Distributor only: one per queue and stream the message reached. */
        public List<Item> getDeliveries() {
            return deliveries;
        }
    }

    private final String id;
    private final Status status;
    private final List<Item> results;
    private final String raw;

    TransactionResult(String id, Status status, List<Item> results, String raw) {
        this.id = id;
        this.status = status;
        this.results = results;
        this.raw = raw;
    }

    public String getId() {
        return id;
    }

    public Status getStatus() {
        return status;
    }

    /** One per publication, in the order they were added. */
    public List<Item> getResults() {
        return results;
    }

    /** The JSON of the response, as the server returned it. */
    public String getRaw() {
        return raw;
    }
}

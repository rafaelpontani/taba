<?php

namespace Taba;

/**
 * A transaction being put together (doc 55): messages to acknowledge and messages to publish that take effect all or
 * none, in one call. It lives only in memory until `commit()`: a process that stops before it left nothing behind. It
 * is born with its id, so a commit that got no answer is sent again, by the connector or by the caller, and is
 * applied once.
 */
class Transaction
{
    private $send;
    private $id;
    private $settle = array();
    private $publish = array();

    /** @internal Use `Client::transaction()`. */
    public function __construct($send)
    {
        $this->send = $send;
        $this->id = self::newId((int) floor(microtime(true) * 1000));
    }

    /** GUID v7. The server remembers what became of it for `transactions.retention` (1 h). */
    public function id()
    {
        return $this->id;
    }

    /** Nothing was added to it. */
    public function isEmpty()
    {
        return !$this->settle && !$this->publish;
    }

    /** The message leaves the queue. */
    public function ack($topic, Message $message)
    {
        return $this->settle($topic, $message, 'ack');
    }

    /** The message goes back to the queue, ready at once. */
    public function release($topic, Message $message)
    {
        return $this->settle($topic, $message, 'release');
    }

    /** The message goes to the queue's dead-letter. Not on a FIFO queue. */
    public function deadLetter($topic, Message $message)
    {
        return $this->settle($topic, $message, 'deadLetter');
    }

    private function settle($topic, Message $message, $action)
    {
        $this->settle[] = array(
            'topic' => $topic,
            'id' => $message->id,
            'receiptToken' => $message->receiptToken,
            'action' => $action,
        );
        return $this;
    }

    /** Publishes on a queue, a FIFO queue or a distributor. The bytes travel in base64, so any body fits. */
    public function publish($topic, BatchMessage $message)
    {
        $this->publish[] = array('topic' => $topic) + Calls::messageItem($message);
        return $this;
    }

    /** Serializes the value now (`json_encode`): what changes in it later does not change the message. */
    public function publishJson($topic, $value)
    {
        if ($value === null) {
            throw TabaException::client('client.invalid-request', 'value is required');
        }
        $json = json_encode($value, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
        if ($json === false) {
            throw TabaException::client('client.invalid-request', 'cannot serialize the value: ' . Calls::jsonMessage());
        }
        return $this->publishRawJson($topic, $json);
    }

    /** Publishes a JSON text the application already built, without serializing. */
    public function publishRawJson($topic, $json)
    {
        return $this->publish($topic, new BatchMessage($json, array('contentType' => 'application/json')));
    }

    /** Publishes a text (`text/plain; charset=utf-8`). */
    public function publishText($topic, $text)
    {
        return $this->publish($topic, new BatchMessage($text, array('contentType' => 'text/plain; charset=utf-8')));
    }

    /**
     * `POST /transactions`. A 503, a 502, a 504 and a failure of the network are repeated with the same id, and calling
     * it again after an exception is safe while the server remembers it. `409 transaction.aborted` says that nothing
     * was applied: a message was no longer this consumer's.
     *
     * @return TransactionResult
     */
    public function commit($cancel = null)
    {
        return call_user_func($this->send, Calls::commitTransaction($this->id, $this->settle, $this->publish), $cancel);
    }

    /** A GUID v7: the instant, and random bits (`random_bytes` only exists from PHP 7.0). */
    private static function newId($milliseconds)
    {
        $random = function_exists('random_bytes') ? random_bytes(10) : openssl_random_pseudo_bytes(10);
        $random[0] = chr(0x70 | ord($random[0]) & 0x0f);
        $random[2] = chr(0x80 | ord($random[2]) & 0x3f);
        $hex = sprintf('%012x', $milliseconds) . bin2hex($random);
        return substr($hex, 0, 8) . '-' . substr($hex, 8, 4) . '-' . substr($hex, 12, 4) . '-'
            . substr($hex, 16, 4) . '-' . substr($hex, 20);
    }
}

/** What became of a transaction. */
class TransactionResult
{
    /** Committed and applied. */
    const COMMITTED = 'committed';
    /** Committed, and still being applied by the server, which goes on by itself. Not an error. */
    const COMMITTING = 'committing';
    /** Nothing of it was applied. Only `getTransaction` answers it: a commit throws. */
    const ABORTED = 'aborted';

    public $id;
    public $status;
    /** @var TransactionItem[] One per publication, in the order they were added. */
    public $results = array();
    public $raw;
}

/** Where a publication of a transaction went. */
class TransactionItem
{
    public $topic;
    /** The message id (queues; on a FIFO queue or a stream, once it was applied). */
    public $id;
    /** FIFO queue only. */
    public $duplicate;
    /** Stream only. */
    public $partition;
    /** Stream only, once it was applied. */
    public $offset;
    /** @var TransactionItem[] Distributor only: one per queue and stream the message reached. */
    public $deliveries = array();
}

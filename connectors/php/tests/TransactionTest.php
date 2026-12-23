<?php

namespace Taba\Tests;

use Taba\BatchMessage;
use Taba\Message;
use Taba\MessageContext;
use Taba\NetworkFailure;
use Taba\TransactionResult;

class TransactionTest extends ClientTestCase
{
    const DONE = '{"id":"t","status":"committed","results":[{"topic":"invoices","id":"m9"},{"topic":"events","deliveries":[{"topic":"log","partition":2,"offset":7}]}]}';
    const ABORTED = '{"code":"transaction.aborted","message":"m"}';

    private static function message($id)
    {
        $message = new Message();
        $message->id = $id;
        $message->receiptToken = 'rt-' . $id;
        return $message;
    }

    private static function poll($id)
    {
        return reply(200, array('messages' => array(messageJson($id, array('n' => 1)))));
    }

    private function sent($request)
    {
        return json_decode($this->http->requests[$request]->body, true);
    }

    /// UC: UC-CNT-049
    public function testATransactionIsOneCallWithEverythingInIt()
    {
        $this->http->reply(reply(200, self::DONE));
        $tx = $this->client->transaction();
        $this->assertSame(true, $tx->isEmpty());
        $tx->ack('orders', self::message('m1'))
            ->release('orders', self::message('m2'))
            ->deadLetter('orders', self::message('m3'))
            ->publish('invoices', new BatchMessage("\x00\xff", array('groupId' => 'g', 'deduplicationId' => 'd')))
            ->publishText('invoices', 'a')
            ->publishJson('events', array('n' => 1));
        $this->assertSame(0, count($this->http->requests));
        $result = $tx->commit();

        $this->assertSame(1, count($this->http->requests));
        $this->assertSame('POST', $this->http->last()->method);
        $this->assertSame('/transactions', $this->http->last()->path);
        $settle = function ($id, $action) {
            return array('topic' => 'orders', 'id' => $id, 'receiptToken' => 'rt-' . $id, 'action' => $action);
        };
        $this->assertSame(array(
            'id' => $tx->id(),
            'settle' => array($settle('m1', 'ack'), $settle('m2', 'release'), $settle('m3', 'deadLetter')),
            'publish' => array(
                array('topic' => 'invoices', 'body' => 'AP8=', 'bodyEncoding' => 'base64', 'groupId' => 'g', 'deduplicationId' => 'd'),
                array('topic' => 'invoices', 'body' => 'YQ==', 'bodyEncoding' => 'base64', 'contentType' => 'text/plain; charset=utf-8'),
                array('topic' => 'events', 'body' => 'eyJuIjoxfQ==', 'bodyEncoding' => 'base64', 'contentType' => 'application/json'),
            ),
        ), $this->sent(0));
        $this->assertSame(TransactionResult::COMMITTED, $result->status);
        $this->assertSame('m9', $result->results[0]->id);
        $this->assertSame(2, $result->results[1]->deliveries[0]->partition);
        $this->assertSame(7, $result->results[1]->deliveries[0]->offset);
    }

    /// UC: UC-CNT-049
    public function testTheIdIsAGuidV7OfNowAndNoTwoAreTheSame()
    {
        $seen = array();
        for ($i = 0; $i < 1000; $i++) {
            $id = $this->client->transaction()->id();
            $this->assertSame(1, preg_match('/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/', $id));
            $age = microtime(true) * 1000 - hexdec(substr($id, 0, 8) . substr($id, 9, 4));
            $this->assertSame(true, $age >= 0 && $age < 60000);
            $seen[$id] = true;
        }
        $this->assertSame(1000, count($seen));
    }

    /// UC: UC-CNT-049
    public function testACommitWithNoAnswerIsSentAgainWithTheSameIdAndContent()
    {
        $this->http->reply(
            reply(503, '{"code":"cluster.quorum-lost"}'),
            new NetworkFailure('reset'),
            new NetworkFailure('timed out', false, true),
            reply(202, '{"id":"t","status":"committing","results":[]}')
        );
        $tx = $this->client->transaction()->publishText('invoices', 'a');
        $this->assertSame(TransactionResult::COMMITTING, $tx->commit()->status);
        $this->assertSame(4, count($this->http->requests));
        foreach ($this->http->requests as $request) {
            $this->assertSame($this->http->requests[0]->body, $request->body);
        }

        // A refusal is not sent again.
        $this->http->reply(reply(409, self::ABORTED));
        $this->assertError('transaction.aborted', function () use ($tx) {
            $tx->commit();
        });
        $this->assertSame(5, count($this->http->requests));

        $this->http->reply(reply(200, '{"id":"t","status":"aborted","results":[]}'));
        $this->assertSame(TransactionResult::ABORTED, $this->client->getTransaction($tx->id())->status);
        $this->assertSame('/transactions/' . $tx->id(), $this->http->last()->path);
    }

    /// UC: UC-CNT-050
    public function testAHandlerThatUsesTheTransactionAcknowledgesInIt()
    {
        $this->http->reply(self::poll('m1'), reply(200, self::DONE));
        $publish = function (MessageContext $context) {
            $context->transaction()->publishText('invoices', 'a');
        };
        $this->client->consumeWith('orders', $publish);
        $this->assertSame(2, count($this->http->requests));
        $sent = $this->sent(1);
        $this->assertSame('rt-m1', $sent['settle'][0]['receiptToken']);
        $this->assertSame('invoices', $sent['publish'][0]['topic']);

        // The message stays, and what was published goes out.
        $this->http->reply(self::poll('m2'), reply(200, self::DONE));
        $this->client->consumeWith('orders', function (MessageContext $context) use ($publish) {
            $publish($context);
            $context->delete = false;
        });
        $sent = $this->sent(3);
        $this->assertSame(array(), $sent['settle']);

        // An exception publishes nothing, and an aborted transaction is an exception of the call.
        $this->http->reply(self::poll('m3'));
        $thrown = null;
        try {
            $this->client->consumeWith('orders', function (MessageContext $context) use ($publish) {
                $publish($context);
                throw new \RuntimeException('no');
            });
        } catch (\RuntimeException $e) {
            $thrown = $e->getMessage();
        }
        $this->assertSame('no', $thrown);
        $this->assertSame(5, count($this->http->requests));
        $this->http->reply(self::poll('m4'), reply(409, self::ABORTED));
        $client = $this->client;
        $this->assertError('transaction.aborted', function () use ($client, $publish) {
            $client->consumeWith('orders', $publish);
        });
    }
}

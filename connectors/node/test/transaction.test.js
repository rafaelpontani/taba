'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { blockingSleep, withClient, json, messageJson } = require('./helpers');

const DONE = {
  id: 't',
  status: 'committed',
  results: [
    { topic: 'invoices', id: 'm9' },
    { topic: 'events', deliveries: [{ topic: 'log', partition: 2, offset: 7 }] },
  ],
};

const message = (id) => ({ id, receiptToken: `rt-${id}` });

/// UC: UC-CNT-049
test('a transaction is one call with everything in it', () =>
  withClient({}, async (client, server) => {
    server.reply(json(200, DONE));
    const tx = client.transaction();
    assert.equal(tx.isEmpty, true);
    tx.ack('orders', message('m1'))
      .release('orders', message('m2'))
      .deadLetter('orders', message('m3'))
      .publishText('invoices', 'a', { groupId: 'g', deduplicationId: 'd' })
      .publishJson('events', { n: 1 })
      .publish('bytes', Buffer.from([0, 255]), { contentType: 'application/octet-stream' });
    assert.equal(server.requests.length, 0, 'nothing leaves before the commit');
    const result = await tx.commit();

    assert.equal(server.requests.length, 1);
    assert.equal(`${server.requests[0].method} ${server.requests[0].url}`, 'POST /transactions');
    assert.deepEqual(JSON.parse(server.requests[0].bodyText), {
      id: tx.id,
      settle: [
        { topic: 'orders', id: 'm1', receiptToken: 'rt-m1', action: 'ack' },
        { topic: 'orders', id: 'm2', receiptToken: 'rt-m2', action: 'release' },
        { topic: 'orders', id: 'm3', receiptToken: 'rt-m3', action: 'deadLetter' },
      ],
      publish: [
        {
          topic: 'invoices', body: 'YQ==', bodyEncoding: 'base64', contentType: 'text/plain; charset=utf-8', groupId: 'g', deduplicationId: 'd',
        },
        { topic: 'events', body: Buffer.from('{"n":1}').toString('base64'), bodyEncoding: 'base64', contentType: 'application/json' },
        { topic: 'bytes', body: 'AP8=', bodyEncoding: 'base64', contentType: 'application/octet-stream' },
      ],
    });
    assert.equal(result.status, 'committed');
    assert.equal(result.results[0].id, 'm9');
    assert.equal(result.results[1].deliveries[0].partition, 2);
    assert.equal(result.results[1].deliveries[0].offset, 7);
  }));

/// UC: UC-CNT-049
test('the id of a transaction is a guid v7 of now and no two are the same', () =>
  withClient({}, async (client) => {
    const ids = new Set(Array.from({ length: 1000 }, () => client.transaction().id));
    assert.equal(ids.size, 1000);
    for (const id of ids) {
      assert.match(id, /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
      const at = parseInt(id.slice(0, 8) + id.slice(9, 13), 16);
      assert.ok(Date.now() - at >= 0 && Date.now() - at < 60000, id);
    }
  }));

/// UC: UC-CNT-049
test('a commit with no answer is sent again with the same id and content', () =>
  withClient({ maxAttempts: 3 }, async (client, server) => {
    server.reply(
      json(503, { code: 'cluster.quorum-lost' }),
      { destroy: true },
      { destroy: true },
      json(202, { id: 't', status: 'committing', results: [] }),
    );
    const tx = client.transaction().publishText('invoices', 'a');
    assert.equal((await tx.commit()).status, 'committing', 'not an error');
    assert.equal(server.requests.length, 4);
    assert.equal(new Set(server.requests.map((r) => r.bodyText)).size, 1);

    // A refusal is not sent again.
    server.reply(json(409, { code: 'transaction.aborted', message: 'm' }));
    await assert.rejects(tx.commit(), { code: 'transaction.aborted' });
    assert.equal(server.requests.length, 5);

    server.reply(json(200, { id: 't', status: 'aborted', results: [] }));
    assert.equal((await client.getTransaction(tx.id)).status, 'aborted');
    assert.equal(server.requests[5].url, `/transactions/${tx.id}`);
  }));

/// UC: UC-CNT-050
test('a handler that uses the transaction acknowledges in it', () =>
  withClient({}, async (client, server) => {
    client._transport.sleep = blockingSleep;
    const poll = (id) => json(200, { messages: [messageJson(id, { n: 1 })] });
    server.reply(poll('m1'), json(200, DONE));
    await client.consumeJson('orders', undefined, async (context) => {
      context.transaction.publishJson('invoices', context.body);
    });
    assert.deepEqual(server.requests.map((r) => r.method), ['GET', 'POST'], 'no ack of its own');
    let sent = JSON.parse(server.requests[1].bodyText);
    assert.equal(sent.settle[0].receiptToken, 'rt-m1');
    assert.equal(sent.publish[0].topic, 'invoices');

    // The message stays, and what was published goes out.
    server.reply(poll('m2'), json(200, DONE));
    await client.consumeWith('orders', undefined, async (context) => {
      context.transaction.publishText('invoices', 'a');
      context.delete = false;
    });
    sent = JSON.parse(server.requests[3].bodyText);
    assert.deepEqual(sent.settle, []);

    // An error publishes nothing, and an aborted transaction is an error of the call.
    server.reply(poll('m3'));
    await assert.rejects(client.consumeWith('orders', undefined, async (context) => {
      context.transaction.publishText('invoices', 'a');
      throw new Error('no');
    }), /no/);
    assert.equal(server.requests.length, 5);
    server.reply(poll('m4'), json(409, { code: 'transaction.aborted', message: 'm' }));
    await assert.rejects(client.consumeWith('orders', undefined, async (context) => {
      context.transaction.publishText('invoices', 'a');
    }), { code: 'transaction.aborted' });
  }));

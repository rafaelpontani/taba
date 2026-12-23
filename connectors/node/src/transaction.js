'use strict';

const crypto = require('node:crypto');
const { TabaError } = require('./errors');

/** A GUID v7: the instant, and random bits. */
function newId() {
  const bytes = crypto.randomBytes(16);
  bytes.writeUIntBE(Date.now(), 0, 6);
  bytes[6] = 0x70 | (bytes[6] & 0x0f);
  bytes[8] = 0x80 | (bytes[8] & 0x3f);
  const hex = bytes.toString('hex');
  return [hex.slice(0, 8), hex.slice(8, 12), hex.slice(12, 16), hex.slice(16, 20), hex.slice(20)].join('-');
}

/** The bytes of a message to publish, in base64, with what was given besides them. */
function publishItem(m) {
  const item = {
    body: Buffer.from(m.body === undefined || m.body === null ? '' : m.body).toString('base64'),
    bodyEncoding: 'base64',
  };
  if (m.contentType !== undefined) item.contentType = m.contentType;
  if (m.groupId !== undefined) item.groupId = m.groupId;
  if (m.deduplicationId !== undefined) item.deduplicationId = m.deduplicationId;
  return item;
}

/**
 * A transaction being put together (doc 55): messages to acknowledge and messages to publish that take effect all or
 * none, in one call. It lives only in memory until `commit`: a process that stops before it left nothing behind. It is
 * born with its `id`, so a commit that got no answer is sent again, by the connector or by the caller, and is applied
 * once.
 */
class Transaction {
  /** @param {(json: string, signal?: AbortSignal) => Promise<object>} commit
   *  @param {{stringify: (value: unknown) => string}} serializer */
  constructor(commit, serializer) {
    this._commit = commit;
    this._serializer = serializer;
    this._settle = [];
    this._publish = [];
    /** GUID v7. The server remembers what became of it for `transactions.retention` (1 h). */
    this.id = newId();
  }

  /** Nothing was added to it. */
  get isEmpty() {
    return this._settle.length === 0 && this._publish.length === 0;
  }

  /** The message leaves the queue. */
  ack(topic, message) {
    return this._add(topic, message, 'ack');
  }

  /** The message goes back to the queue, ready at once. */
  release(topic, message) {
    return this._add(topic, message, 'release');
  }

  /** The message goes to the queue's dead-letter. Not on a FIFO queue. */
  deadLetter(topic, message) {
    return this._add(topic, message, 'deadLetter');
  }

  _add(topic, message, action) {
    this._settle.push({ topic, id: message.id, receiptToken: message.receiptToken, action });
    return this;
  }

  /** Publishes bytes (a `Buffer`, `Uint8Array` or string). Options: `contentType`, `groupId`, `deduplicationId`. */
  publish(topic, body, options) {
    this._publish.push(Object.assign({ topic }, publishItem(Object.assign({}, options, { body }))));
    return this;
  }

  /** Serializes the value now: what changes in it later does not change the message. */
  publishJson(topic, value, options) {
    if (value === undefined || value === null) {
      throw TabaError.client('client.invalid-request', 'value is required');
    }
    let text;
    try {
      text = this._serializer.stringify(value);
    } catch (e) {
      throw TabaError.client('client.invalid-request', `cannot serialize the value: ${e.message}`, e);
    }
    return this.publish(topic, text, Object.assign({}, options, { contentType: 'application/json' }));
  }

  /** Publishes a text (`text/plain; charset=utf-8`). */
  publishText(topic, text, options) {
    return this.publish(topic, text, Object.assign({}, options, { contentType: 'text/plain; charset=utf-8' }));
  }

  /**
   * `POST /transactions`. A 503, a 502, a 504 and a failure of the network are repeated with the same `id`, and calling
   * it again after an error is safe while the server remembers it. Resolves to `{ id, status, results, raw }`, `status`
   * being `'committed'` or `'committing'` (decided, still being applied by the server: not an error).
   * `409 transaction.aborted` says that nothing was applied: a message was no longer this consumer's.
   */
  commit({ signal } = {}) {
    return this._commit(JSON.stringify({ id: this.id, settle: this._settle, publish: this._publish }), signal);
  }
}

module.exports = { Transaction, publishItem };

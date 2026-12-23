require 'json'
require 'securerandom'
require 'taba/calls'
require 'taba/error'
require 'taba/options'

module Taba
  # A transaction being put together (doc 55): messages to acknowledge and messages to publish that take effect all or
  # none, in one call. It lives only in memory until +commit+: a process that stops before it left nothing behind. It
  # is born with its +id+, so a commit that got no answer is sent again, by the connector or by the caller, and is
  # applied once. It is not safe for concurrent use.
  class Transaction
    # GUID v7. The server remembers what became of it for +transactions.retention+ (1 h).
    attr_reader :id

    # :nodoc: use Taba::Client#transaction
    def initialize(send)
      @send = send
      @id = Transaction.new_id((Time.now.to_f * 1000).floor)
      @settle = []
      @publish = []
    end

    # Nothing was added to it.
    def empty?
      @settle.empty? && @publish.empty?
    end

    # The message leaves the queue.
    def ack(topic, message)
      settle(topic, message, 'ack')
    end

    # The message goes back to the queue, ready at once.
    def release(topic, message)
      settle(topic, message, 'release')
    end

    # The message goes to the queue's dead-letter. Not on a FIFO queue.
    def dead_letter(topic, message)
      settle(topic, message, 'deadLetter')
    end

    # Publishes on a queue, a FIFO queue or a distributor. Options: content_type, group_id, deduplication_id. The bytes
    # travel in base64, so any body fits.
    def publish(topic, body, **options)
      @publish << { 'topic' => topic }.merge(Calls.message_item(BatchMessage.new(body, options)))
      self
    end

    # Serializes the value now (with +JSON+): what changes in it later does not change the message. The options are a
    # trailing hash, as in Taba::Client#publish_json.
    def publish_json(topic, value, options = {})
      raise Error.client('client.invalid-request', 'value is required') if value.nil?
      begin
        text = ::JSON.generate(value, quirks_mode: true)
      rescue ::JSON::GeneratorError, EncodingError => e
        raise Error.client('client.invalid-request', "cannot serialize the value: #{e.message}")
      end
      publish(topic, text, **options.merge(content_type: 'application/json'))
    end

    # Publishes a text (+text/plain; charset=utf-8+).
    def publish_text(topic, text, **options)
      publish(topic, text.to_s, **options.merge(content_type: 'text/plain; charset=utf-8'))
    end

    # +POST /transactions+. A 503, a 502, a 504 and a failure of the network are repeated with the same id, and calling
    # it again after an exception is safe while the server remembers it. +409 transaction.aborted+ says that nothing
    # was applied: a message was no longer this consumer's. Returns a TransactionResult.
    def commit(cancel: nil)
      @send.call(Calls.commit_transaction(@id, @settle, @publish), cancel)
    end

    # :nodoc: a GUID v7: the instant, and random bits
    def self.new_id(milliseconds)
      random = SecureRandom.random_bytes(10).bytes.to_a
      random[0] = 0x70 | random[0] & 0x0f
      random[2] = 0x80 | random[2] & 0x3f
      hex = format('%012x', milliseconds) + random.map { |b| format('%02x', b) }.join
      [hex[0, 8], hex[8, 4], hex[12, 4], hex[16, 4], hex[20, 12]].join('-')
    end

    private

    def settle(topic, message, action)
      @settle << { 'topic' => topic, 'id' => message.id, 'receiptToken' => message.receipt_token, 'action' => action }
      self
    end
  end
end

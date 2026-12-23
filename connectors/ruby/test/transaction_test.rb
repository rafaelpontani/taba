require 'support'

class TransactionTest < ClientCase
  DONE = '{"id":"t","status":"committed","results":[{"topic":"invoices","id":"m9"},' \
         '{"topic":"events","deliveries":[{"topic":"log","partition":2,"offset":7}]}]}'.freeze
  Received = Struct.new(:id, :receipt_token)

  def received(id)
    Received.new(id, "rt-#{id}")
  end

  def poll(id)
    reply(200, 'messages' => [message_json(id, 'n' => 1)])
  end

  def aborted
    reply(409, '{"code":"transaction.aborted","message":"m"}')
  end

  def sent(request)
    JSON.parse(@server.all[request].text)
  end

  # UC: UC-CNT-049
  def test_a_transaction_is_one_call_with_everything_in_it
    @server.reply(reply(200, DONE))
    tx = @client.transaction
    assert tx.empty?
    tx.ack('orders', received('m1')).release('orders', received('m2')).dead_letter('orders', received('m3'))
      .publish('invoices', "\x00\xFF".b, group_id: 'g', deduplication_id: 'd')
      .publish_text('invoices', 'a').publish_json('events', 'n' => 1)
    assert_equal 0, @server.count, 'nothing leaves before the commit'
    result = tx.commit

    assert_equal 1, @server.count
    assert_equal ['POST', '/transactions'], [@server.all[0].method, @server.all[0].path]
    settle = lambda { |id, action| { 'topic' => 'orders', 'id' => id, 'receiptToken' => "rt-#{id}", 'action' => action } }
    expected = {
      'id' => tx.id,
      'settle' => [settle.call('m1', 'ack'), settle.call('m2', 'release'), settle.call('m3', 'deadLetter')],
      'publish' => [
        { 'topic' => 'invoices', 'body' => 'AP8=', 'bodyEncoding' => 'base64', 'groupId' => 'g', 'deduplicationId' => 'd' },
        { 'topic' => 'invoices', 'body' => 'YQ==', 'bodyEncoding' => 'base64', 'contentType' => 'text/plain; charset=utf-8' },
        { 'topic' => 'events', 'body' => 'eyJuIjoxfQ==', 'bodyEncoding' => 'base64', 'contentType' => 'application/json' }
      ]
    }
    assert_equal expected, sent(0)
    assert_equal 'committed', result.status
    assert_equal 'm9', result.results[0].id
    copy = result.results[1].deliveries[0]
    assert_equal ['log', 2, 7], [copy.topic, copy.partition, copy.offset]
  end

  # UC: UC-CNT-049
  def test_the_id_is_a_guid_v7_of_now_and_no_two_are_the_same
    ids = Array.new(1000) { @client.transaction.id }
    assert_equal 1000, ids.uniq.size
    ids.each do |id|
      assert_match(/\A[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\z/, id)
      age = Time.now.to_f * 1000 - (id[0, 8] + id[9, 4]).to_i(16)
      assert age >= 0 && age < 60_000, id
    end
  end

  # UC: UC-CNT-049
  def test_a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content
    @server.reply(reply(503, '{"code":"cluster.quorum-lost"}'), ScriptedServer::DESTROY,
                  reply(202, '{"id":"t","status":"committing","results":[]}'))
    tx = @client.transaction.publish_text('invoices', 'a')
    assert_equal 'committing', tx.commit.status, 'not an error'
    assert_equal 3, @server.count
    assert_equal 1, @server.all.map(&:text).uniq.size

    # A refusal is not sent again.
    @server.reply(aborted)
    assert_error('transaction.aborted') { tx.commit }
    assert_equal 4, @server.count

    @server.reply(reply(200, '{"id":"t","status":"aborted","results":[]}'))
    assert_equal 'aborted', @client.get_transaction(tx.id).status
    assert_equal "/transactions/#{tx.id}", @server.all.last.path
  end

  # UC: UC-CNT-049
  def test_a_block_commits_at_its_end_and_sends_nothing_when_it_raises
    @server.reply(reply(200, DONE))
    result = @client.transaction { |tx| tx.publish_text('invoices', 'a') }
    assert_equal 'committed', result.status
    assert_raises(ArgumentError) do
      @client.transaction do |tx|
        tx.publish_text('invoices', 'a')
        raise ArgumentError
      end
    end
    assert_equal 1, @server.count
  end

  # UC: UC-CNT-050
  def test_a_handler_that_uses_the_transaction_acknowledges_in_it
    @client.sleeper = BLOCKING_SLEEP
    @server.reply(poll('m1'), reply(200, DONE))
    @client.consume_with('orders') { |context| context.transaction.publish_text('invoices', 'a') }
    assert_equal 2, @server.count, 'no ack of its own'
    assert_equal 'rt-m1', sent(1)['settle'][0]['receiptToken']
    assert_equal 'invoices', sent(1)['publish'][0]['topic']

    # The message stays, and what was published goes out.
    @server.reply(poll('m2'), reply(200, DONE))
    @client.consume_with('orders') do |context|
      context.transaction.publish_text('invoices', 'a')
      context.delete = false
    end
    assert_equal [], sent(3)['settle']

    # An exception publishes nothing, and an aborted transaction is an exception of the call.
    @server.reply(poll('m3'))
    assert_raises(ArgumentError) do
      @client.consume_with('orders') do |context|
        context.transaction.publish_text('invoices', 'a')
        raise ArgumentError
      end
    end
    assert_equal 5, @server.count
    @server.reply(poll('m4'), aborted)
    assert_error('transaction.aborted') do
      @client.consume_with('orders') { |context| context.transaction.publish_text('invoices', 'a') }
    end
  end
end

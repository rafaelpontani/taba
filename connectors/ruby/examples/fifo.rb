# connectors/ruby/examples/fifo.rb
require 'taba'

client = Taba::Client.new(ENV.fetch('TABA_URL', 'http://localhost:8080'), token: ENV['TABA_TOKEN'])

client.create_or_update_topic(Taba::TopicRequest.new(name: 'payments', type: 'queue', fifo: true))

# The order holds within a group; the deduplication id makes a repeated publication count once.
[['p1', 'debit 10'], ['p2', 'credit 5'], ['p3', 'debit 3']].each do |id, body|
  client.publish_text('payments', body, group_id: 'customer-42', deduplication_id: id)
end
again = client.publish_text('payments', 'debit 10', group_id: 'customer-42', deduplication_id: 'p1')
puts 'the repeated publication was recognized as a duplicate' if again.duplicate

received = 0
while received < 3
  client.consume('payments', max_messages: 10, wait_time: 5).each do |message|
    puts "received #{message.body_text}"
    client.ack('payments', message) # the next one of the group is only delivered after this ack
    received += 1
  end
end

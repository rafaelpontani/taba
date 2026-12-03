# connectors/ruby/examples/batches.rb
require 'taba'

client = Taba::Client.new(ENV.fetch('TABA_URL', 'http://localhost:8080'), token: ENV['TABA_TOKEN'])

client.create_or_update_topic(Taba::TopicRequest.new(name: 'readings', type: 'queue'))

# Ten messages in one request; each item has its own result.
batch = (1..10).map { |i| Taba::BatchMessage.new("reading-#{i}", content_type: 'text/plain; charset=utf-8') }
results = client.publish_batch('readings', batch)
puts "published #{results.count(&:ok?)} messages in one call"

confirmed = 0
while confirmed < 10
  messages = client.consume('readings', max_messages: 10, wait_time: 5)
  next if messages.empty?
  acks = client.ack_batch('readings', messages) # one request for all of them
  confirmed += acks.count(&:ok?)
  puts "confirmed #{messages.size} in one call"
end
puts "all #{confirmed} confirmed"

# connectors/ruby/examples/pub_sub.rb
require 'taba'

client = Taba::Client.new(ENV.fetch('TABA_URL', 'http://localhost:8080'), token: ENV['TABA_TOKEN'])

# One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
client.create_or_update_topic(Taba::TopicRequest.new(name: 'events-billing', type: 'queue'))
client.create_or_update_topic(Taba::TopicRequest.new(name: 'events-shipping', type: 'queue'))
client.create_or_update_topic(Taba::TopicRequest.new(name: 'events', type: 'distributor', prefixes: ['events-']))

published = client.publish_json('events', event: 'order-created', order: 9001)
puts "copied to #{published.matched} queues"

%w[events-billing events-shipping].each do |queue|
  client.consume(queue, wait_time: 5).each do |message|
    puts "#{queue} got #{message.body_text}"
    client.ack(queue, message)
  end
end

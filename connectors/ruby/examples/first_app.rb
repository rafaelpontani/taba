# connectors/ruby/examples/first_app.rb
require 'taba'

client = Taba::Client.new(ENV.fetch('TABA_URL', 'http://localhost:8080'), token: ENV['TABA_TOKEN'])

# 1. Declare the queue: creates it, or leaves it as it is when it already exists.
client.create_or_update_topic(Taba::TopicRequest.new(name: 'orders', type: 'queue'))

# 2. Publish a JSON message.
published = client.publish_json('orders', order: 9001)
puts "published #{published.id}"

# 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
client.consume('orders', wait_time: 5).each do |message|
  puts "received #{message.body_text} (delivery #{message.delivery_count})"
  client.ack('orders', message)
  puts 'confirmed'
end

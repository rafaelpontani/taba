# connectors/ruby/examples/work_queue.rb
require 'taba'

client = Taba::Client.new(ENV.fetch('TABA_URL', 'http://localhost:8080'), token: ENV['TABA_TOKEN'])

# A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
client.create_or_update_topic(Taba::TopicRequest.new(name: 'jobs', type: 'queue', max_deliveries: 3))
%w[job-1 job-2 job-3].each { |job| client.publish_text('jobs', job) }

done = 0
while done < 3
  # Each message taken stays invisible to the other consumers for 2 s.
  client.consume('jobs', max_messages: 10, wait_time: 5, visibility_timeout: 2).each do |message|
    if message.body_text == 'job-2' && message.delivery_count == 1
      puts 'job-2 failed, it will come back' # no ack: back in the queue when the 2 s are over
      next
    end
    puts "done #{message.body_text} (delivery #{message.delivery_count})"
    client.ack('jobs', message)
    done += 1
  end
end

// connectors/node/examples/work-queue.js
const { TabaClient } = require('taba-client');

async function main() {
  const client = new TabaClient({ baseUrl: process.env.TABA_URL || 'http://localhost:8080', token: process.env.TABA_TOKEN });

  // A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
  await client.createOrUpdateTopic({ name: 'jobs', type: 'queue', maxDeliveries: 3 });
  for (const job of ['job-1', 'job-2', 'job-3']) await client.publishText('jobs', job);

  let done = 0;
  while (done < 3) {
    // Each message taken stays invisible to the other consumers for 2 s.
    const messages = await client.consume('jobs', { maxMessages: 10, waitTime: 5, visibilityTimeout: 2 });
    for (const message of messages) {
      if (message.bodyText === 'job-2' && message.deliveryCount === 1) {
        console.log('job-2 failed, it will come back');  // no ack: back in the queue when the 2 s are over
        continue;
      }
      console.log(`done ${message.bodyText} (delivery ${message.deliveryCount})`);
      await client.ack('jobs', message);
      done += 1;
    }
  }
  client.close();
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});

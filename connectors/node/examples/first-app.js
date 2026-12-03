// connectors/node/examples/first-app.js
const { TabaClient } = require('taba-client');

async function main() {
  const client = new TabaClient({ baseUrl: process.env.TABA_URL || 'http://localhost:8080', token: process.env.TABA_TOKEN });

  // 1. Declare the queue: creates it, or leaves it as it is when it already exists.
  await client.createOrUpdateTopic({ name: 'orders', type: 'queue' });

  // 2. Publish a JSON message.
  const published = await client.publishJson('orders', { order: 9001 });
  console.log(`published ${published.id}`);

  // 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
  for (const message of await client.consume('orders', { waitTime: 5 })) {
    console.log(`received ${message.bodyText} (delivery ${message.deliveryCount})`);
    await client.ack('orders', message);
    console.log('confirmed');
  }
  client.close();
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});

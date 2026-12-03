// connectors/node/examples/fifo.js
const { TabaClient } = require('taba-client');

async function main() {
  const client = new TabaClient({ baseUrl: process.env.TABA_URL || 'http://localhost:8080', token: process.env.TABA_TOKEN });

  await client.createOrUpdateTopic({ name: 'payments', type: 'queue', fifo: true });

  // The order holds within a group; the deduplication id makes a repeated publication count once.
  const payments = [['p1', 'debit 10'], ['p2', 'credit 5'], ['p3', 'debit 3']];
  for (const [id, body] of payments) {
    await client.publishText('payments', body, { groupId: 'customer-42', deduplicationId: id });
  }
  const again = await client.publishText('payments', 'debit 10', { groupId: 'customer-42', deduplicationId: 'p1' });
  if (again.duplicate) console.log('the repeated publication was recognized as a duplicate');

  let received = 0;
  while (received < 3) {
    for (const message of await client.consume('payments', { maxMessages: 10, waitTime: 5 })) {
      console.log(`received ${message.bodyText}`);
      await client.ack('payments', message);  // the next one of the group is only delivered after this ack
      received += 1;
    }
  }
  client.close();
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});

<?php
// connectors/php/examples/fifo.php
require 'vendor/autoload.php';

use Taba\Client;
use Taba\Config;
use Taba\TopicRequest;

$client = new Client(new Config(getenv('TABA_URL') ?: 'http://localhost:8080', getenv('TABA_TOKEN') ?: null));

$client->createOrUpdateTopic(new TopicRequest('payments', 'queue', array('fifo' => true)));

// The order holds within a group; the deduplication id makes a repeated publication count once.
foreach (array('p1' => 'debit 10', 'p2' => 'credit 5', 'p3' => 'debit 3') as $id => $body) {
    $client->publishText('payments', $body, array('groupId' => 'customer-42', 'deduplicationId' => $id));
}
$again = $client->publishText('payments', 'debit 10', array('groupId' => 'customer-42', 'deduplicationId' => 'p1'));
if ($again->duplicate) {
    echo "the repeated publication was recognized as a duplicate\n";
}

$received = 0;
while ($received < 3) {
    foreach ($client->consume('payments', array('maxMessages' => 10, 'waitTime' => 5)) as $message) {
        echo "received {$message->bodyText()}\n";
        $client->ack('payments', $message); // the next one of the group is only delivered after this ack
        $received++;
    }
}

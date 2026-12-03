<?php
// connectors/php/examples/work-queue.php
require 'vendor/autoload.php';

use Taba\Client;
use Taba\Config;
use Taba\TopicRequest;

$client = new Client(new Config(getenv('TABA_URL') ?: 'http://localhost:8080', getenv('TABA_TOKEN') ?: null));

// A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
$client->createOrUpdateTopic(new TopicRequest('jobs', 'queue', array('maxDeliveries' => 3)));
foreach (array('job-1', 'job-2', 'job-3') as $job) {
    $client->publishText('jobs', $job);
}

$done = 0;
while ($done < 3) {
    // Each message taken stays invisible to the other consumers for 2 s.
    $options = array('maxMessages' => 10, 'waitTime' => 5, 'visibilityTimeout' => 2);
    foreach ($client->consume('jobs', $options) as $message) {
        if ($message->bodyText() === 'job-2' && $message->deliveryCount === 1) {
            echo "job-2 failed, it will come back\n"; // no ack: back in the queue when the 2 s are over
            continue;
        }
        echo "done {$message->bodyText()} (delivery {$message->deliveryCount})\n";
        $client->ack('jobs', $message);
        $done++;
    }
}

<?php
// connectors/php/examples/first-app.php
require 'vendor/autoload.php';

use Taba\Client;
use Taba\Config;
use Taba\TopicRequest;

$client = new Client(new Config(getenv('TABA_URL') ?: 'http://localhost:8080', getenv('TABA_TOKEN') ?: null));

// 1. Declare the queue: creates it, or leaves it as it is when it already exists.
$client->createOrUpdateTopic(new TopicRequest('orders', 'queue'));

// 2. Publish a JSON message.
$published = $client->publishJson('orders', array('order' => 9001));
echo "published {$published->id}\n";

// 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
foreach ($client->consume('orders', array('waitTime' => 5)) as $message) {
    echo "received {$message->bodyText()} (delivery {$message->deliveryCount})\n";
    $client->ack('orders', $message);
    echo "confirmed\n";
}

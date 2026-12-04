<?php
// connectors/php/examples/pub-sub.php
require 'vendor/autoload.php';

use Taba\Client;
use Taba\Config;
use Taba\TopicRequest;

$client = new Client(new Config(getenv('TABA_URL') ?: 'http://localhost:8080', getenv('TABA_TOKEN') ?: null));

// One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
$client->createOrUpdateTopic(new TopicRequest('events-billing', 'queue'));
$client->createOrUpdateTopic(new TopicRequest('events-shipping', 'queue'));
$client->createOrUpdateTopic(new TopicRequest('events', 'distributor', array('prefixes' => array('events-'))));

$published = $client->publishJson('events', array('event' => 'order-created', 'order' => 9001));
echo "copied to {$published->matched} queues\n";

foreach (array('events-billing', 'events-shipping') as $queue) {
    foreach ($client->consume($queue, array('waitTime' => 5)) as $message) {
        echo "$queue got {$message->bodyText()}\n";
        $client->ack($queue, $message);
    }
}

<?php
// connectors/php/examples/batches.php
require 'vendor/autoload.php';

use Taba\BatchMessage;
use Taba\Client;
use Taba\Config;
use Taba\TopicRequest;

$client = new Client(new Config(getenv('TABA_URL') ?: 'http://localhost:8080', getenv('TABA_TOKEN') ?: null));

$client->createOrUpdateTopic(new TopicRequest('readings', 'queue'));

// Ten messages in one request; each item has its own result.
$batch = array();
for ($i = 1; $i <= 10; $i++) {
    $batch[] = new BatchMessage("reading-$i", array('contentType' => 'text/plain; charset=utf-8'));
}
$results = $client->publishBatch('readings', $batch);
$ok = count(array_filter($results, function ($r) { return $r->ok(); }));
echo "published $ok messages in one call\n";

$confirmed = 0;
while ($confirmed < 10) {
    $messages = $client->consume('readings', array('maxMessages' => 10, 'waitTime' => 5));
    if (!$messages) {
        continue;
    }
    $acks = $client->ackBatch('readings', $messages); // one request for all of them
    $confirmed += count(array_filter($acks, function ($r) { return $r->ok(); }));
    echo 'confirmed ' . count($messages) . " in one call\n";
}
echo "all $confirmed confirmed\n";

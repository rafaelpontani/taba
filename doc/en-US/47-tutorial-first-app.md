---
title: "Tutorial: your first application"
summary: Create a queue, publish a message, consume it and confirm it (ack), in curl or in any of the eight connectors, with a program that runs as it is shown.
type: tutorial
status: stable
verified-on: 2026-12-03 @ a5d95b8
sources: [connectors/examples/run.sh, connectors/examples/curl/first-app.sh, connectors/node/examples/first-app.js, connectors/python/examples/first_app.py]
---

# Tutorial: your first application

**What you will build:** a program that declares a queue called `orders`, publishes an order to it, takes the order back and confirms it. These are the four moves of every application that uses a queue, and the rest of the tutorials build on them.

**Before you start:** a Taba node on `localhost:8080`. The quickest is one container ([Install locally](42-install-local.md#a-one-node-with-docker)):

```bash
docker run -d --name taba-dev -p 8080:8080 -p 9090:9090 -e TABA_REPLICATION_FACTOR=1 rafaelpontani/taba
```

The programs read the address from `TABA_URL` (default `http://localhost:8080`) and a token from `TABA_TOKEN` when the node asks for one (a cluster: [Install on Kubernetes](43-install-kubernetes.md#tokens)).

## The program

Pick your language; the choice is remembered on the next pages.

<!-- tabs -->

#### curl

```bash
# connectors/examples/curl/first-app.sh
TABA="${TABA_URL:-http://localhost:8080}"

# 1. Declare the queue: creates it, or leaves it as it is when it already exists.
curl -sf -X PUT "$TABA/topics/orders" -H 'Content-Type: application/json' -d '{"type": "queue"}' > /dev/null

# 2. Publish a JSON message: the answer carries its id.
curl -sf -X POST "$TABA/topics/orders/messages" -H 'Content-Type: application/json' -d '{"order": 9001}'
echo

# 3. Consume, waiting up to 5 s for a message (long polling).
reply=$(curl -sf "$TABA/topics/orders/messages?waitTime=5")
echo "received $reply"

# 4. Confirm it (ack) with its id and its receiptToken.
id=$(echo "$reply" | jq -r '.messages[0].id')
receipt=$(echo "$reply" | jq -r '.messages[0].receiptToken')
curl -sf -X DELETE "$TABA/topics/orders/messages/$id?receiptToken=$receipt"
echo confirmed
```

#### C#

```csharp
// connectors/csharp/examples/FirstApp.cs
using System;
using System.Threading.Tasks;
using Taba;

public static class FirstApp
{
    public static async Task Main()
    {
        var config = new TabaConfig(Environment.GetEnvironmentVariable("TABA_URL") ?? "http://localhost:8080")
        {
            Token = Environment.GetEnvironmentVariable("TABA_TOKEN"),
        };
        using var client = new TabaClient(config);

        // 1. Declare the queue: creates it, or leaves it as it is when it already exists.
        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "orders", Type = "queue" });

        // 2. Publish a JSON message.
        PublishResponse published = await client.PublishJsonAsync("orders", new { order = 9001 });
        Console.WriteLine($"published {published.Id}");

        // 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
        foreach (Message message in await client.ConsumeAsync("orders", new ConsumeOptions { WaitTime = 5 }))
        {
            Console.WriteLine($"received {message.BodyText} (delivery {message.DeliveryCount})");
            await client.AckAsync("orders", message);
            Console.WriteLine("confirmed");
        }
    }
}
```

#### Java

```java
// connectors/java/examples/FirstApp.java
import io.github.rafaelpontani.taba.ConsumeOptions;
import io.github.rafaelpontani.taba.Message;
import io.github.rafaelpontani.taba.PublishResponse;
import io.github.rafaelpontani.taba.TabaClient;
import io.github.rafaelpontani.taba.TabaConfig;
import io.github.rafaelpontani.taba.TopicRequest;

public class FirstApp {
    public static void main(String[] args) {
        String url = System.getenv().getOrDefault("TABA_URL", "http://localhost:8080");
        try (TabaClient client = new TabaClient(TabaConfig.of(url).token(System.getenv("TABA_TOKEN")))) {
            // 1. Declare the queue: creates it, or leaves it as it is when it already exists.
            client.createOrUpdateTopic(new TopicRequest().name("orders").type("queue"));

            // 2. Publish a JSON message.
            PublishResponse published = client.publishRawJson("orders", "{\"order\": 9001}");
            System.out.println("published " + published.getId());

            // 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
            for (Message message : client.consume("orders", new ConsumeOptions().waitTime(5))) {
                System.out.println("received " + message.getBodyText() + " (delivery " + message.getDeliveryCount() + ")");
                client.ack("orders", message);
                System.out.println("confirmed");
            }
        }
    }
}
```

#### Node.js

```js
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
```

#### Python

```python
# connectors/python/examples/first_app.py
import os

from taba import Client, TopicRequest

with Client(os.environ.get("TABA_URL", "http://localhost:8080"), token=os.environ.get("TABA_TOKEN")) as client:
    # 1. Declare the queue: creates it, or leaves it as it is when it already exists.
    client.create_or_update_topic(TopicRequest("orders", "queue"))

    # 2. Publish a JSON message.
    published = client.publish_json("orders", {"order": 9001})
    print(f"published {published.id}")

    # 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
    for message in client.consume("orders", wait_time=5):
        print(f"received {message.body_text} (delivery {message.delivery_count})")
        client.ack("orders", message)
        print("confirmed")
```

#### Rust

```rust
// connectors/rust/client/examples/first_app.rs
use taba_client::{Client, Config, ConsumeOptions, Recreate, TopicRequest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("TABA_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let mut config = Config::new(url);
    config.token = std::env::var("TABA_TOKEN").ok();
    let client = Client::new(config)?;

    // 1. Declare the queue: creates it, or leaves it as it is when it already exists.
    let queue = TopicRequest {
        name: "orders".into(),
        topic_type: "queue".into(),
        ..TopicRequest::default()
    };
    client.create_or_update_topic(&queue, Recreate::Never)?;

    // 2. Publish a JSON message.
    let published = client.publish_json("orders", r#"{"order": 9001}"#)?;
    println!("published {}", published.id.unwrap_or_default());

    // 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
    let options = ConsumeOptions {
        wait_time: Some(5),
        ..ConsumeOptions::default()
    };
    for message in client.consume("orders", &options)? {
        let body = String::from_utf8_lossy(&message.body);
        println!("received {body} (delivery {})", message.delivery_count);
        client.ack("orders", &message.id, &message.receipt_token)?;
        println!("confirmed");
    }
    Ok(())
}
```

#### Go

```go
// connectors/go/examples/first-app/main.go
package main

import (
	"context"
	"fmt"
	"log"
	"os"

	taba "github.com/rafaelpontani/taba/connectors/go"
)

func main() {
	ctx := context.Background()
	client, err := taba.NewClient(taba.Config{BaseURL: env("TABA_URL", "http://localhost:8080"), Token: os.Getenv("TABA_TOKEN")})
	check(err)

	// 1. Declare the queue: creates it, or leaves it as it is when it already exists.
	_, err = client.CreateOrUpdateTopic(ctx, &taba.TopicRequest{Name: "orders", Type: "queue"}, taba.RecreateNever)
	check(err)

	// 2. Publish a JSON message.
	published, err := client.PublishJSON(ctx, "orders", map[string]int{"order": 9001})
	check(err)
	fmt.Printf("published %s\n", published.ID)

	// 3. Consume, waiting up to 5 s for a message (long polling), and confirm each one (ack).
	messages, err := client.Consume(ctx, "orders", &taba.ConsumeOptions{WaitTime: taba.Int(5)})
	check(err)
	for _, message := range messages {
		fmt.Printf("received %s (delivery %d)\n", message.BodyText(), message.DeliveryCount)
		check(client.Ack(ctx, "orders", message))
		fmt.Println("confirmed")
	}
}

func env(name, fallback string) string {
	if value := os.Getenv(name); value != "" {
		return value
	}
	return fallback
}

func check(err error) {
	if err != nil {
		log.Fatal(err)
	}
}
```

#### PHP

```php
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
```

#### Ruby

```ruby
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
```

<!-- /tabs -->

## Run it

<!-- tabs -->

#### curl

```bash
bash first-app.sh          # needs curl and jq
```

#### C#

```bash
dotnet new console -o FirstApp && cd FirstApp
dotnet add package Taba.Client
# replace Program.cs with the program above, then:
dotnet run
```

#### Java

```bash
# Java 11 or later runs a single file; the jar is io.github.rafaelpontani:taba-client (Maven Central)
java -cp taba-client.jar FirstApp.java
```

#### Node.js

```bash
npm install taba-client
node first-app.js
```

#### Python

```bash
pip install taba-client
python first_app.py
```

#### Rust

```bash
cargo new first_app && cd first_app
cargo add taba-client
# replace src/main.rs with the program above, then:
cargo run
```

#### Go

```bash
go mod init example.com/first-app
go get github.com/rafaelpontani/taba/connectors/go@latest
go run main.go
```

#### PHP

```bash
# the connector is not on Packagist yet: a Composer "package" repository with the Release file
# (taba-client-php-<v>.zip), or unzip it and require src/autoload.php instead of vendor/autoload.php
php first-app.php
```

#### Ruby

```bash
gem install taba-client
ruby first_app.rb
```

<!-- /tabs -->

The output looks like this (the ids change on every run):

```text
published 01a23bc0-937e-7324-b692-d966599f41b0
received {"order": 9001} (delivery 1)
confirmed
```

## What happened

1. **Declaring the queue** (`PUT /topics/orders`) creates it the first time and changes nothing afterwards, so the program can run again and again. `createTopic` (`POST /topics`) would fail the second time with `409 topic.already-exists`.
2. **Publishing** answers only when the message is safe: on a cluster, when a quorum of nodes has a copy. The answer carries the message's `id`.
3. **Consuming** waits up to 5 seconds for a message (long polling), instead of asking again and again. The message comes with a `receiptToken`, and it is now **invisible** to any other consumer for 120 seconds.
4. **Confirming** (ack) with the `receiptToken` deletes it. Without the ack, the message comes back to the queue when the 120 seconds are over, with `deliveryCount` 2: if your program dies in the middle, nothing is lost ([12-delivery.md](12-delivery.md)).

## Now try

- Comment out the ack and run the program twice: the second run receives the message of the first one again, once its invisibility ends.
- Run two consumers at the same time: each message goes to one of them only. The next tutorial, [a work queue](48-tutorial-work-queue.md), builds on this.
- Look at the queue from the command line: `taba-cli topic get orders` ([20-cli.md](20-cli.md)).

## Sources and evidence

- The programs are the files under `connectors/*/examples/` (and `connectors/examples/curl/`); `connectors/examples/run.sh` runs every one of them against a one-node Taba, in the container of each language's oldest supported runtime, and checks the output above. The site's check (`site/scripts/check-examples.mjs`) fails when the page shows something else than the file.
- The routes: [16-client-api.md](16-client-api.md); the connectors and their install: [21-connectors.md](21-connectors.md).

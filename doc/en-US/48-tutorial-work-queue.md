---
title: "Tutorial: a work queue"
summary: Share jobs among consumers - the invisibility of a message being processed, the redelivery of a job whose consumer failed, and the dead-letter queue after too many attempts.
type: tutorial
status: stable
verified-on: 2026-12-03 @ a5d95b8
sources: [connectors/examples/run.sh, connectors/examples/curl/work-queue.sh, connectors/node/examples/work-queue.js]
---

# Tutorial: a work queue

**What you will build:** a queue of jobs where one job fails on its first attempt and is done on the second, with nothing lost and nothing done twice. It is the pattern of every background worker: thumbnails, e-mails, imports.

**Before you start:** the node and the language set up in [your first application](47-tutorial-first-app.md).

## The program

<!-- tabs -->

#### curl

```bash
# connectors/examples/curl/work-queue.sh
TABA="${TABA_URL:-http://localhost:8080}"
JSON='Content-Type: application/json'

# A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
curl -sf -X PUT "$TABA/topics/jobs" -H "$JSON" -d '{"type": "queue", "maxDeliveries": 3}' > /dev/null
for job in job-1 job-2 job-3; do
  curl -sf -X POST "$TABA/topics/jobs/messages" -H 'Content-Type: text/plain' -d "$job" > /dev/null
done

finished=0
while [ "$finished" -lt 3 ]; do
  # Each message taken stays invisible to the other consumers for 2 s.
  reply=$(curl -sf "$TABA/topics/jobs/messages?maxMessages=10&waitTime=5&visibilityTimeout=2")
  while read -r id receipt count body; do
    [ -n "$id" ] || continue
    if [ "$body" = job-2 ] && [ "$count" = 1 ]; then
      echo "job-2 failed, it will come back"   # no ack: back in the queue when the 2 s are over
      continue
    fi
    echo "done $body (delivery $count)"
    curl -sf -X DELETE "$TABA/topics/jobs/messages/$id?receiptToken=$receipt"
    finished=$((finished + 1))
  done < <(echo "$reply" | jq -r '.messages[] | "\(.id) \(.receiptToken) \(.deliveryCount) \(.body)"')
done
```

#### C#

```csharp
// connectors/csharp/examples/WorkQueue.cs
using System;
using System.Threading.Tasks;
using Taba;

public static class WorkQueue
{
    public static async Task Main()
    {
        var config = new TabaConfig(Environment.GetEnvironmentVariable("TABA_URL") ?? "http://localhost:8080")
        {
            Token = Environment.GetEnvironmentVariable("TABA_TOKEN"),
        };
        using var client = new TabaClient(config);

        // A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "jobs", Type = "queue", MaxDeliveries = 3 });
        foreach (string job in new[] { "job-1", "job-2", "job-3" })
        {
            await client.PublishTextAsync("jobs", job);
        }

        int done = 0;
        while (done < 3)
        {
            // Each message taken stays invisible to the other consumers for 2 s.
            var options = new ConsumeOptions { MaxMessages = 10, WaitTime = 5, VisibilityTimeout = 2 };
            foreach (Message message in await client.ConsumeAsync("jobs", options))
            {
                if (message.BodyText == "job-2" && message.DeliveryCount == 1)
                {
                    Console.WriteLine("job-2 failed, it will come back"); // no ack: back in the queue when the 2 s are over
                    continue;
                }
                Console.WriteLine($"done {message.BodyText} (delivery {message.DeliveryCount})");
                await client.AckAsync("jobs", message);
                done++;
            }
        }
    }
}
```

#### Java

```java
// connectors/java/examples/WorkQueue.java
import io.github.rafaelpontani.taba.ConsumeOptions;
import io.github.rafaelpontani.taba.Message;
import io.github.rafaelpontani.taba.TabaClient;
import io.github.rafaelpontani.taba.TabaConfig;
import io.github.rafaelpontani.taba.TopicRequest;

public class WorkQueue {
    public static void main(String[] args) {
        String url = System.getenv().getOrDefault("TABA_URL", "http://localhost:8080");
        try (TabaClient client = new TabaClient(TabaConfig.of(url).token(System.getenv("TABA_TOKEN")))) {
            // A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
            client.createOrUpdateTopic(new TopicRequest().name("jobs").type("queue").maxDeliveries(3L));
            for (String job : new String[] {"job-1", "job-2", "job-3"}) {
                client.publishText("jobs", job);
            }

            int done = 0;
            while (done < 3) {
                // Each message taken stays invisible to the other consumers for 2 s.
                ConsumeOptions options = new ConsumeOptions().maxMessages(10).waitTime(5).visibilityTimeout(2);
                for (Message message : client.consume("jobs", options)) {
                    if (message.getBodyText().equals("job-2") && message.getDeliveryCount() == 1) {
                        System.out.println("job-2 failed, it will come back"); // no ack: back in the queue when the 2 s are over
                        continue;
                    }
                    System.out.println("done " + message.getBodyText() + " (delivery " + message.getDeliveryCount() + ")");
                    client.ack("jobs", message);
                    done++;
                }
            }
        }
    }
}
```

#### Node.js

```js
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
```

#### Python

```python
# connectors/python/examples/work_queue.py
import os

from taba import Client, TopicRequest

with Client(os.environ.get("TABA_URL", "http://localhost:8080"), token=os.environ.get("TABA_TOKEN")) as client:
    # A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
    client.create_or_update_topic(TopicRequest("jobs", "queue", max_deliveries=3))
    for job in ["job-1", "job-2", "job-3"]:
        client.publish_text("jobs", job)

    done = 0
    while done < 3:
        # Each message taken stays invisible to the other consumers for 2 s.
        for message in client.consume("jobs", max_messages=10, wait_time=5, visibility_timeout=2):
            if message.body_text == "job-2" and message.delivery_count == 1:
                print("job-2 failed, it will come back")  # no ack: back in the queue when the 2 s are over
                continue
            print(f"done {message.body_text} (delivery {message.delivery_count})")
            client.ack("jobs", message)
            done += 1
```

#### Rust

```rust
// connectors/rust/client/examples/work_queue.rs
use taba_client::{Client, Config, ConsumeOptions, Recreate, TopicRequest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("TABA_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let mut config = Config::new(url);
    config.token = std::env::var("TABA_TOKEN").ok();
    let client = Client::new(config)?;

    // A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
    let queue = TopicRequest {
        name: "jobs".into(),
        topic_type: "queue".into(),
        max_deliveries: Some(3),
        ..TopicRequest::default()
    };
    client.create_or_update_topic(&queue, Recreate::Never)?;
    for job in ["job-1", "job-2", "job-3"] {
        client.publish_text("jobs", job)?;
    }

    // Each message taken stays invisible to the other consumers for 2 s.
    let options = ConsumeOptions {
        max_messages: Some(10),
        wait_time: Some(5),
        visibility_timeout: Some(2),
        ..ConsumeOptions::default()
    };
    let mut done = 0;
    while done < 3 {
        for message in client.consume("jobs", &options)? {
            let body = String::from_utf8_lossy(&message.body);
            if body == "job-2" && message.delivery_count == 1 {
                println!("job-2 failed, it will come back"); // no ack: back in the queue when the 2 s are over
                continue;
            }
            println!("done {body} (delivery {})", message.delivery_count);
            client.ack("jobs", &message.id, &message.receipt_token)?;
            done += 1;
        }
    }
    Ok(())
}
```

#### Go

```go
// connectors/go/examples/work-queue/main.go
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

	// A queue whose messages go to its dead-letter queue after 3 deliveries without an ack.
	_, err = client.CreateOrUpdateTopic(ctx, &taba.TopicRequest{Name: "jobs", Type: "queue", MaxDeliveries: taba.Int(3)}, taba.RecreateNever)
	check(err)
	for _, job := range []string{"job-1", "job-2", "job-3"} {
		_, err = client.PublishText(ctx, "jobs", job, nil)
		check(err)
	}

	done := 0
	for done < 3 {
		// Each message taken stays invisible to the other consumers for 2 s.
		options := &taba.ConsumeOptions{MaxMessages: taba.Int(10), WaitTime: taba.Int(5), VisibilityTimeout: taba.Int(2)}
		messages, err := client.Consume(ctx, "jobs", options)
		check(err)
		for _, message := range messages {
			if message.BodyText() == "job-2" && message.DeliveryCount == 1 {
				fmt.Println("job-2 failed, it will come back") // no ack: back in the queue when the 2 s are over
				continue
			}
			fmt.Printf("done %s (delivery %d)\n", message.BodyText(), message.DeliveryCount)
			check(client.Ack(ctx, "jobs", message))
			done++
		}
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
```

#### Ruby

```ruby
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
```

<!-- /tabs -->

Run it as in the [first tutorial](47-tutorial-first-app.md#run-it). The output (job-1 and job-3 may come in any order):

```text
done job-1 (delivery 1)
job-2 failed, it will come back
done job-3 (delivery 1)
done job-2 (delivery 2)
```

## What happened

1. The queue is declared with **`maxDeliveries: 3`**: a message delivered three times without an ack goes to the queue's **dead-letter queue**, so a job that always fails does not come back forever ([12-delivery.md](12-delivery.md#expiration-ttl-delivery-limit-and-dead-letter)).
2. Each consume asks for up to 10 messages with **`visibilityTimeout: 2`**: a message taken is invisible to every other consumer for 2 seconds. That is what lets many workers share one queue without doing a job twice.
3. job-2 is not confirmed on its first delivery (a worker that crashed would do the same). When its 2 seconds end, it is **delivered again**, with `deliveryCount` 2, to whoever asks next.
4. Each finished job is confirmed with an ack and leaves the queue for good.

In a real worker, set the invisibility to more than the time a job takes. When a job may run longer, renew it while it runs: `changeVisibility` (the connectors' handlers do it by themselves, [21-connectors.md](21-connectors.md)).

## Now try

- Start the program in two terminals at the same time, with more jobs: each job is done by one of them.
- Never confirm job-2: after three deliveries it moves to the dead-letter queue; look for it with `taba-cli topic list`.
- Read the counters of the queue while it works: `curl -s localhost:9090/metrics/topics/jobs`.

## Sources and evidence

- The programs: `connectors/*/examples/` (work-queue), run and checked by `connectors/examples/run.sh` against a one-node Taba.
- Invisibility, redelivery and dead-letter: [12-delivery.md](12-delivery.md); the options of a queue: [09-topics.md](09-topics.md).

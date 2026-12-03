---
título: "Tutorial: ordem e deduplicação (FIFO)"
resumo: Uma fila FIFO entrega as mensagens de cada grupo na ordem em que foram publicadas, uma de cada vez, e uma publicação repetida com o mesmo id de deduplicação é aceita uma vez só.
tipo: tutorial
status: estável
verificado-em: 2026-12-03 @ a5d95b8
fontes: [connectors/examples/run.sh, connectors/examples/curl/fifo.sh, connectors/node/examples/fifo.js]
---

# Tutorial: ordem e deduplicação (FIFO)

**O que você vai construir:** os pagamentos de um cliente, aplicados na ordem em que aconteceram, com uma publicação repetida que não cobra duas vezes.

**Antes de começar:** o nó e a linguagem preparados em [sua primeira aplicação](47-tutorial-primeira-aplicacao.md).

## O programa

<!-- tabs -->

#### curl

```bash
# connectors/examples/curl/fifo.sh
TABA="${TABA_URL:-http://localhost:8080}"
TEXT='Content-Type: text/plain'

curl -sf -X PUT "$TABA/topics/payments" -H 'Content-Type: application/json' -d '{"type": "queue", "fifo": true}' > /dev/null

# The order holds within a group; the deduplication id makes a repeated publication count once.
publish() { # publish <deduplication id> <body>
  curl -sf -X POST "$TABA/topics/payments/messages?groupId=customer-42&deduplicationId=$1" -H "$TEXT" -d "$2"
}
publish p1 'debit 10' > /dev/null
publish p2 'credit 5' > /dev/null
publish p3 'debit 3' > /dev/null
if [ "$(publish p1 'debit 10' | jq .duplicate)" = true ]; then
  echo "the repeated publication was recognized as a duplicate"
fi

received=0
while [ "$received" -lt 3 ]; do
  reply=$(curl -sf "$TABA/topics/payments/messages?maxMessages=10&waitTime=5")
  while IFS=$'\t' read -r id receipt body; do
    [ -n "$id" ] || continue
    echo "received $body"
    # The next one of the group is only delivered after this ack.
    curl -sf -X DELETE "$TABA/topics/payments/messages/$id?receiptToken=$receipt"
    received=$((received + 1))
  done < <(echo "$reply" | jq -r '.messages[] | [.id, .receiptToken, .body] | @tsv')
done
```

#### C#

```csharp
// connectors/csharp/examples/Fifo.cs
using System;
using System.Text;
using System.Threading.Tasks;
using Taba;

public static class Fifo
{
    public static async Task Main()
    {
        var config = new TabaConfig(Environment.GetEnvironmentVariable("TABA_URL") ?? "http://localhost:8080")
        {
            Token = Environment.GetEnvironmentVariable("TABA_TOKEN"),
        };
        using var client = new TabaClient(config);

        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "payments", Type = "queue", Fifo = true });

        // The order holds within a group; the deduplication id makes a repeated publication count once.
        foreach (var (id, body) in new[] { ("p1", "debit 10"), ("p2", "credit 5"), ("p3", "debit 3") })
        {
            await client.PublishAsync("payments", Encoding.UTF8.GetBytes(body), Text("customer-42", id));
        }
        PublishResponse again = await client.PublishAsync("payments", Encoding.UTF8.GetBytes("debit 10"), Text("customer-42", "p1"));
        if (again.Duplicate == true)
        {
            Console.WriteLine("the repeated publication was recognized as a duplicate");
        }

        int received = 0;
        while (received < 3)
        {
            foreach (Message message in await client.ConsumeAsync("payments", new ConsumeOptions { MaxMessages = 10, WaitTime = 5 }))
            {
                Console.WriteLine($"received {message.BodyText}");
                await client.AckAsync("payments", message); // the next one of the group is only delivered after this ack
                received++;
            }
        }
    }

    private static PublishOptions Text(string groupId, string deduplicationId) =>
        new PublishOptions { ContentType = "text/plain; charset=utf-8", GroupId = groupId, DeduplicationId = deduplicationId };
}
```

#### Java

```java
// connectors/java/examples/Fifo.java
import io.github.rafaelpontani.taba.ConsumeOptions;
import io.github.rafaelpontani.taba.Message;
import io.github.rafaelpontani.taba.PublishOptions;
import io.github.rafaelpontani.taba.PublishResponse;
import io.github.rafaelpontani.taba.TabaClient;
import io.github.rafaelpontani.taba.TabaConfig;
import io.github.rafaelpontani.taba.TopicRequest;
import java.nio.charset.StandardCharsets;

public class Fifo {
    public static void main(String[] args) {
        String url = System.getenv().getOrDefault("TABA_URL", "http://localhost:8080");
        try (TabaClient client = new TabaClient(TabaConfig.of(url).token(System.getenv("TABA_TOKEN")))) {
            client.createOrUpdateTopic(new TopicRequest().name("payments").type("queue").fifo(true));

            // The order holds within a group; the deduplication id makes a repeated publication count once.
            String[][] payments = {{"p1", "debit 10"}, {"p2", "credit 5"}, {"p3", "debit 3"}};
            for (String[] payment : payments) {
                client.publish("payments", payment[1].getBytes(StandardCharsets.UTF_8), text("customer-42", payment[0]));
            }
            PublishResponse again = client.publish("payments", "debit 10".getBytes(StandardCharsets.UTF_8), text("customer-42", "p1"));
            if (Boolean.TRUE.equals(again.getDuplicate())) {
                System.out.println("the repeated publication was recognized as a duplicate");
            }

            int received = 0;
            while (received < 3) {
                for (Message message : client.consume("payments", new ConsumeOptions().maxMessages(10).waitTime(5))) {
                    System.out.println("received " + message.getBodyText());
                    client.ack("payments", message); // the next one of the group is only delivered after this ack
                    received++;
                }
            }
        }
    }

    private static PublishOptions text(String groupId, String deduplicationId) {
        return new PublishOptions().contentType("text/plain; charset=utf-8").groupId(groupId).deduplicationId(deduplicationId);
    }
}
```

#### Node.js

```js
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
```

#### Python

```python
# connectors/python/examples/fifo.py
import os

from taba import Client, TopicRequest

with Client(os.environ.get("TABA_URL", "http://localhost:8080"), token=os.environ.get("TABA_TOKEN")) as client:
    client.create_or_update_topic(TopicRequest("payments", "queue", fifo=True))

    # The order holds within a group; the deduplication id makes a repeated publication count once.
    for dedup_id, body in [("p1", "debit 10"), ("p2", "credit 5"), ("p3", "debit 3")]:
        client.publish_text("payments", body, group_id="customer-42", deduplication_id=dedup_id)
    again = client.publish_text("payments", "debit 10", group_id="customer-42", deduplication_id="p1")
    if again.duplicate:
        print("the repeated publication was recognized as a duplicate")

    received = 0
    while received < 3:
        for message in client.consume("payments", max_messages=10, wait_time=5):
            print(f"received {message.body_text}")
            client.ack("payments", message)  # the next one of the group is only delivered after this ack
            received += 1
```

#### Rust

```rust
// connectors/rust/client/examples/fifo.rs
use taba_client::{Client, Config, ConsumeOptions, PublishOptions, Recreate, TopicRequest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("TABA_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let mut config = Config::new(url);
    config.token = std::env::var("TABA_TOKEN").ok();
    let client = Client::new(config)?;

    let queue = TopicRequest {
        name: "payments".into(),
        topic_type: "queue".into(),
        fifo: Some(true),
        ..TopicRequest::default()
    };
    client.create_or_update_topic(&queue, Recreate::Never)?;

    // The order holds within a group; the deduplication id makes a repeated publication count once.
    let text = |deduplication_id: &str| PublishOptions {
        content_type: Some("text/plain; charset=utf-8".into()),
        group_id: Some("customer-42".into()),
        deduplication_id: Some(deduplication_id.into()),
        ..PublishOptions::default()
    };
    for (id, body) in [("p1", "debit 10"), ("p2", "credit 5"), ("p3", "debit 3")] {
        client.publish("payments", body.as_bytes(), &text(id))?;
    }
    let again = client.publish("payments", b"debit 10", &text("p1"))?;
    if again.duplicate == Some(true) {
        println!("the repeated publication was recognized as a duplicate");
    }

    let options = ConsumeOptions {
        max_messages: Some(10),
        wait_time: Some(5),
        ..ConsumeOptions::default()
    };
    let mut received = 0;
    while received < 3 {
        for message in client.consume("payments", &options)? {
            println!("received {}", String::from_utf8_lossy(&message.body));
            // The next one of the group is only delivered after this ack.
            client.ack("payments", &message.id, &message.receipt_token)?;
            received += 1;
        }
    }
    Ok(())
}
```

#### Go

```go
// connectors/go/examples/fifo/main.go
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

	_, err = client.CreateOrUpdateTopic(ctx, &taba.TopicRequest{Name: "payments", Type: "queue", Fifo: taba.Bool(true)}, taba.RecreateNever)
	check(err)

	// The order holds within a group; the deduplication id makes a repeated publication count once.
	for _, payment := range [][2]string{{"p1", "debit 10"}, {"p2", "credit 5"}, {"p3", "debit 3"}} {
		_, err = client.PublishText(ctx, "payments", payment[1], &taba.PublishOptions{GroupID: "customer-42", DeduplicationID: payment[0]})
		check(err)
	}
	again, err := client.PublishText(ctx, "payments", "debit 10", &taba.PublishOptions{GroupID: "customer-42", DeduplicationID: "p1"})
	check(err)
	if again.Duplicate != nil && *again.Duplicate {
		fmt.Println("the repeated publication was recognized as a duplicate")
	}

	received := 0
	for received < 3 {
		messages, err := client.Consume(ctx, "payments", &taba.ConsumeOptions{MaxMessages: taba.Int(10), WaitTime: taba.Int(5)})
		check(err)
		for _, message := range messages {
			fmt.Printf("received %s\n", message.BodyText())
			check(client.Ack(ctx, "payments", message)) // the next one of the group is only delivered after this ack
			received++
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
```

#### Ruby

```ruby
# connectors/ruby/examples/fifo.rb
require 'taba'

client = Taba::Client.new(ENV.fetch('TABA_URL', 'http://localhost:8080'), token: ENV['TABA_TOKEN'])

client.create_or_update_topic(Taba::TopicRequest.new(name: 'payments', type: 'queue', fifo: true))

# The order holds within a group; the deduplication id makes a repeated publication count once.
[['p1', 'debit 10'], ['p2', 'credit 5'], ['p3', 'debit 3']].each do |id, body|
  client.publish_text('payments', body, group_id: 'customer-42', deduplication_id: id)
end
again = client.publish_text('payments', 'debit 10', group_id: 'customer-42', deduplication_id: 'p1')
puts 'the repeated publication was recognized as a duplicate' if again.duplicate

received = 0
while received < 3
  client.consume('payments', max_messages: 10, wait_time: 5).each do |message|
    puts "received #{message.body_text}"
    client.ack('payments', message) # the next one of the group is only delivered after this ack
    received += 1
  end
end
```

<!-- /tabs -->

Rode como no [primeiro tutorial](47-tutorial-primeira-aplicacao.md#rodar). A saída, sempre nesta ordem:

```text
the repeated publication was recognized as a duplicate
received debit 10
received credit 5
received debit 3
```

## O que aconteceu

1. A fila é criada com **`fifo: true`** (não dá para mudar depois). Toda publicação nela precisa de um **`groupId`**: aqui, o cliente.
2. Dentro de um grupo, as mensagens são entregues **na ordem em que foram publicadas** e **uma de cada vez**: a próxima só é entregue depois que a anterior é confirmada (ou a invisibilidade dela acaba). Grupos diferentes andam em paralelo, então use um grupo por coisa que precisa de ordem (um cliente, uma conta, um documento), não um para tudo.
3. O **`deduplicationId`** torna uma publicação idempotente: o mesmo id no mesmo grupo, dentro da janela de deduplicação, recebe `duplicate: true` e é guardado uma vez só. Um produtor que não recebeu a resposta (um timeout) pode simplesmente publicar de novo.

## Agora tente

- Publique em dois grupos (`customer-42` e `customer-7`) e consuma com dois programas: cada grupo mantém a sua ordem, e os dois são atendidos ao mesmo tempo.
- Tire o `groupId`: a publicação é recusada com `400 validation.group-id-required`.

## Fontes e provas

- Os programas: `connectors/*/examples/` (fifo), rodados e conferidos por `connectors/examples/run.sh` contra um Taba de um nó.
- Filas FIFO e grupos: [09-topicos.md](09-topicos.md), [12-entrega.md](12-entrega.md) e as garantias em [37-garantias.md](37-garantias.md).

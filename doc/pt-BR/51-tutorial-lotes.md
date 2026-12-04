---
título: "Tutorial: lotes"
resumo: Publicar muitas mensagens numa requisição e confirmar tudo o que um consumo devolveu em outra, com um resultado por item, para cortar o número de chamadas.
tipo: tutorial
status: estável
verificado-em: 2026-12-03 @ a5d95b8
fontes: [connectors/examples/run.sh, connectors/examples/curl/batches.sh, connectors/node/examples/batches.js]
---

# Tutorial: lotes

**O que você vai construir:** dez leituras de sensor publicadas numa chamada e confirmadas numa chamada, em vez de vinte.

**Antes de começar:** o nó e a linguagem preparados em [sua primeira aplicação](47-tutorial-primeira-aplicacao.md).

## O programa

<!-- tabs -->

#### curl

```bash
# connectors/examples/curl/batches.sh
TABA="${TABA_URL:-http://localhost:8080}"
JSON='Content-Type: application/json'

curl -sf -X PUT "$TABA/topics/readings" -H "$JSON" -d '{"type": "queue"}' > /dev/null

# Ten messages in one request; each item has its own result.
items=$(for i in $(seq 1 10); do
  echo "{\"body\": \"reading-$i\", \"contentType\": \"text/plain; charset=utf-8\"}"
done | jq -s .)
reply=$(curl -sf -X POST "$TABA/topics/readings/messages/batch" -H "$JSON" -d "{\"messages\": $items}")
echo "published $(echo "$reply" | jq '[.results[] | select(.status < 300)] | length') messages in one call"

confirmed=0
while [ "$confirmed" -lt 10 ]; do
  reply=$(curl -sf "$TABA/topics/readings/messages?maxMessages=10&waitTime=5")
  count=$(echo "$reply" | jq '.messages | length')
  [ "$count" -gt 0 ] || continue
  # One request confirms all of them.
  acks=$(echo "$reply" | jq '{messages: [.messages[] | {id, receiptToken}]}')
  result=$(curl -sf -X POST "$TABA/topics/readings/messages/ack" -H "$JSON" -d "$acks")
  confirmed=$((confirmed + $(echo "$result" | jq '[.results[] | select(.status < 300)] | length')))
  echo "confirmed $count in one call"
done
echo "all $confirmed confirmed"
```

#### C#

```csharp
// connectors/csharp/examples/Batches.cs
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Taba;

public static class Batches
{
    public static async Task Main()
    {
        var config = new TabaConfig(Environment.GetEnvironmentVariable("TABA_URL") ?? "http://localhost:8080")
        {
            Token = Environment.GetEnvironmentVariable("TABA_TOKEN"),
        };
        using var client = new TabaClient(config);

        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "readings", Type = "queue" });

        // Ten messages in one request; each item has its own result.
        var batch = Enumerable.Range(1, 10).Select(i => BatchMessage.Text($"reading-{i}")).ToList();
        IList<BatchResult> results = await client.PublishBatchAsync("readings", batch);
        Console.WriteLine($"published {results.Count(r => r.IsOk)} messages in one call");

        int confirmed = 0;
        while (confirmed < 10)
        {
            IList<Message> messages = await client.ConsumeAsync("readings", new ConsumeOptions { MaxMessages = 10, WaitTime = 5 });
            if (messages.Count == 0)
            {
                continue;
            }
            IList<BatchResult> acks = await client.AckBatchAsync("readings", messages); // one request for all of them
            confirmed += acks.Count(r => r.IsOk);
            Console.WriteLine($"confirmed {messages.Count} in one call");
        }
        Console.WriteLine($"all {confirmed} confirmed");
    }
}
```

#### Java

```java
// connectors/java/examples/Batches.java
import io.github.rafaelpontani.taba.BatchMessage;
import io.github.rafaelpontani.taba.BatchResult;
import io.github.rafaelpontani.taba.ConsumeOptions;
import io.github.rafaelpontani.taba.Message;
import io.github.rafaelpontani.taba.TabaClient;
import io.github.rafaelpontani.taba.TabaConfig;
import io.github.rafaelpontani.taba.TopicRequest;
import java.util.ArrayList;
import java.util.List;

public class Batches {
    public static void main(String[] args) {
        String url = System.getenv().getOrDefault("TABA_URL", "http://localhost:8080");
        try (TabaClient client = new TabaClient(TabaConfig.of(url).token(System.getenv("TABA_TOKEN")))) {
            client.createOrUpdateTopic(new TopicRequest().name("readings").type("queue"));

            // Ten messages in one request; each item has its own result.
            List<BatchMessage> batch = new ArrayList<>();
            for (int i = 1; i <= 10; i++) {
                batch.add(BatchMessage.text("reading-" + i));
            }
            List<BatchResult> results = client.publishBatch("readings", batch);
            System.out.println("published " + results.stream().filter(BatchResult::isOk).count() + " messages in one call");

            long confirmed = 0;
            while (confirmed < 10) {
                List<Message> messages = client.consume("readings", new ConsumeOptions().maxMessages(10).waitTime(5));
                if (messages.isEmpty()) {
                    continue;
                }
                List<BatchResult> acks = client.ackBatch("readings", messages); // one request for all of them
                confirmed += acks.stream().filter(BatchResult::isOk).count();
                System.out.println("confirmed " + messages.size() + " in one call");
            }
            System.out.println("all " + confirmed + " confirmed");
        }
    }
}
```

#### Node.js

```js
// connectors/node/examples/batches.js
const { TabaClient } = require('taba-client');

async function main() {
  const client = new TabaClient({ baseUrl: process.env.TABA_URL || 'http://localhost:8080', token: process.env.TABA_TOKEN });

  await client.createOrUpdateTopic({ name: 'readings', type: 'queue' });

  // Ten messages in one request; each item has its own result.
  const batch = [];
  for (let i = 1; i <= 10; i++) batch.push({ body: `reading-${i}`, contentType: 'text/plain; charset=utf-8' });
  const results = await client.publishBatch('readings', batch);
  console.log(`published ${results.filter((r) => r.ok).length} messages in one call`);

  let confirmed = 0;
  while (confirmed < 10) {
    const messages = await client.consume('readings', { maxMessages: 10, waitTime: 5 });
    if (messages.length === 0) continue;
    const acks = await client.ackBatch('readings', messages);  // one request for all of them
    confirmed += acks.filter((r) => r.ok).length;
    console.log(`confirmed ${messages.length} in one call`);
  }
  console.log(`all ${confirmed} confirmed`);
  client.close();
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
```

#### Python

```python
# connectors/python/examples/batches.py
import os

from taba import BatchMessage, Client, TopicRequest

with Client(os.environ.get("TABA_URL", "http://localhost:8080"), token=os.environ.get("TABA_TOKEN")) as client:
    client.create_or_update_topic(TopicRequest("readings", "queue"))

    # Ten messages in one request; each item has its own result.
    batch = [BatchMessage(f"reading-{i}", content_type="text/plain; charset=utf-8") for i in range(1, 11)]
    results = client.publish_batch("readings", batch)
    print(f"published {sum(1 for r in results if r.ok)} messages in one call")

    confirmed = 0
    while confirmed < 10:
        messages = client.consume("readings", max_messages=10, wait_time=5)
        if not messages:
            continue
        acks = client.ack_batch("readings", messages)  # one request for all of them
        confirmed += sum(1 for r in acks if r.ok)
        print(f"confirmed {len(messages)} in one call")
    print(f"all {confirmed} confirmed")
```

#### Rust

```rust
// connectors/rust/client/examples/batches.rs
use taba_client::{BatchMessage, Client, Config, ConsumeOptions, Recreate, TopicRequest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("TABA_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let mut config = Config::new(url);
    config.token = std::env::var("TABA_TOKEN").ok();
    let client = Client::new(config)?;

    let queue = TopicRequest {
        name: "readings".into(),
        topic_type: "queue".into(),
        ..TopicRequest::default()
    };
    client.create_or_update_topic(&queue, Recreate::Never)?;

    // Ten messages in one request; each item has its own result.
    let batch: Vec<BatchMessage> = (1..=10)
        .map(|i| BatchMessage {
            content_type: Some("text/plain; charset=utf-8".into()),
            ..BatchMessage::new(format!("reading-{i}"))
        })
        .collect();
    let results = client.publish_batch("readings", &batch)?;
    let published = results.iter().filter(|r| r.is_ok()).count();
    println!("published {published} messages in one call");

    let options = ConsumeOptions {
        max_messages: Some(10),
        wait_time: Some(5),
        ..ConsumeOptions::default()
    };
    let mut confirmed = 0;
    while confirmed < 10 {
        let messages = client.consume("readings", &options)?;
        if messages.is_empty() {
            continue;
        }
        let acks = client.ack_batch("readings", &messages)?; // one request for all of them
        confirmed += acks.iter().filter(|r| r.is_ok()).count();
        println!("confirmed {} in one call", messages.len());
    }
    println!("all {confirmed} confirmed");
    Ok(())
}
```

#### Go

```go
// connectors/go/examples/batches/main.go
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

	_, err = client.CreateOrUpdateTopic(ctx, &taba.TopicRequest{Name: "readings", Type: "queue"}, taba.RecreateNever)
	check(err)

	// Ten messages in one request; each item has its own result.
	var batch []taba.BatchMessage
	for i := 1; i <= 10; i++ {
		batch = append(batch, taba.BatchMessage{Body: []byte(fmt.Sprintf("reading-%d", i)), ContentType: "text/plain; charset=utf-8"})
	}
	results, err := client.PublishBatch(ctx, "readings", batch)
	check(err)
	fmt.Printf("published %d messages in one call\n", countOK(results))

	confirmed := 0
	for confirmed < 10 {
		messages, err := client.Consume(ctx, "readings", &taba.ConsumeOptions{MaxMessages: taba.Int(10), WaitTime: taba.Int(5)})
		check(err)
		if len(messages) == 0 {
			continue
		}
		acks, err := client.AckBatch(ctx, "readings", messages) // one request for all of them
		check(err)
		confirmed += countOK(acks)
		fmt.Printf("confirmed %d in one call\n", len(messages))
	}
	fmt.Printf("all %d confirmed\n", confirmed)
}

func countOK(results []taba.BatchResult) int {
	n := 0
	for _, r := range results {
		if r.OK() {
			n++
		}
	}
	return n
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
```

#### Ruby

```ruby
# connectors/ruby/examples/batches.rb
require 'taba'

client = Taba::Client.new(ENV.fetch('TABA_URL', 'http://localhost:8080'), token: ENV['TABA_TOKEN'])

client.create_or_update_topic(Taba::TopicRequest.new(name: 'readings', type: 'queue'))

# Ten messages in one request; each item has its own result.
batch = (1..10).map { |i| Taba::BatchMessage.new("reading-#{i}", content_type: 'text/plain; charset=utf-8') }
results = client.publish_batch('readings', batch)
puts "published #{results.count(&:ok?)} messages in one call"

confirmed = 0
while confirmed < 10
  messages = client.consume('readings', max_messages: 10, wait_time: 5)
  next if messages.empty?
  acks = client.ack_batch('readings', messages) # one request for all of them
  confirmed += acks.count(&:ok?)
  puts "confirmed #{messages.size} in one call"
end
puts "all #{confirmed} confirmed"
```

<!-- /tabs -->

Rode como no [primeiro tutorial](47-tutorial-primeira-aplicacao.md#rodar). A saída (o consumo pode devolver as dez em mais de uma chamada):

```text
published 10 messages in one call
confirmed 10 in one call
all 10 confirmed
```

## O que aconteceu

1. **`publishBatch`** (`POST …/messages/batch`) publica até 1000 mensagens numa requisição. Cada item passa pelo mesmo caminho de uma publicação avulsa e recebe **o seu próprio resultado**, em ordem: um item que falha não desfaz os outros e não lança erro, então olhe cada resultado.
2. **`consume`** já devolve até `maxMessages` mensagens numa chamada.
3. **`ackBatch`** (`POST …/messages/ack`) confirma todas numa requisição, de novo com um resultado por item. O `changeVisibilityBatch` faz o mesmo com a invisibilidade.

Lotes cortam o custo das chamadas, não o trabalho de cada mensagem: cada uma continua replicada, entregue e confirmada por si ([16-api-cliente.md](16-api-cliente.md#mensagens-em-lote-post-messagesbatch-ack-e-visibility)).

## Agora tente

- Publique 2000 mensagens num lote: a requisição inteira é recusada (`400 validation.out-of-range`), porque o limite é `api.batch.max-messages`.
- Ponha no lote um item com um content type inválido: só esse item falha.

## Fontes e provas

- Os programas: `connectors/*/examples/` (batches), rodados e conferidos por `connectors/examples/run.sh` contra um Taba de um nó.
- As rotas em lote e os seus limites: [16-api-cliente.md](16-api-cliente.md#mensagens-em-lote-post-messagesbatch-ack-e-visibility).

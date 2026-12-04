---
título: "Tutorial: publicar uma vez, entregar a muitos (pub/sub)"
resumo: Um tópico distribuidor copia cada publicação para toda fila cujo nome começa com o seu prefixo, então cada sistema que quer um evento tem a sua própria fila.
tipo: tutorial
status: estável
verificado-em: 2026-12-03 @ a5d95b8
fontes: [connectors/examples/run.sh, connectors/examples/curl/pub-sub.sh, connectors/node/examples/pub-sub.js]
---

# Tutorial: publicar uma vez, entregar a muitos (pub/sub)

**O que você vai construir:** um evento `order-created` que o faturamento e a expedição recebem, cada um na sua fila, a partir de uma única publicação.

**Antes de começar:** o nó e a linguagem preparados em [sua primeira aplicação](47-tutorial-primeira-aplicacao.md).

## O programa

<!-- tabs -->

#### curl

```bash
# connectors/examples/curl/pub-sub.sh
TABA="${TABA_URL:-http://localhost:8080}"
JSON='Content-Type: application/json'

# One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
curl -sf -X PUT "$TABA/topics/events-billing" -H "$JSON" -d '{"type": "queue"}' > /dev/null
curl -sf -X PUT "$TABA/topics/events-shipping" -H "$JSON" -d '{"type": "queue"}' > /dev/null
curl -sf -X PUT "$TABA/topics/events" -H "$JSON" -d '{"type": "distributor", "prefixes": ["events-"]}' > /dev/null

reply=$(curl -sf -X POST "$TABA/topics/events/messages" -H "$JSON" -d '{"event": "order-created", "order": 9001}')
echo "copied to $(echo "$reply" | jq .matched) queues"

for queue in events-billing events-shipping; do
  reply=$(curl -sf "$TABA/topics/$queue/messages?waitTime=5")
  echo "$queue got $(echo "$reply" | jq -c '.messages[0].body')"
  id=$(echo "$reply" | jq -r '.messages[0].id')
  receipt=$(echo "$reply" | jq -r '.messages[0].receiptToken')
  curl -sf -X DELETE "$TABA/topics/$queue/messages/$id?receiptToken=$receipt"
done
```

#### C#

```csharp
// connectors/csharp/examples/PubSub.cs
using System;
using System.Threading.Tasks;
using Taba;

public static class PubSub
{
    public static async Task Main()
    {
        var config = new TabaConfig(Environment.GetEnvironmentVariable("TABA_URL") ?? "http://localhost:8080")
        {
            Token = Environment.GetEnvironmentVariable("TABA_TOKEN"),
        };
        using var client = new TabaClient(config);

        // One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "events-billing", Type = "queue" });
        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "events-shipping", Type = "queue" });
        await client.CreateOrUpdateTopicAsync(new TopicRequest { Name = "events", Type = "distributor", Prefixes = new[] { "events-" } });

        PublishResponse published = await client.PublishJsonAsync("events", new { @event = "order-created", order = 9001 });
        Console.WriteLine($"copied to {published.Matched} queues");

        foreach (string queue in new[] { "events-billing", "events-shipping" })
        {
            foreach (Message message in await client.ConsumeAsync(queue, new ConsumeOptions { WaitTime = 5 }))
            {
                Console.WriteLine($"{queue} got {message.BodyText}");
                await client.AckAsync(queue, message);
            }
        }
    }
}
```

#### Java

```java
// connectors/java/examples/PubSub.java
import io.github.rafaelpontani.taba.ConsumeOptions;
import io.github.rafaelpontani.taba.Message;
import io.github.rafaelpontani.taba.PublishResponse;
import io.github.rafaelpontani.taba.TabaClient;
import io.github.rafaelpontani.taba.TabaConfig;
import io.github.rafaelpontani.taba.TopicRequest;
import java.util.Arrays;

public class PubSub {
    public static void main(String[] args) {
        String url = System.getenv().getOrDefault("TABA_URL", "http://localhost:8080");
        try (TabaClient client = new TabaClient(TabaConfig.of(url).token(System.getenv("TABA_TOKEN")))) {
            // One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
            client.createOrUpdateTopic(new TopicRequest().name("events-billing").type("queue"));
            client.createOrUpdateTopic(new TopicRequest().name("events-shipping").type("queue"));
            client.createOrUpdateTopic(new TopicRequest().name("events").type("distributor").prefixes(Arrays.asList("events-")));

            PublishResponse published = client.publishRawJson("events", "{\"event\": \"order-created\", \"order\": 9001}");
            System.out.println("copied to " + published.getMatched() + " queues");

            for (String queue : new String[] {"events-billing", "events-shipping"}) {
                for (Message message : client.consume(queue, new ConsumeOptions().waitTime(5))) {
                    System.out.println(queue + " got " + message.getBodyText());
                    client.ack(queue, message);
                }
            }
        }
    }
}
```

#### Node.js

```js
// connectors/node/examples/pub-sub.js
const { TabaClient } = require('taba-client');

async function main() {
  const client = new TabaClient({ baseUrl: process.env.TABA_URL || 'http://localhost:8080', token: process.env.TABA_TOKEN });

  // One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
  await client.createOrUpdateTopic({ name: 'events-billing', type: 'queue' });
  await client.createOrUpdateTopic({ name: 'events-shipping', type: 'queue' });
  await client.createOrUpdateTopic({ name: 'events', type: 'distributor', prefixes: ['events-'] });

  const published = await client.publishJson('events', { event: 'order-created', order: 9001 });
  console.log(`copied to ${published.matched} queues`);

  for (const queue of ['events-billing', 'events-shipping']) {
    for (const message of await client.consume(queue, { waitTime: 5 })) {
      console.log(`${queue} got ${message.bodyText}`);
      await client.ack(queue, message);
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
# connectors/python/examples/pub_sub.py
import os

from taba import Client, TopicRequest

with Client(os.environ.get("TABA_URL", "http://localhost:8080"), token=os.environ.get("TABA_TOKEN")) as client:
    # One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
    client.create_or_update_topic(TopicRequest("events-billing", "queue"))
    client.create_or_update_topic(TopicRequest("events-shipping", "queue"))
    client.create_or_update_topic(TopicRequest("events", "distributor", prefixes=["events-"]))

    published = client.publish_json("events", {"event": "order-created", "order": 9001})
    print(f"copied to {published.matched} queues")

    for queue in ["events-billing", "events-shipping"]:
        for message in client.consume(queue, wait_time=5):
            print(f"{queue} got {message.body_text}")
            client.ack(queue, message)
```

#### Rust

```rust
// connectors/rust/client/examples/pub_sub.rs
use taba_client::{Client, Config, ConsumeOptions, Recreate, TopicRequest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("TABA_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let mut config = Config::new(url);
    config.token = std::env::var("TABA_TOKEN").ok();
    let client = Client::new(config)?;

    // One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
    let topic = |name: &str, topic_type: &str, prefixes: &[&str]| TopicRequest {
        name: name.into(),
        topic_type: topic_type.into(),
        prefixes: prefixes.iter().map(|p| p.to_string()).collect(),
        ..TopicRequest::default()
    };
    client.create_or_update_topic(&topic("events-billing", "queue", &[]), Recreate::Never)?;
    client.create_or_update_topic(&topic("events-shipping", "queue", &[]), Recreate::Never)?;
    client.create_or_update_topic(
        &topic("events", "distributor", &["events-"]),
        Recreate::Never,
    )?;

    let published =
        client.publish_json("events", r#"{"event": "order-created", "order": 9001}"#)?;
    println!("copied to {} queues", published.matched.unwrap_or(0));

    let options = ConsumeOptions {
        wait_time: Some(5),
        ..ConsumeOptions::default()
    };
    for queue in ["events-billing", "events-shipping"] {
        for message in client.consume(queue, &options)? {
            println!("{queue} got {}", String::from_utf8_lossy(&message.body));
            client.ack(queue, &message.id, &message.receipt_token)?;
        }
    }
    Ok(())
}
```

#### Go

```go
// connectors/go/examples/pub-sub/main.go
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

	// One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
	for _, topic := range []*taba.TopicRequest{
		{Name: "events-billing", Type: "queue"},
		{Name: "events-shipping", Type: "queue"},
		{Name: "events", Type: "distributor", Prefixes: []string{"events-"}},
	} {
		_, err = client.CreateOrUpdateTopic(ctx, topic, taba.RecreateNever)
		check(err)
	}

	published, err := client.PublishJSON(ctx, "events", map[string]interface{}{"event": "order-created", "order": 9001})
	check(err)
	fmt.Printf("copied to %d queues\n", *published.Matched)

	for _, queue := range []string{"events-billing", "events-shipping"} {
		messages, err := client.Consume(ctx, queue, &taba.ConsumeOptions{WaitTime: taba.Int(5)})
		check(err)
		for _, message := range messages {
			fmt.Printf("%s got %s\n", queue, message.BodyText())
			check(client.Ack(ctx, queue, message))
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
```

#### Ruby

```ruby
# connectors/ruby/examples/pub_sub.rb
require 'taba'

client = Taba::Client.new(ENV.fetch('TABA_URL', 'http://localhost:8080'), token: ENV['TABA_TOKEN'])

# One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
client.create_or_update_topic(Taba::TopicRequest.new(name: 'events-billing', type: 'queue'))
client.create_or_update_topic(Taba::TopicRequest.new(name: 'events-shipping', type: 'queue'))
client.create_or_update_topic(Taba::TopicRequest.new(name: 'events', type: 'distributor', prefixes: ['events-']))

published = client.publish_json('events', event: 'order-created', order: 9001)
puts "copied to #{published.matched} queues"

%w[events-billing events-shipping].each do |queue|
  client.consume(queue, wait_time: 5).each do |message|
    puts "#{queue} got #{message.body_text}"
    client.ack(queue, message)
  end
end
```

<!-- /tabs -->

Rode como no [primeiro tutorial](47-tutorial-primeira-aplicacao.md#rodar). A saída:

```text
copied to 2 queues
events-billing got {"event": "order-created", "order": 9001}
events-shipping got {"event": "order-created", "order": 9001}
```

## O que aconteceu

1. `events` é um **distribuidor**: não guarda nada e nunca é consumido. O prefixo `events-` diz para onde vão as publicações dele.
2. Publicar nele faz **uma cópia independente por fila** cujo nome começa com o prefixo, cada uma com o seu `id`; a resposta diz quantas filas casaram (`matched`).
3. Cada sistema consome e confirma **a sua cópia** no seu ritmo: um faturamento lento não segura a expedição, e uma falha num não faz o outro receber o evento duas vezes.

As filas são casadas **no momento da publicação**: uma fila criada depois recebe só o que for publicado depois dela. Um distribuidor também pode rotear por chave ou por cabeçalhos para alvos exatos, que é como o gateway AMQP mapeia as exchanges do RabbitMQ ([09-topicos.md](09-topicos.md#alvos-exatos-de-um-distribuidor)).

## Agora tente

- Crie uma terceira fila, `events-audit`, e publique de novo: ela recebe os próximos eventos sem mudar nada no publicador.
- Publique num distribuidor cujo prefixo não casa com nenhuma fila: a resposta é `matched: 0`, não um erro.

## Fontes e provas

- Os programas: `connectors/*/examples/` (pub-sub), rodados e conferidos por `connectors/examples/run.sh` contra um Taba de um nó.
- O distribuidor: [09-topicos.md](09-topicos.md#distribuidor-dt) e [10-publicacao.md](10-publicacao.md).

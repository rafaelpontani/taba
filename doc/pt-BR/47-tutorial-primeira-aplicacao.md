---
título: "Tutorial: sua primeira aplicação"
resumo: Criar uma fila, publicar uma mensagem, consumi-la e confirmá-la (ack), em curl ou em qualquer um dos oito conectores, com um programa que roda como é mostrado.
tipo: tutorial
status: estável
verificado-em: 2026-12-03 @ a5d95b8
fontes: [connectors/examples/run.sh, connectors/examples/curl/first-app.sh, connectors/node/examples/first-app.js, connectors/python/examples/first_app.py]
---

# Tutorial: sua primeira aplicação

**O que você vai construir:** um programa que declara uma fila chamada `orders`, publica um pedido nela, pega o pedido de volta e o confirma. São os quatro movimentos de toda aplicação que usa uma fila, e os outros tutoriais partem deles.

**Antes de começar:** um nó do Taba em `localhost:8080`. O mais rápido é um contêiner ([Instalar localmente](42-instalacao-local.md#a-um-nó-com-docker)):

```bash
docker run -d --name taba-dev -p 8080:8080 -p 9090:9090 -e TABA_REPLICATION_FACTOR=1 rafaelpontani/taba
```

Os programas leem o endereço de `TABA_URL` (padrão `http://localhost:8080`) e um token de `TABA_TOKEN` quando o nó pede um (um cluster: [Instalar no Kubernetes](43-instalacao-kubernetes.md#tokens)). O código e os comentários dos programas ficam em inglês, como todo código do repositório.

## O programa

Escolha a sua linguagem; a escolha fica lembrada nas próximas páginas.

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

## Rodar

<!-- tabs -->

#### curl

```bash
bash first-app.sh          # precisa de curl e jq
```

#### C#

```bash
dotnet new console -o FirstApp && cd FirstApp
dotnet add package Taba.Client
# troque o Program.cs pelo programa acima, e então:
dotnet run
```

#### Java

```bash
# o Java 11 ou mais novo roda um arquivo só; o jar é io.github.rafaelpontani:taba-client (Maven Central)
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
# troque o src/main.rs pelo programa acima, e então:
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
# o conector ainda não está no Packagist: um repositório "package" do Composer com o arquivo da Release
# (taba-client-php-<v>.zip), ou descompacte-o e use src/autoload.php no lugar de vendor/autoload.php
php first-app.php
```

#### Ruby

```bash
gem install taba-client
ruby first_app.rb
```

<!-- /tabs -->

A saída é parecida com esta (os ids mudam a cada execução):

```text
published 01a23bc0-937e-7324-b692-d966599f41b0
received {"order": 9001} (delivery 1)
confirmed
```

## O que aconteceu

1. **Declarar a fila** (`PUT /topics/orders`) a cria na primeira vez e não muda nada depois, então o programa pode rodar de novo e de novo. O `createTopic` (`POST /topics`) falharia na segunda vez com `409 topic.already-exists`.
2. **Publicar** só responde quando a mensagem está segura: num cluster, quando um quórum de nós tem uma cópia. A resposta traz o `id` da mensagem.
3. **Consumir** espera até 5 segundos por uma mensagem (long polling), em vez de perguntar de novo e de novo. A mensagem vem com um `receiptToken` e fica **invisível** para qualquer outro consumidor por 120 segundos.
4. **Confirmar** (ack) com o `receiptToken` a apaga. Sem o ack, a mensagem volta para a fila quando os 120 segundos acabam, com `deliveryCount` 2: se o seu programa morrer no meio, nada se perde ([12-entrega.md](12-entrega.md)).

## Agora tente

- Comente o ack e rode o programa duas vezes: a segunda execução recebe de novo a mensagem da primeira, quando a invisibilidade dela acaba.
- Rode dois consumidores ao mesmo tempo: cada mensagem vai para só um deles. O próximo tutorial, [uma fila de trabalho](48-tutorial-fila-de-trabalho.md), parte disso.
- Olhe a fila pela linha de comando: `taba-cli topic get orders` ([20-cli.md](20-cli.md)).

## Fontes e provas

- Os programas são os arquivos em `connectors/*/examples/` (e `connectors/examples/curl/`); `connectors/examples/run.sh` roda cada um deles contra um Taba de um nó, no contêiner do runtime mais antigo suportado de cada linguagem, e confere a saída acima. A verificação do site (`site/scripts/check-examples.mjs`) falha quando a página mostra outra coisa que não o arquivo.
- As rotas: [16-api-cliente.md](16-api-cliente.md); os conectores e a instalação: [21-conectores.md](21-conectores.md).

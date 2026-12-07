---
título: Configurar
resumo: Onde fica a configuração de um nó (arquivo, variáveis de ambiente, o config do chart), as chaves que quase todo mundo ajusta e receitas curtas - tokens, backup em S3, os gateways SQS/SNS, AMQP e Kafka e métricas por OTLP.
tipo: guia
status: estável
verificado-em: 2026-12-07 @ feed895
fontes: [crates/taba-node/src/config/params/mod.rs, crates/taba-node/src/config/mod.rs, deploy/helm/taba/values.yaml]
---

# Configurar

Um nó funciona sem nenhuma configuração: toda chave tem um padrão. Esta página mostra onde mudar o que você muda e as chaves que quase todo mundo ajusta; a tabela completa, com cada padrão e cada validação de partida, é a [22-configuracao.md](22-configuracao.md).

## Onde fica a configuração

As mesmas chaves, em três lugares. Vale a mais alta: **variável de ambiente** → **arquivo** → **padrão**.

| Onde | Como | Bom para |
|---|---|---|
| Arquivo `taba.yml` | Cada ponto da chave é um nível (`cluster.entry-address` → `cluster:` / `entry-address:`). Caminho: `--config <arquivo>` ou `TABA_CONFIG_FILE`; padrão `/etc/taba/taba.yml` | A configuração inteira, versionada |
| Variável de ambiente | `TABA_` + a chave em maiúsculas, `.` e `-` viram `_` (`cluster.entry-address` → `TABA_CLUSTER_ENTRY_ADDRESS`) | O que muda por ambiente, e segredos |
| Chart Helm | Em `config` nos valores (`config.message.max-bytes`), escrito no `taba.yml` do nó | Kubernetes ([34-chart-helm.md](34-chart-helm.md#configuração-do-nó-config)) |

```yaml
# taba.yml
cluster:
  entry-address: taba-lb.internal:8081
message:
  max-bytes: 1MB
retention:
  ttl:
    default: 7d
```

```bash
TABA_CLUSTER_ENTRY_ADDRESS=taba-lb.internal:8081 TABA_MESSAGE_MAX_BYTES=1MB TABA_RETENTION_TTL_DEFAULT=7d taba
```

Toda duração leva unidade (`30s`, `7d`; um `60` sozinho é recusado) e tamanhos usam `KB`, `MB`, `GB`. Uma chave que não existe no arquivo **impede a partida**, com o nome na mensagem, então um erro de digitação nunca passa despercebido.

## As chaves que quase todo mundo ajusta

| Chave | Padrão | Para quê |
|---|---|---|
| `api.port`, `operations.port`, `cluster.port` | `8080`, `9090`, `8081` | A API de cliente, a API de operação (saúde, métricas) e o canal entre os nós |
| `storage.dir` | `/var/lib/taba` | O disco do nó |
| `memory.limit` | nenhum | Acima dele, as mensagens esperam no disco em vez da memória |
| `replication.factor` | `3` | Cópias de cada mensagem; `1` é o perfil de desenvolvimento |
| `cluster.entry-address` | nenhum | O endereço em que qualquer nó do cluster responde (um balanceador na porta do cluster) |
| `message.max-bytes` | `5MB` | O maior corpo |
| `delivery.visibility-timeout.default` | `120s` | Quanto tempo uma mensagem consumida fica escondida antes de voltar |
| `retention.ttl.default`, `retention.max-deliveries.default` | `14d`, `10` | Quanto tempo uma mensagem vive, e quantas entregas antes da fila de dead-letter |
| `drain.timeout` | `25s` | Quanto tempo um nó que está parando tem para entregar as mensagens |

Os tópicos podem mudar a retenção, as entregas e o tamanho do corpo um a um ([09-topicos.md](09-topicos.md)).

## Receitas

### Tokens

A autenticação liga sozinha quando o nó tem um token raiz (`auth.enabled: auto`): o cluster criado pelo `taba init`, o Compose e o chart têm um. O token raiz cria tokens `admin`, e esses criam os tokens das aplicações, cada um com as suas permissões e prefixos de nome ([14-seguranca.md](14-seguranca.md#autenticação-por-token-api-de-cliente)):

```bash
taba-cli token create --name pedidos-app --permission publish,consume --prefix pedidos- --token-only
```

### Backup em S3

Backup contínuo de cada mensagem e definição num bucket (AWS S3, SeaweedFS, MinIO, Ceph...). É o que torna seguro parar o cluster inteiro, ou rodar sem disco permanente ([33-backup-s3.md](33-backup-s3.md#configuração)):

```yaml
backup:
  s3:
    bucket: taba-backup
    region: us-east-1
```

Na AWS as credenciais vêm da cadeia padrão (variáveis, perfil, papel). Com SeaweedFS, MinIO ou outro S3 compatível, acrescente `backup.s3.endpoint`, `access-key` e `secret-key`. O S3 precisa honrar escritas condicionais (o Garage não honra). No Kubernetes, `backup.s3.*` no chart ([34-chart-helm.md](34-chart-helm.md#backup-em-s3-doc-33)).

### Aplicações escritas para SQS, SNS, RabbitMQ ou Kafka

Os gateways atendem os SDKs da AWS (SQS e SNS, porta 9324), os clientes RabbitMQ (AMQP 0-9-1, porta 5672) e os clientes Kafka (porta 9092, sobre os [tópicos stream](53-streams.md)) sobre as mesmas mensagens ([39-gateway.md](39-gateway.md)):

```bash
TABA_GATEWAY_SQS_ENABLED=true TABA_GATEWAY_SNS_ENABLED=true TABA_GATEWAY_AMQP_ENABLED=true taba
```

O gateway Kafka precisa também do endereço que os clientes alcançam (o balanceador na frente dos nós), porque todo nó o informa como o único broker; o cliente se autentica com SASL/PLAIN e um token do Taba ([39-gateway.md](39-gateway.md#kafka)):

```bash
TABA_GATEWAY_KAFKA_ENABLED=true TABA_GATEWAY_KAFKA_ADVERTISED_ADDRESS=taba.example.com:9092 taba
```

O tutorial [Vindo do SQS e do RabbitMQ](52-tutorial-vindo-do-sqs-e-rabbitmq.md) mostra a mudança do lado da aplicação.

### Métricas

O Prometheus lê `GET /metrics` na porta de operação; o OTLP (métricas, traces e logs) liga com as variáveis padrão ([13-observabilidade.md](13-observabilidade.md)):

```bash
OTEL_EXPORTER_OTLP_ENDPOINT=http://collector:4317 taba
```

## Fontes e provas

- `crates/taba-node/src/config/params/mod.rs` é a tabela de chaves e padrões; `crates/taba-node/src/config/mod.rs` lê o arquivo e as variáveis e recusa chaves desconhecidas. Um teste confere que toda chave da tabela é lida.
- O chart escreve `config` no `taba.yml` do nó (`deploy/helm/taba/values.yaml`, [34-chart-helm.md](34-chart-helm.md)).

# Taba (AMQP)

Imagem: a mesma de `taba` (a do commit atual ou a de `--taba-image`), com `gateway.amqp.enabled`. Um nó, fator 1, sem
TLS. Driver: o de RabbitMQ do OMB, **sem alteração** (exchange `fanout` por tópico, uma fila `quorum` por assinatura,
publisher confirms), com o token de desenvolvimento como senha. A diferença para `taba` é o custo da tradução do
gateway (doc 39); a comparação com `rabbitmq`, nos mesmos limites, é o critério de desempenho do gateway (doc 38).

- `default`: `storage.db.synchronous=NORMAL`, sem limite de memória.
- `fsync`: `storage.db.synchronous=FULL` e `memory.limit=64MB` (o excesso vai para o disco).

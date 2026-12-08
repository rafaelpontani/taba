---
título: Arquitetura resumida
resumo: O Taba numa página - nós iguais sem coordenador, tópicos colocados por um anel de hash, qualquer nó atende, uma mensagem só é confirmada quando um quórum a tem, e o cluster se recupera sozinho.
tipo: explicação
status: estável
verificado-em: 2026-12-07 @ feed895
fontes: [crates/taba-node/src/cluster, crates/taba-node/src/engine, doc/diagrams/source/architecture-in-brief.json]
---

# Arquitetura resumida

![O Taba em resumo: as aplicações chamam qualquer nó por um balanceador; o nó passa a chamada ao dono do tópico, que copia a mensagem para outros nós e, opcionalmente, para um bucket S3](../diagrams/img/pt-BR/architecture-in-brief.svg)

**1. Todos os nós são iguais.** Um cluster é três ou mais cópias do mesmo programa, da mesma imagem. Não há líder, coordenador, banco ou broker à parte: cada nó conhece os outros e a lista de tópicos ([07-cluster.md](07-cluster.md)).

**2. Cada tópico mora em alguns nós.** Um anel de hash leva o nome de um tópico aos nós que o guardam, um primário e as réplicas (três cópias por padrão). Acrescentar um nó move só a parte que ele assume ([06-anel-e-replicacao.md](06-anel-e-replicacao.md)).

**3. Qualquer nó atende.** Uma aplicação fala com o nó que o balanceador escolher, por HTTP (ou pelos gateways SQS, SNS, AMQP 0-9-1 e Kafka). Esse nó encaminha a chamada ao dono do tópico e devolve a resposta: a aplicação nunca precisa saber onde mora um tópico ([04-arquitetura.md](04-arquitetura.md)).

**4. Uma mensagem só é confirmada quando está segura.** Uma publicação é respondida depois que um quórum de cópias a tem, e uma mensagem consumida fica escondida até o ack, voltando se o consumidor sumir. O que foi confirmado sobrevive à perda de um nó ([37-garantias.md](37-garantias.md)).

**5. O cluster se recupera sozinho.** Quando um nó para de responder, os outros votam a saída dele e servem os tópicos dele a partir das cópias; quando ele volta, entra como nó novo e sincroniza. Um nó que sai de propósito primeiro entrega o que guarda. Com o backup em S3 opcional, até uma parada do cluster inteiro mantém as mensagens ([33-backup-s3.md](33-backup-s3.md)).

## Para ir além

- O vocabulário numa página: [03-conceitos.md](03-conceitos.md) e o [glossário](28-glossario.md).
- Dentro de um nó (camadas e módulos): [04-arquitetura.md](04-arquitetura.md).
- Onde mora cada mensagem: [06-anel-e-replicacao.md](06-anel-e-replicacao.md) e [08-armazenamento.md](08-armazenamento.md).
- Entrada, falhas, votações e drain: [07-cluster.md](07-cluster.md).
- O que é garantido, e o que não é: [37-garantias.md](37-garantias.md).

## Fontes e provas

- O cluster (tabela de membros, votações, drain, sincronização): `crates/taba-node/src/cluster`; o motor de mensagens (publicação, entrega, quórum): `crates/taba-node/src/engine`.
- O diagrama: `doc/diagrams/source/architecture-in-brief.json` (Archify), gerado por `doc/diagrams/scripts/generate.sh`.
- Cada afirmação é o resumo do documento ligado, que tem as suas próprias fontes e testes.

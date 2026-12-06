# Kafka

Imagem `apache/kafka:3.8.0`, KRaft, um nó com fator 1, ou três nós (`compose-cluster.yml`) com fator 3 e `min.insync.replicas=2`. Driver `kafka` do OMB com `acks=all`.

- `default`: sem fsync por mensagem.
- `fsync`: `flush.messages=1` e `flush.ms=0` no tópico.

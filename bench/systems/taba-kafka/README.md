# Taba (Kafka)

Image: the one of the current commit (`docker build` at the root) or the one given with `--taba-image`. Taba through
its Kafka gateway, over stream topics, measured with the OMB Kafka driver, the same that measures Apache Kafka
(`acks=all`, `linger.ms=1`, manual commit). One node with factor 1, or three nodes with factor 3 behind an HAProxy.

- `default`: no periodic fsync; durability by the replicas, as in Kafka.
- `fsync`: `stream.flush.interval=10ms`. A stream has no fsync per message, so this column is **not** comparable
  with Kafka's `flush.messages=1`.

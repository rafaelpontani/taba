# taba-cli: the command line and terminal UI of Taba

`taba-cli` is the client command line of [Taba](https://hub.docker.com/r/rafaelpontani/taba), a self-hosted messaging cluster that serves queues, FIFO queues, pub/sub and Kafka-style streams. It covers two jobs:

- **Commands:** create and inspect topics (queues, FIFO, distributors and streams), publish, consume, manage tokens, and check the health of the cluster and of each node.
- **A full-screen terminal UI (`taba-cli tui`):** cluster health, nodes, topics, queue charts and the gateways of each node. Streams are browsed like in a Kafka UI:
  - a partition, newest first and live, with the time each record was published;
  - go to an offset, a key or a moment, and filter by a text;
  - a consumer group as a reference, with its lag and the records it has not processed yet;
  - move a consumer group to another position.

```bash
docker run --rm -e TABA_CLI_URL=http://host.docker.internal:8080 rafaelpontani/taba-cli topic list
docker run --rm -it -e TABA_CLI_URL=http://host.docker.internal:8080 -e TABA_CLI_TOKEN=<token> rafaelpontani/taba-cli tui
```

The same binary is on crates.io (`cargo install taba-cli`) and in the GitHub Releases, for Linux, macOS and Windows ([install](https://github.com/rafaelpontani/taba/blob/main/doc/en-US/20-cli.md#install-and-upgrade)).

- Command line: https://github.com/rafaelpontani/taba/blob/main/doc/en-US/20-cli.md
- Terminal UI: https://github.com/rafaelpontani/taba/blob/main/doc/en-US/20b-cli-ui.md
- Documentation: https://rafaelpontani.github.io/taba/

Licensed under Apache-2.0.

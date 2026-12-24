---
title: Install locally (developers)
summary: Run Taba on your machine to develop against it - one node with Docker, the three-node cluster with Docker Compose, or built from the source - plus taba-cli, and how to check it and clean up.
type: guide
status: stable
verified-on: 2026-12-24
sources: [docker-compose.yml, docker-compose.dev.yml, Dockerfile, scripts/install-cli.sh, scripts/install-cli.ps1, connectors/examples/run.sh]
---

# Install locally (developers)

Three ways to have Taba on your machine, from the lightest to the closest to production. Pick one; the [tutorials](47-tutorial-first-app.md) work with any of them.

| Way | What you get | When |
|---|---|---|
| **A. One node with Docker** | One process, no replicas, no authentication | Write and test an application |
| **B. Three nodes with Docker Compose** | A real cluster: replication, failures, the root token | See the cluster at work, test what depends on it |
| **C. From the source** | The `taba` binary you built | Change Taba itself |

## A. One node with Docker

```bash
docker run -d --name taba-dev -p 8080:8080 -p 9090:9090 -e TABA_REPLICATION_FACTOR=1 rafaelpontani/taba
```

`TABA_REPLICATION_FACTOR=1` is the **one-node profile**: a cluster of one, with the same code path as production but no copies on other nodes, so losing the container loses the messages ([07-cluster.md](07-cluster.md#8-cluster-size-and-the-one-node-profile)). With no root token there is **no authentication**: never expose this node to a network.

- `8080` is the **client API**, the one applications, the connectors and `taba-cli` use.
- `9090` is the **operations API** (health and metrics), for probes and collectors.

Check that it is up:

```bash
curl -s localhost:9090/health/ready      # {"health":"ready"}
```

The tutorials' programs run against exactly this node (`connectors/examples/run.sh` starts it the same way).

## B. Three nodes with Docker Compose

From a clone of the repository:

```bash
git clone https://github.com/rafaelpontani/taba && cd taba
docker compose up -d                       # pulls the public images and starts everything
docker compose ps                          # the three nodes become "healthy" once synchronized
docker compose run --rm taba-cli cluster status -o table
```

Compose creates the cluster certificate and the **root token** once (the `init` service), starts `taba-0`, which forms the cluster, and two more nodes that join it, behind an HAProxy on port `8080`. The API now asks for a token:

```bash
docker compose run --rm --entrypoint cat taba-cli /secrets/root-token   # Authorization: Bearer <this>
```

To build the images from your clone instead of pulling them, add the development override: `docker compose -f docker-compose.yml -f docker-compose.dev.yml up --build -d`. How to bring nodes down and watch the cluster react is in [02-quick-start.md](02-quick-start.md#bring-a-node-down-and-watch-the-cluster-react).

## C. From the source

The server is one Rust crate; building it needs Rust (stable) and a C compiler for the bundled SQLite ([05-dependencies.md](05-dependencies.md)).

```bash
cargo build --release                      # target/release/taba
mkdir -p /tmp/taba-dev/taba                # the data folder must end in "taba"
TABA_REPLICATION_FACTOR=1 TABA_STORAGE_DIR=/tmp/taba-dev/taba ./target/release/taba
```

## The command line, `taba-cli`

`taba-cli` manages topics, publishes, consumes and shows the cluster, with a full-screen terminal interface ([20-cli.md](20-cli.md), [20b-cli-ui.md](20b-cli-ui.md)).

```bash
# Linux, macOS, Git Bash. It checks the SHA256 of the Release binary.
curl -fsSL https://raw.githubusercontent.com/rafaelpontani/taba/main/scripts/install-cli.sh | sh
# Windows (PowerShell): powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/rafaelpontani/taba/main/scripts/install-cli.ps1 | iex"
# later, to update it: taba-cli upgrade
# or, with Rust: cargo install taba-cli
# or, with nothing installed: docker run --rm -e TABA_CLI_URL=http://host.docker.internal:8080 rafaelpontani/taba-cli topic list

taba-cli topic create orders --type queue
echo '{"order": 9001}' | taba-cli publish orders --stdin
taba-cli consume orders --wait 5 --ack
```

It uses `http://127.0.0.1:8080` with no token by default; `TABA_CLI_URL` and `TABA_CLI_TOKEN` point it elsewhere.

## A client in your language

The connectors (C#, Java, Node.js, Python, Rust, Go, PHP, Ruby) have no dependencies and the same nine operations; how to install each one is in [21-connectors.md](21-connectors.md). Next: [your first application](47-tutorial-first-app.md).

## Stop and clean up

```bash
docker rm -f taba-dev                      # A: deletes the node and its data
docker compose down -v                     # B: deletes containers and volumes, the root token included
rm -rf /tmp/taba-dev                       # C
```

## Sources and evidence

- `docker-compose.yml`, `docker-compose.dev.yml` and `Dockerfile` (paths A and B); `scripts/install-cli.sh` and `scripts/install-cli.ps1` (`taba-cli`).
- Path A is the node `connectors/examples/run.sh` starts to run the tutorials' programs, and the one the README's "Develop on one node" uses.
- The one-node profile and its limits: [07-cluster.md](07-cluster.md#8-cluster-size-and-the-one-node-profile); the full walk-through of path B: [02-quick-start.md](02-quick-start.md).

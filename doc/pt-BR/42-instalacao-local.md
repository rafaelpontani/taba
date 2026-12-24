---
título: Instalar localmente (desenvolvedores)
resumo: Rodar o Taba na sua máquina para desenvolver contra ele - um nó com Docker, o cluster de três nós com Docker Compose ou compilado do código -, mais o taba-cli, e como conferir e limpar.
tipo: guia
status: estável
verificado-em: 2026-12-24
fontes: [docker-compose.yml, docker-compose.dev.yml, Dockerfile, scripts/install-cli.sh, scripts/install-cli.ps1, connectors/examples/run.sh]
---

# Instalar localmente (desenvolvedores)

Três jeitos de ter o Taba na sua máquina, do mais leve ao mais parecido com produção. Escolha um; os [tutoriais](47-tutorial-primeira-aplicacao.md) funcionam com qualquer um.

| Jeito | O que você tem | Quando |
|---|---|---|
| **A. Um nó com Docker** | Um processo, sem réplicas, sem autenticação | Escrever e testar uma aplicação |
| **B. Três nós com Docker Compose** | Um cluster de verdade: replicação, falhas, o token raiz | Ver o cluster trabalhar, testar o que depende dele |
| **C. Do código** | O binário `taba` que você compilou | Mudar o próprio Taba |

## A. Um nó com Docker

```bash
docker run -d --name taba-dev -p 8080:8080 -p 9090:9090 -e TABA_REPLICATION_FACTOR=1 rafaelpontani/taba
```

`TABA_REPLICATION_FACTOR=1` é o **perfil de um nó**: um cluster de um, com o mesmo caminho de código de produção, mas sem cópias em outros nós; perder o contêiner é perder as mensagens ([07-cluster.md](07-cluster.md#8-tamanho-do-cluster-e-o-perfil-de-um-nó)). Sem token raiz **não há autenticação**: nunca exponha este nó a uma rede.

- `8080` é a **API de cliente**, a que as aplicações, os conectores e o `taba-cli` usam.
- `9090` é a **API de operação** (saúde e métricas), para sondas e coletores.

Confira que está no ar:

```bash
curl -s localhost:9090/health/ready      # {"health":"ready"}
```

Os programas dos tutoriais rodam contra exatamente este nó (`connectors/examples/run.sh` o sobe do mesmo jeito).

## B. Três nós com Docker Compose

A partir de um clone do repositório:

```bash
git clone https://github.com/rafaelpontani/taba && cd taba
docker compose up -d                       # baixa as imagens públicas e sobe tudo
docker compose ps                          # os três nós ficam "healthy" quando terminam de sincronizar
docker compose run --rm taba-cli cluster status -o table
```

O Compose cria uma vez o certificado do cluster e o **token raiz** (o serviço `init`), sobe o `taba-0`, que forma o cluster, e mais dois nós que entram nele, atrás de um HAProxy na porta `8080`. A API agora pede token:

```bash
docker compose run --rm --entrypoint cat taba-cli /secrets/root-token   # Authorization: Bearer <este>
```

Para compilar as imagens a partir do seu clone em vez de baixá-las, acrescente o arquivo de desenvolvimento: `docker compose -f docker-compose.yml -f docker-compose.dev.yml up --build -d`. Como derrubar nós e ver o cluster reagir está em [02-inicio-rapido.md](02-inicio-rapido.md#derrubar-um-nó-e-ver-o-cluster-reagir).

## C. Do código

O servidor é um único crate Rust; compilar pede Rust (stable) e um compilador C para o SQLite embutido ([05-dependencias.md](05-dependencias.md)).

```bash
cargo build --release                      # target/release/taba
mkdir -p /tmp/taba-dev/taba                # a pasta de dados precisa terminar em "taba"
TABA_REPLICATION_FACTOR=1 TABA_STORAGE_DIR=/tmp/taba-dev/taba ./target/release/taba
```

## A linha de comando, `taba-cli`

O `taba-cli` gerencia tópicos, publica, consome e mostra o cluster, com uma interface de terminal em tela cheia ([20-cli.md](20-cli.md), [20b-cli-ui.md](20b-cli-ui.md)).

```bash
# Linux, macOS, Git Bash. Confere o SHA256 do binário da Release.
curl -fsSL https://raw.githubusercontent.com/rafaelpontani/taba/main/scripts/install-cli.sh | sh
# Windows (PowerShell): powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/rafaelpontani/taba/main/scripts/install-cli.ps1 | iex"
# depois, para atualizar: taba-cli upgrade
# ou, com Rust: cargo install taba-cli
# ou, sem instalar nada: docker run --rm -e TABA_CLI_URL=http://host.docker.internal:8080 rafaelpontani/taba-cli topic list

taba-cli topic create pedidos --type queue
echo '{"pedido": 9001}' | taba-cli publish pedidos --stdin
taba-cli consume pedidos --wait 5 --ack
```

Ele usa `http://127.0.0.1:8080` sem token por padrão; `TABA_CLI_URL` e `TABA_CLI_TOKEN` apontam para outro lugar.

## Um cliente na sua linguagem

Os conectores (C#, Java, Node.js, Python, Rust, Go, PHP, Ruby) não têm dependências e têm as mesmas nove operações; como instalar cada um está em [21-conectores.md](21-conectores.md). Próximo passo: [sua primeira aplicação](47-tutorial-primeira-aplicacao.md).

## Parar e limpar

```bash
docker rm -f taba-dev                      # A: apaga o nó e os dados
docker compose down -v                     # B: apaga contêineres e volumes, inclusive o token raiz
rm -rf /tmp/taba-dev                       # C
```

## Fontes e provas

- `docker-compose.yml`, `docker-compose.dev.yml` e `Dockerfile` (caminhos A e B); `scripts/install-cli.sh` e `scripts/install-cli.ps1` (`taba-cli`).
- O caminho A é o nó que `connectors/examples/run.sh` sobe para rodar os programas dos tutoriais, e o que a seção "Develop on one node" do README usa.
- O perfil de um nó e seus limites: [07-cluster.md](07-cluster.md#8-tamanho-do-cluster-e-o-perfil-de-um-nó); o passo a passo completo do caminho B: [02-inicio-rapido.md](02-inicio-rapido.md).

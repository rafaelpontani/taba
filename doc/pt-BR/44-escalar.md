---
título: Escalar
resumo: Quantos nós rodar, como acrescentar e tirar nós sem perder mensagens (drain), autoscaling com KEDA, atualizar sem parada e o que observar enquanto o cluster muda - no Docker Compose e no Kubernetes.
tipo: guia
status: estável
verificado-em: 2026-12-03 @ a5d95b8
fontes: [crates/taba-node/src/cluster, deploy/helm/taba/templates/scaledobject.yaml, docker/cluster.sh]
---

# Escalar

Todos os nós são iguais e o cluster se rebalanceia sozinho: ganhar capacidade é subir outro nó, e reduzir é pedir a um nó que saia. Esta página é o caminho de quem opera; o porquê funciona está em [07-cluster.md](07-cluster.md) e [06-anel-e-replicacao.md](06-anel-e-replicacao.md).

## Quantos nós

| Ambiente | Nós | Por quê |
|---|---|---|
| Desenvolvimento | **1** (`replication.factor=1`) | Sem cópias, sem custo ([42-instalacao-local.md](42-instalacao-local.md)) |
| Produção | **3 ou mais** | Uma votação com um nó fora ainda tem 2 votantes; com 2 nós, perder um para o cluster |

Com `replication.factor=3` e 3 nós, **cada nó guarda uma cópia de cada mensagem**: a memória de cada nó precisa caber os tópicos (ou use `memory.limit` para ir ao disco, [22-configuracao.md](22-configuracao.md#armazenamento-e-memória)). A partir do quarto nó, cada um guarda só a sua parte dos blocos, então mais nós é mais espaço e mais vazão.

## Acrescentar um nó

Suba outro nó com a **mesma imagem, os mesmos segredos e o mesmo `cluster.entry-address`**, sem `cluster.first-node`. Ele acha o cluster, entra, recebe os blocos que passam a ser dele e só então responde `/health/ready`. As entradas acontecem uma de cada vez.

```bash
docker compose up -d --scale taba=3                 # Compose: um quarto nó (taba-0 mais 3 réplicas)
kubectl -n taba scale statefulset taba --replicas=4  # Kubernetes (ou replicaCount nos valores)
```

## Tirar um nó: drain

Nunca tire um nó à força de propósito. Um nó que faz **drain** entrega o que guarda aos outros, sai da tabela de membros e só então para, então nada confirmado se perde.

- **Parar o processo com `SIGTERM` faz o drain** (`docker stop`, `kubectl delete pod`, reduzir o StatefulSet). O prazo de parada precisa ser maior que `drain.timeout` (25 s): o Compose do repositório usa 40 s, e o chart recusa um `terminationGracePeriodSeconds` curto demais.
- **À mão**, mantendo o processo no ar:

```bash
taba-cli node list                          # os ids
taba-cli drain start --node <id>            # draining → drained
taba-cli drain status --node <id>           # pendingMessages cai a 0
```

Tire **um nó de cada vez** e espere o cluster ficar saudável antes do próximo. Perder dois nós em seguida pode deixar o cluster sem quórum ([23-operacao.md](23-operacao.md#cluster-travado-quorum-lost)). Não fique abaixo de 3 nós em produção.

## Autoscaling no Kubernetes (KEDA)

O chart pode escalar pelo uso do disco e pelas requisições por nó. Precisa do KEDA e de um Prometheus que veja os nós:

```yaml
autoscaling:
  enabled: true
  minReplicas: 3          # nunca abaixo de max(3, replication.factor): o chart recusa
  maxReplicas: 6
  prometheus: { serverAddress: http://prometheus.monitoring:9090 }
  disk:     { enabled: true, threshold: 70 }     # % do volume mais cheio
  requests: { enabled: true, perNodeRps: 500 }   # requisições por segundo por nó
```

Ele acrescenta ou tira **um nó de cada vez** (um nó a cada 5 minutos para subir, a cada 10 para descer), sempre tira o maior ordinal (nunca o primeiro nó), faz o drain dele antes de parar e não faz nada enquanto o cluster está sem quórum. Os detalhes e os testes: [34-chart-helm.md](34-chart-helm.md#autoscaling-com-keda).

## Atualizar sem parada

Suba a versão nova ao lado da antiga: os nós da versão nova **drenam os antigos, um de cada vez**, desde que fiquem pelo menos 3 nós ativos.

- **Kubernetes:** `helm upgrade` com a nova `--version` (ou `image.tag`); o rollout troca um pod de cada vez.
- **Compose:** suba nós da imagem nova (`TABA_VERSION=<nova> docker compose up -d`); os antigos são drenados e saem.

Uma versão que quebra este caminho diz isso nas notas da release e em [23-operacao.md](23-operacao.md#atualizar-a-versão-rolling).

## O que observar enquanto o cluster muda

```bash
taba-cli cluster status -o table    # nós ativos, membersVersion, condições
```

| Você vê | Significa |
|---|---|
| `syncing` num nó novo, `syncingBlocks` acima de 0 | Ele está recebendo os blocos; fica pronto sozinho |
| `under-replicated` por um tempo depois que um nó sai | Algumas mensagens têm menos cópias até os blocos mudarem; some sozinho |
| `upgrade-stalled` | Um nó não terminou o drain: cancele o drain ou pare o nó ([23-operacao.md](23-operacao.md#atualizar-a-versão-rolling)) |
| `quorum-lost` | Saíram nós demais de uma vez: [23-operacao.md](23-operacao.md#cluster-travado-quorum-lost) |

As métricas do cluster (`taba_cluster_*`) e de cada nó estão em [13-observabilidade.md](13-observabilidade.md).

## Fontes e provas

- Entrada, drain e tabela de membros: `crates/taba-node/src/cluster`; o desenho em [07-cluster.md](07-cluster.md) (seções 2 e 7) e o runbook em [23-operacao.md](23-operacao.md#escalar).
- Autoscaling: o template `ScaledObject` do chart e os testes em [35-chart-helm-casos-de-uso.md](35-chart-helm-casos-de-uso.md#uc-12).
- `docker/cluster.sh` para, mata e sobe nós do Compose do repositório; `docker/validate.sh` drena e mata nós sem perder mensagens.

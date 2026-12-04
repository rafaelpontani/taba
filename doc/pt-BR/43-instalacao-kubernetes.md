---
título: Instalar no Kubernetes
resumo: Rodar um cluster Taba no Kubernetes com o chart Helm - pré-requisitos, instalação, acesso à API, token raiz e token admin, conferir o cluster, atualizar e desinstalar.
tipo: guia
status: estável
verificado-em: 2026-12-03 @ a5d95b8
fontes: [deploy/helm/taba/Chart.yaml, deploy/helm/taba/values.yaml, deploy/helm/tests/run.sh, README.md]
---

# Instalar no Kubernetes

O chart Helm sobe um cluster de três nós (um `StatefulSet`) com tudo o que um cluster precisa: o certificado entre os nós e o token raiz (gerados uma vez, num `Secret`), os Services, as sondas e o orçamento de interrupção. Esta página é o caminho curto; todos os valores estão em [34-chart-helm.md](34-chart-helm.md), e os modos de operação, cada um com o seu teste, em [35-chart-helm-casos-de-uso.md](35-chart-helm-casos-de-uso.md).

## Pré-requisitos

- Kubernetes **1.27** ou mais novo e `helm` 3.
- Uma `StorageClass` padrão (cada nó tem o seu volume), ou nenhum disco com o backup em S3 (abaixo).
- Opcional, só para o recurso que precisa: um Ingress controller, o KEDA, o Prometheus Operator.

## Instalar

```bash
helm install taba oci://ghcr.io/rafaelpontani/charts/taba -n taba --create-namespace
kubectl -n taba get pods -w          # um nó fica "ready" depois de entrar no cluster e sincronizar
helm test taba -n taba               # /health/ready de um nó e /metrics pelo Service de operação
```

Cada release do Taba publica o chart com a mesma versão (`--version 0.3.24`, por exemplo); sem `--version` o Helm pega a última final. A partir de um clone do repositório: `helm install taba deploy/helm/taba -n taba --create-namespace`.

## Acessar a API

O Service `taba` é a **API de cliente** (porta 8080). Da sua máquina, para uma primeira olhada:

```bash
kubectl -n taba port-forward svc/taba 8080:8080     # a API em http://localhost:8080
```

Para aplicações fora do cluster, ligue o Ingress (`ingress.enabled`, [34-chart-helm.md](34-chart-helm.md#service-e-ingress)). A porta de operação (9090) não tem autenticação e não deve sair do cluster.

## Tokens

Com o chart, a autenticação está **ligada**. O token raiz fica no Secret `taba-secrets`; use-o uma vez para criar um token `admin` e guarde-o num cofre:

```bash
ROOT=$(kubectl -n taba get secret taba-secrets -o jsonpath='{.data.root-token}' | base64 -d | tr -d '\n')

kubectl -n taba run taba-cli --rm -i --restart=Never --image=rafaelpontani/taba-cli:latest \
  --env TABA_CLI_URL=http://taba:8080 --env TABA_CLI_TOKEN="$ROOT" \
  -- token create --name ci-admin --permission admin --token-only
```

O segredo de um token novo só aparece uma vez. As aplicações recebem tokens mais estreitos (`--permission publish,consume --prefix pedidos-`); as permissões estão em [14-seguranca.md](14-seguranca.md).

## Conferir o cluster

```bash
kubectl -n taba run taba-cli --rm -i --restart=Never --image=rafaelpontani/taba-cli:latest \
  --env TABA_CLI_URL=http://taba:8080 --env TABA_CLI_TOKEN="$ROOT" -- cluster status -o table
```

Saudável é três nós ativos e nenhuma condição (`worstCondition: ok`). O que cada condição significa e o que fazer: [23-operacao.md](23-operacao.md#o-que-significa-cada-condição-e-o-que-fazer).

## Configurações comuns

Todas opcionais, num arquivo de valores ou com `--set`:

| Você quer | Valores | Mais |
|---|---|---|
| Um nó para desenvolver | `config.replication.factor=1` | [35](35-chart-helm-casos-de-uso.md) |
| Sem disco permanente, com o backup em S3 | `persistence.enabled=false` e `backup.s3.*` | [34](34-chart-helm.md#sem-disco-permanente), [33](33-backup-s3.md) |
| Um S3 de teste dentro do cluster | `seaweedfs.enabled=true` | [34](34-chart-helm.md#backup-em-s3-doc-33) |
| Métricas | `collector.type=prometheus`, `servicemonitor` ou `telegraf`; ou `otel.endpoint` | [34](34-chart-helm.md#métricas-coletor-collectortype), [13](13-observabilidade.md) |
| Aplicações SQS/SNS ou AMQP | `gateway.sqs.enabled`, `gateway.amqp.enabled` | [39](39-gateway.md) |
| Autoscaling | `autoscaling.enabled=true` (precisa do KEDA) | [44-escalar.md](44-escalar.md) |
| Qualquer configuração do nó | em `config` (`config.message.max-bytes`...) | [45-configurar.md](45-configurar.md) |

## Atualizar e desinstalar

```bash
helm upgrade taba oci://ghcr.io/rafaelpontani/charts/taba -n taba --reuse-values --version <nova>
helm uninstall taba -n taba          # mantém o Secret taba-secrets e os volumes
```

A atualização troca os nós um de cada vez e drena cada um antes de parar, então nenhuma mensagem confirmada se perde ([44-escalar.md](44-escalar.md#atualizar-sem-parada)). Para apagar tudo, dados e segredos inclusive: `kubectl -n taba delete secret taba-secrets` e `kubectl -n taba delete pvc -l app.kubernetes.io/instance=taba` depois do uninstall.

## Fontes e provas

- O chart (`deploy/helm/taba/`): `Chart.yaml`, `values.yaml` e os templates; o que ele cria e cada valor: [34-chart-helm.md](34-chart-helm.md).
- `deploy/helm/tests/run.sh` instala o chart num cluster kind, um script por caso de uso ([35-chart-helm-casos-de-uso.md](35-chart-helm-casos-de-uso.md)); os comandos desta página são os da seção "Run it on Kubernetes" do README.

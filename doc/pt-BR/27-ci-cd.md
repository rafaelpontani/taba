---
título: CI/CD e releases
resumo: Como o repositório é validado e publicado — os workflows do GitHub Actions, a ordem do release (nada público antes de tudo verde), o versionamento automático (semantic-release, candidatas e finais), as tags flutuantes por digest, a publicação em Docker Hub, GHCR, crates.io e nuget.org, e como qualquer pessoa verifica que um artefato saiu deste pipeline.
tipo: referência
status: estável
verificado-em: 2026-12-31
fontes: [.github/workflows, .github/actions/node-binary, .github/actions/rust, .github/rust-toolchain.toml, .github/scripts/set-version.sh, .github/scripts/package-connectors.sh, .github/scripts/pinned-deps.sh, .github/scripts/release-notes.sh, .github/dependabot.yml, .releaserc.json, .github/actions/registry-login, .github/actions/provenance, Dockerfile, Dockerfile.ci, connectors/csharp/Directory.Build.props, connectors/rust/Cargo.toml, SECURITY.md, .clusterfuzzlite, crates/taba-node/fuzz, site/package.json, connectors/examples/run.sh, docker/hub]
---

# CI/CD e releases

> **Atenção ao nome:** "pipeline" aqui é o **CI/CD do repositório** (GitHub Actions), não o caminho das mensagens ([10-publicacao.md](10-publicacao.md), [12-entrega.md](12-entrega.md)). Leia antes: [24-convencoes.md](24-convencoes.md) (commits).

## Visão geral

| Fluxo | Quando | O que faz |
|---|---|---|
| **CI** (`ci.yml`) | **Pull request** para `main`/`release` (e manual, para uma branch sem PR). Não roda em `push`: com um PR aberto rodaria tudo duas vezes | Os três builds (servidor, conector Rust, conector C#) **sem versão**, o teste estático do chart Helm, o lint dos workflows e a verificação das dependências fixadas. **Não publica nada** |
| **Release** (`release.yml`) | **Push** em `main` (finais) ou `release` (candidatas) | Os mesmos builds; se o semantic-release encontra versão, publica tudo **na ordem abaixo**, com a tag criada só depois de tudo verde |
| **Scorecard** (`scorecard.yml`) | Push na `main`, semanal e a cada mudança de proteção | A nota pública do OpenSSF Scorecard (práticas de segurança do repositório) |
| **Vulnerabilities** (`vulnerabilities.yml`) | Todo dia, na `main` e na `release` | As vulnerabilidades conhecidas das travas ([abaixo](#vulnerabilidades-conhecidas)) |
| **Fuzzing** (`fuzzing.yml`) | Pull request para `main`/`release` (5 minutos, o que a mudança alcança) e todo dia na `main` (30 minutos) | Os alvos cargo-fuzz dos decodificadores do gateway, com o ClusterFuzzLite ([abaixo](#fuzzing)) |
| **CodeQL** (`codeql.yml`) | Push em `main`/`release`, pull request para elas e semanal | Análise estática (SAST) do código Rust, C# e dos workflows; achados na aba Security |

Os três builds são **workflows reutilizáveis** (`workflow_call`), usados pelo CI **e** pelo release, com a mesma lógica.

![Do pull request ao release](../diagrams/img/pt-BR/ci-cd.svg)

## Fluxo de branches e tags

```
feature/*  ── PR ──▶ ci.yml: build + testes (nada é publicado, nenhuma tag)
    │
    └──PR──▶ release ── release.yml ──▶ tag fixa  v0.1.0-rc.28        (imutável, nunca move)
                │                         git flutuante: v0.1-rc, v0-rc  (movem p/ o novo commit)
                │                         docker:  0.1.0-rc.28 + 0.1-rc, 0-rc, rc  (mesmo digest)
                │
                └──PR──▶ main ── release.yml ──▶ tag fixa  v0.1.0
                           │                       git flutuante: v0.1, v0
                           │                       docker:  0.1.0 + 0.1, 0, latest  (mesmo digest)
                           └──back-merge──▶ release
```

1. O desenvolvimento entra na `release` por PR: cada commit `feat`/`fix`/`perf` gera a próxima candidata, com imagem.
2. Aprovada, a `release` é promovida à `main` por PR `release → main`, que gera a final.
3. A `main` é mesclada de volta na `release` para não divergir; o ciclo seguinte recomeça lá.

## Os workflows (`.github/workflows/`)

| Arquivo | Faz |
|---|---|
| `ci.yml` | Chama `build-server`, `build-connector-rust`, `build-connector-csharp` e os builds dos conectores Java, Node.js, Python, Go (`build-connector-go.yml`), PHP (`build-connector-php.yml`) e Ruby (`build-connector-ruby.yml`), do driver do OMB (`build-connector-omb.yml`) e do provider Terraform (`build-connector-terraform.yml`: `connectors/terraform/scripts/test.sh unit`, `lint` e `docs`, [40-terraform.md](40-terraform.md#testes)) e do provider Pulumi (`build-connector-pulumi.yml`: `connectors/pulumi/scripts/test.sh unit` e `sdks`, [41-pulumi.md](41-pulumi.md#testes)); job `bench` (o plano do `bench/run.sh` e os testes do relatório do benchmark local; nenhum benchmark roda no GitHub, [38-benchmarks.md](38-benchmarks.md)); job `connector-contract` (`contract-connectors.yml`, só em pull requests para `release`); job `gateway-contract` (`contract-gateway.yml`, só em pull requests para `release`); job `gateway-contract-broker` (`contract-gateway-broker.yml`, só em pull requests para `release`); job `helm` (`deploy/helm/tests/run.sh static`); job `rust-audit` (`cargo audit` nos dois `Cargo.lock`: falha com um aviso do RustSec); job `workflows` (`actionlint` e `zizmor`, falha a partir de `medium`); job `plans` (falha quando `doc/plans/` tem um arquivo: planos nunca chegam a `release` ou `main`); job `pinned-dependencies` (`.github/scripts/pinned-deps.sh`: a verificação `Pinned-Dependencies` do Scorecard no pull request, [abaixo](#dependências-fixadas)); job `vulnerabilities` (`.github/scripts/vulnerabilities.sh`: o OSV scanner em todo arquivo de trava, falha com um aviso aberto, [abaixo](#vulnerabilidades-conhecidas)). job `docs-site` (build e verificações do site da documentação, [abaixo](#site-da-documentação)). `concurrency` cancela execuções antigas da mesma ref |
| `build-server.yml` | **Servidor**, em **dois runners nativos** (`amd64` em `ubuntu-latest`, `arm64` em `ubuntu-24.04-arm`): `cargo fmt --all --check` e `clippy -D warnings` **só em x86_64**, `cargo test --workspace --locked`, o **binário estático musl** (ação `node-binary`) enviado como artefato `taba-node-<arch>` |
| `build-connector-rust.yml` | **Conector Rust** (workspace `connectors/rust`), nos dois runners: `fmt`, `clippy`, `test`, `cargo package --workspace` (o que o crates.io receberia), `cargo build --release -p taba-cli` (musl); artefato `taba-cli-<arch>`. Job `cli-binaries`: os testes e o `taba-cli` para Windows e macOS, x64 e arm64, cada um num runner do próprio sistema (o do macOS Intel é compilado em ARM64 e testado pelo Rosetta); artefatos `cli-<alvo>`, para a Release. Job `cli-packages`: o `.deb` e o `.rpm` (amd64 e arm64), os amd64 instalados no Debian e no Fedora; artefato `cli-packages`, para a Release (D392). Job `cli-installers`: o `.msi` do Windows (x64 e arm64), o x64 instalado e removido no runner; artefato `cli-installers`, para a Release (D393) |
| `contract-gateway.yml` | **Testes de contrato do gateway SQS e SNS**: dois jobs. O `emulator` roda `connectors/gateway-contract/run.sh --target emulator` (os cenários de `scenarios/aws/` no ElasticMQ e no moto: é o que mostra que os testes estão certos). O `taba` constrói a imagem do servidor do commit, sobe um nó com `gateway.sqs` e `gateway.sns` ligados e roda `connectors/gateway-contract/run.sh` (o SDK nativo da AWS de seis linguagens, cada uma numa versão atual e numa antiga, depois cada linguagem lendo o que a anterior enviou; [39-gateway.md](39-gateway.md)). Chamado pelo `ci.yml` em pull requests para `release`, ou à mão. Não publica nada |
| `contract-gateway-broker.yml` | **Testes de contrato dos gateways de broker (AMQP 0-9-1 e Kafka)**: quatro jobs. `reference` roda `connectors/gateway-contract-broker/run.sh --target reference` (os cenários de `scenarios/amqp/reference/` no RabbitMQ 3.13 e 4.4: é o que mostra que os testes estão certos). `taba` constrói a imagem do servidor a partir do commit, sobe um nó com `gateway.amqp` ligado e roda `connectors/gateway-contract-broker/run.sh` (os clients nativos de seis linguagens, com as variantes, e depois cada linguagem lendo o que a anterior publicou; [39-gateway.md](39-gateway.md#testes)). `kafka-reference` e `kafka-taba` fazem o mesmo com `--protocol kafka`: os clients Kafka de seis linguagens no Apache Kafka 3.9 e 4.1, e num nó com `gateway.kafka` ligado. Chamado pelo `ci.yml` em pull requests para `release`, ou à mão. Não publica nada |
| `contract-connectors.yml` | **Testes de contrato dos oito conectores** contra um nó real: constrói a imagem do servidor do commit, sobe um nó (o perfil de um nó) e roda `connectors/contract/run.sh` (cada conector no contêiner da sua menor versão, depois os oito lendo as mensagens uns dos outros; [21-conectores.md](21-conectores.md#os-testes-de-contrato)). Depois, com a mesma imagem, os testes de aceitação do provider Terraform com Terraform e OpenTofu (`connectors/terraform/scripts/test.sh acc`) e do provider Pulumi com TypeScript e Python (`connectors/pulumi/scripts/test.sh acc`), e os programas dos tutoriais (`connectors/examples/run.sh`). Chamado pelo `ci.yml` em pull requests para `release`, ou à mão. Não publica nada |
| `build-connector-csharp.yml` | **Conector C#**: SDKs 6.0 e 8.0, `dotnet test` (sem `TABA_URL`, os de integração são **ignorados**), `dotnet pack` dos **três pacotes** com o commit e o link da Release; artefato `nuget-packages` (`.nupkg` e `.snupkg`) |
| `chaos.yml` | Toda noite (e à mão): uma varredura de 200 sementes da rodada de caos (`tests/chaos.rs`, [37-garantias.md](37-garantias.md)), uma faixa diferente por dia. Fora dos checks obrigatórios; a semente que falha é impressa no log |
| `maven-cache.yml` | Enche os **caches do Maven na `main`** chamando `build-connector-java`, `build-connector-omb`, `contract-gateway` e `contract-gateway-broker` (as mesmas chaves de cache): toda segunda-feira, num push à `main` que muda um `pom` ou um `drivers/run.sh`, e à mão. Um pull request só restaura os caches da sua branch, da sua base e da `main`, e esses jobs só rodam em pull requests ([KI-040](36f-problemas-conhecidos.md#ki-040-os-drivers-java-do-contrato-do-gateway-que-não-acham-o-plugin-de-dependências-do-maven)) |
| `release.yml` | O release (abaixo) |
| `scorecard.yml` | `ossf/scorecard-action`; o resultado vai para a aba Security e para o badge do README |
| `vulnerabilities.yml` | `.github/scripts/vulnerabilities.sh` todo dia na `main` e na `release`: um aviso publicado depois do merge falha a execução (o GitHub avisa) antes do próximo scan do Scorecard |
| `registry-descriptions.yml` | **Descrições nos registros**: num push na `main` que muda `docker/hub/` (e à mão), grava a descrição curta e o overview de `rafaelpontani/taba` e `rafaelpontani/taba-cli` no Docker Hub a partir de `docker/hub/taba.md` e `docker/hub/taba-cli.md` (D348) |
| `fuzzing.yml` | ClusterFuzzLite (`.clusterfuzzlite/`): compila os alvos de `crates/taba-node/fuzz` com AddressSanitizer e faz fuzzing neles; `code-change` nos pull requests, `batch` todo dia na `main` ([abaixo](#fuzzing)) |
| `docs-site.yml` | **Site da documentação**: num push para `main` que muda aquilo de que o site é montado, e à mão, monta `site/` e publica no GitHub Pages ([abaixo](#site-da-documentação)) |
| `codeql.yml` | CodeQL para `rust`, `csharp` e `actions`, todos com `build-mode: none` (independente das toolchains dos builds); o código de teste (`tests.rs`, `tests/`, `testing/`) fica de fora por `.github/codeql/codeql-config.yml`, porque as mensagens de panic imprimem tokens falsos que a consulta `cleartext-logging` aponta como segredos |

A entrada `version` dos builds é **vazia** quando não há release; com versão, o `set-version.sh` a grava nos arquivos **só dentro do build, sem commitar**. Todo build exporta `TABA_GIT_SHA`: `taba --version` e `taba-cli --version` mostram o commit.

**O repositório do Maven fica em cache** nos jobs que rodam o Maven nos pull requests: o conector Java (`build-connector-java.yml`, um cache por JDK), o driver do OMB (`build-connector-omb.yml` e os passos do OMB de `contract-connectors.yml`) e os drivers Java dos contratos dos gateways (os dois jobs de `contract-gateway.yml` e de `contract-gateway-broker.yml`). O `actions/cache` guarda `${{ runner.temp }}/m2`, com uma chave do hash dos `pom*.xml` (e do `drivers/run.sh`, onde estão as versões dos SDKs), e a variável `TABA_M2_DIR` faz os scripts montarem essa pasta como repositório local do Maven no lugar dos seus volumes do Docker (sem ela, uma execução local é a mesma de antes). O cache é restaurado no início do job (`actions/cache/restore`) e gravado no fim **mesmo quando o job falha** (`actions/cache/save` com `if: always()`): uma execução que falhou grava na chave seguida de `-partial-<execução>-<tentativa>`, que a próxima restaura primeiro e completa, e só uma execução que passa grava a chave exata, que não é gravada de novo enquanto existir. Sem isso, uma primeira execução com uma chave nova que falhava com 429 não gravava nada, e cada execução seguinte começava do zero. O Maven Central responde `429 Too Many Requests` aos runners do GitHub quando cada job baixa tudo de novo ([KI-040](36f-problemas-conhecidos.md#ki-040-os-drivers-java-do-contrato-do-gateway-que-não-acham-o-plugin-de-dependências-do-maven)). Os caches que um pull request grava servem só a ele: os compartilhados são enchidos na `main` pelo `maven-cache.yml` (tabela acima), e os passos do OMB de `contract-connectors.yml` também aceitam o cache do build do OMB. O `release.yml` não usa o cache: o que é publicado é sempre montado de um download limpo. O job `Connector packages` dele (e o mesmo job do `ci.yml`) baixa, em vez disso, do espelho do Maven Central do Google, que não responde 429 aos runners: `.github/maven/settings.xml`, montado por `package-connectors.sh` e `connectors/omb/lib.sh` quando `TABA_MAVEN_SETTINGS` aponta para ele ([D248](30-decisoes.md#builds-de-release-baixam-o-maven-de-um-espelho-do-maven-central-d248)).

## O release (`release.yml`)

Princípio: **nada público antes de tudo estar verde, e tudo o que é público aponta para o mesmo commit** (`github.sha`). `concurrency: release-<ref>` sem cancelamento: um push novo espera o anterior terminar.

| # | Job | O que faz |
|---|---|---|
| 1 | `plan` | semantic-release em **dry-run** calcula a versão. Sem versão, só os builds rodam. Calcula as tags Docker e as flutuantes do git (a versão nova entra na comparação, porque sua tag ainda não existe) |
| 2 | `server`, `connector-rust`, `connector-csharp` | Compilam e **testam com a versão**. Rodam a cada push, mesmo sem versão |
| 3 | `chart` | `set-version.sh` grava `version` e `appVersion` exatos no `Chart.yaml`; `run.sh static`; `helm package` |
| 3 | `connector-packages` | `package-connectors.sh` monta o arquivo instalável dos conectores Node.js (`.tgz`), Python (`.whl`), Ruby (`.gem`), Java (`.jar`) e PHP (`.zip`), cada um no contêiner de um runtime atual, com a versão do próprio manifesto. O mesmo script roda no `ci.yml` (job `connector-packages`), então um pacote quebrado aparece no pull request |
| 3 | `terraform-provider` | `connectors/terraform/scripts/package.sh` monta os arquivos que os registries do Terraform e do OpenTofu leem: um zip por plataforma (13), o `_manifest.json` e o `_SHA256SUMS`, de forma reprodutível ([40-terraform.md](40-terraform.md#publicação)) O job `pulumi-provider` faz o mesmo para o provider Pulumi (`connectors/pulumi/scripts/package.sh`: o plugin de seis plataformas, o pacote npm, a wheel e o sdist, o pacote NuGet, o módulo do SDK Go e um `SHA256SUMS`, [41-pulumi.md](41-pulumi.md#publicação)) |
| 4 | `images` | Monta `taba` e `taba-cli` (os dois *targets* do `Dockerfile.ci`) para `linux/amd64` e `linux/arm64`, **sem compilar nada**, com proveniência SLSA (`mode=max`), SBOM e labels OCI (`revision` = commit). Envia **só por digest, sem tag**, para Docker Hub e GHCR; atesta (`attest-build-provenance`) e assina (cosign keyless) cada digest |
| 5 | `validate` | Roda o `docker/validate.sh --no-build` com as imagens recém-enviadas por digest (renomeadas na máquina para o `taba:local` e o `taba-cli:local` do `docker-compose.dev.yml`, então nada é compilado): o Compose de três nós do zero, um nó derrubado com `kill`, outro saindo com drain, nenhuma mensagem confirmada perdida (fila e stream de três partições) e o backup em S3 restaurado do SeaweedFS (≈ 5 min). Se falhar, o `tag` não roda e nada fica público: os digests ficam sem tag nos registros (D365) |
| 6 | `tag` | (espera também o `connector-packages`, o `terraform-provider`, o `pulumi-provider` e o `validate`, porque a tag não se desfaz) Só agora o semantic-release cria a **tag** em `github.sha` e a **GitHub Release como rascunho**. Falha se a versão não é a do plano ou se a tag não aponta para o commit |
| 7 | `release-assets` | Binários (com a arquitetura no nome; o `taba-cli` também para Windows e macOS, D391), o `.deb`, o `.rpm` e o `.msi` do `taba-cli` (D392, D393), `.nupkg`, `.snupkg`, o `.tgz` do chart, os arquivos do `connector-packages` , do `terraform-provider` e do `pulumi-provider` e o `SHA256SUMS`, todos atestados, no rascunho, mais o `taba-<versão>.intoto.jsonl` (o bundle da proveniência como arquivo da Release, que o OpenSSF Scorecard reconhece) |
| 8 | `crates`, `nuget`, `npm`, `pypi`, `rubygems`, `maven-central`, `go-module`, `chart-publish` | crates.io, nuget.org, npm, PyPI e RubyGems (`taba-client`) por **Trusted Publishing** (OIDC); o Maven Central por um token do Central Portal e uma assinatura GPG; o módulo Go por uma tag; o chart em `oci://ghcr.io/rafaelpontani/charts`, atestado e assinado |
| 9 | `finalize` | Escreve os destaques da versão no topo da Release ([abaixo](#notas-da-release)) e a tira do rascunho: `--prerelease` nas candidatas, `--latest` só na maior final |
| 10 | `floating` | Cria as tags Docker (exata e flutuantes) com `docker buildx imagetools create` **apontando para o digest** (sem reconstruir) e move as tags flutuantes do git |
| 11 | `verify` | Confere de fora: cada tag git aponta para o commit; cada tag Docker, nos dois registros, é o mesmo digest, com o label `revision` certo; `cosign verify` e `gh attestation verify` passam; o `SHA256SUMS` da Release confere |
| 12 | `terraform-registry` | Só com a variável `TERRAFORM_PROVIDER_REPO` (depois do `floating`, no ambiente `release`): assina o `SHA256SUMS` do provider com `TERRAFORM_GPG_PRIVATE_KEY`, roda `verify-release.sh` contra a imagem `taba:<versão>` recém-publicada (somas, assinatura, instalação com Terraform e OpenTofu, `apply`, `plan` vazio, `destroy`) e só então o `mirror.sh` empurra a fonte, a tag e a Release para o espelho ([abaixo](#provider-terraform)) |
| 13 | `pulumi-verify`, `pulumi-mirror`, `pulumi-npm`, `pulumi-pypi`, `pulumi-nuget` | Depois do `floating`, só quando uma das variáveis abaixo existe. O `pulumi-verify` instala os arquivos do `pulumi-provider` como um usuário os recebe (o plugin do arquivo, o pacote npm e a wheel) e roda `up`, um `preview` vazio e `destroy` contra a imagem `taba:<versão>` recém-publicada; só se passar cada destino roda, no ambiente `release`: o `pulumi-mirror` (`PULUMI_PROVIDER_REPO`) empurra o SDK Go, o schema, as tags e a Release com os arquivos do plugin para o espelho; o `pulumi-npm` (`PULUMI_NPM=true`), o `pulumi-pypi` (`PULUMI_PYPI=true`) e o `pulumi-nuget` (`PULUMI_NUGET_USER`) publicam por Trusted Publishing. Cada um pula uma versão que já existe ([abaixo](#provider-pulumi)) |

Se a branch andar entre o `plan` e o `tag`, o semantic-release recusa ("local branch behind remote"), o job `tag` falha e a execução seguinte, já na fila, publica o commit novo. Nada público fica para trás: as imagens ainda não têm tag.

`workflow_dispatch` (na `main` ou na `release`) com `dry_run` (padrão `true`) roda até o build das imagens **sem enviar** e para antes do `validate` e do `tag` (sem as imagens nos registros não há o que validar): é o ensaio de um release.

**Limite: uma versão espera por um runner macOS.** Os binários do `taba-cli` para macOS são compilados em `macos-latest`, e às vezes o GitHub tem poucas dessas máquinas: um job que não consegue nenhuma falha depois de uns 20 minutos com "The job was not acquired by Runner of type hosted". Isso acontece antes do job `tag`, então nada é publicado: rode de novo os jobs que falharam.

### Duas imagens, um Dockerfile de CI

| Arquivo | Para quê |
|---|---|
| `Dockerfile` (raiz) | **Compila tudo dentro do contêiner** (`rust:1-alpine`, build estático musl; as duas bases **fixadas por digest**, como no `connectors/rust/cli/Dockerfile`) e gera a imagem final em Alpine. É o que **qualquer pessoa usa** para `docker build -t taba .` ou `docker compose -f docker-compose.yml -f docker-compose.dev.yml up --build` |
| `Dockerfile.ci` | **Não compila**: um *target* por imagem (`taba` copia `dist/taba-${TARGETARCH}`, `taba-cli` copia `dist/taba-cli-${TARGETARCH}`), binários já compilados com o cache do runner. Os dois partem do mesmo estágio `base`, com `alpine:3` **fixado por digest** num lugar só |

**Mantendo as versões em dia sem editar SHA à mão:** o GitHub não aceita variável no `uses:`, então cada action fica fixada por SHA onde é usada. As repetidas (login nos registros, atestação e assinatura) vivem nas actions locais `.github/actions/registry-login` e `.github/actions/provenance`, e o Dependabot atualiza todas as ocorrências num PR agrupado. O digest da base só existe no `Dockerfile.ci`; a atualização dele chega como `fix` e gera uma versão nova (`rc` na `release`), então a imagem publicada recebe as correções de segurança da base sem esperar uma feature. Os pacotes do `apk` são sempre os mais recentes no momento do build. O Dependabot espera 7 dias (`cooldown`) antes de propor uma versão recém-publicada.

**A versão do Rust dos workflows** está escrita só em `.github/rust-toolchain.toml`, uma versão exata que a action local `.github/actions/rust` instala em todo job que compila. O Dependabot propõe as novas (`ci`, sem publicar versão): um lint que um Rust novo acrescenta ao clippy reprova esse pull request, e não uma release que já tinha passado (D394). O arquivo não fica na raiz, então a compilação local continua com a toolchain do desenvolvedor; para repetir o que o CI faz, `rustup toolchain install <versão> -c clippy,rustfmt` e `cargo +<versão> clippy …`. O Rust das imagens construídas localmente é o da imagem base de cada `Dockerfile`, e o nightly do fuzzing está em `.clusterfuzzlite/Dockerfile`.

A imagem final: **Alpine**, só com o binário e os certificados de CA, **usuário sem privilégios** (`taba`, uid 10001), `VOLUME /var/lib/taba`, `EXPOSE 8080 8081 9090`, `ENTRYPOINT ["taba"]`.

## Versionamento (semantic-release)

Configurado em `.releaserc.json`: `branches: ["main", {"name": "release", "prerelease": "rc"}]`, `tagFormat: "v${version}"`, preset `conventionalcommits`, regra **`breaking → minor`** (enquanto o projeto está em `0.x`, um breaking change **não** salta para `1.0.0`) e `draftRelease: true` (a Release nasce rascunho e só o `finalize` a publica).

| Branch | Gera | Exemplo |
|---|---|---|
| `release` | **Candidatas** (pré-release `rc`) | `v0.1.0-rc.1`, `rc.2`… |
| `main` | **Versões finais** | `v0.1.0`, `v0.1.1`… |

**Que commit gera versão:**

| Commit | Resultado |
|---|---|
| `feat:`, `fix:`, `perf:` | Nova versão (`rc.N` na `release`, final na `main`) |
| `feat!:`, `BREAKING CHANGE:` | Conta como **minor** (regra `breaking → minor`) |
| `docs:`, `chore:`, `ci:`, `refactor:`, `test:` | **Nenhuma** versão (só os builds rodam) |

**Uma versão para o repositório todo:** servidor, conectores Rust, C#, Node.js e Python e o chart andam na **mesma tag**. `set-version.sh X.Y.Z[-rc.N]` ajusta o `Cargo.toml` e o `Cargo.lock` do servidor, os dos conectores Rust (e a dependência `taba-client = "=X"` do `taba-cli`), o `<Version>` dos `.csproj`, o `version` do `connectors/node/package.json`, o `VERSION` do `connectors/python/taba/_version.py` (na forma da PEP 440, `X.Y.ZrcN`) e o `version`/`appVersion` do `Chart.yaml`. No repositório os arquivos ficam em `0.1.0`.

**Bootstrap:** o semantic-release começa em `1.0.0` sem tag anterior. Para começar em `0.1.0`, o repositório precisa de uma **tag semente estável** `v0.0.0` no **primeiro commit do repositório** (`git rev-list --max-parents=0 HEAD`), que está nas duas branches; sem ela, o job `plan` para o release. **Sair do `0.x`**: remover a regra `breaking → minor`.

### Tags Docker e tags flutuantes

Só a tag **fixa** (`vX.Y.Z`, `vX.Y.Z-rc.N`) é imutável. As flutuantes são ponteiros e cada uma **só avança** se a versão publicada é a maior do seu escopo e da sua família (candidata ou final):

| Versão publicada | Tags Docker | Tags git flutuantes |
|---|---|---|
| `0.1.0-rc.2` | `0.1.0-rc.2`, `0.1-rc`, `0-rc`, `rc` | `v0.1-rc`, `v0-rc` |
| `0.1.0` | `0.1.0`, `0.1`, `0`, `latest` | `v0.1`, `v0` |

- Um hotfix `0.1.5` publicado depois de `0.2.0` move `0.1`/`v0.1`, mas **não** `0`, `v0` nem `latest`.
- Candidatas e finais não se misturam: uma `rc` nunca move `0.1`/`latest`; uma final nunca move `0.1-rc`.
- Em `0.x` o semver permite quebra a cada minor: **`0.1` e `v0.1` são os ponteiros seguros**; `0` e `v0` podem pular para um `0.2` incompatível.
- Toda tag Docker de uma versão é o **mesmo digest** (criada por `imagetools create`, não por um novo build): a proveniência e a assinatura do digest valem para todas.

## Notas da Release

O texto no topo de cada Release é a seção da sua versão na página de [novidades](54-novidades.md), escrita na mudança, e não tirada dos commits (D368). A lista de commits do semantic-release fica abaixo, em **Changelog**.

| Quando | O que fazer |
|---|---|
| Um pull request com `fix:` ou `perf:` para a `release` | Acrescentar o que ele traz em `## Next version` do [54-whats-new.md](../en-US/54-whats-new.md) e em `## Próxima versão` do [54-novidades.md](54-novidades.md): um `### título` e alguns itens sobre o que quem usa ganha, com links para os documentos técnicos. A Release de cada candidata mostra essa seção |
| O pull request "Release vX.Y.Z" (`release` → `main`) | Mover o texto para `## vX.Y.Z (AAAA-MM-DD)` nos dois arquivos e deixar `_Nothing yet._` / `_Nada ainda._` em "Próxima versão". O job `release-notes` do `ci.yml` falha o pull request se o título não for `Release vX.Y.Z`, se um arquivo não tiver a seção da versão ou se "Próxima versão" ainda tiver texto. Uma promoção para a `main` sem commit `feat`, `fix`, `perf` ou breaking não publica versão e pode ter qualquer título; uma que os tem e não se chama `Release vX.Y.Z` falha |
| `finalize` | `.github/scripts/release-notes.sh <versão>` imprime a seção (a da própria final, ou "Next version" numa candidata) sem o título, com os links para outros documentos absolutos na tag da versão; o job a escreve acima da lista de commits com `gh release edit` antes de tirar a Release do rascunho. Sem seção, fica só a lista, com um aviso. Uma nova execução não a escreve duas vezes |

A Release é só em inglês; a página pt-BR tem um link a partir dela. O tom é de divulgação, mas fiel: o que está escrito existe naquela versão, está testado e tem link para onde é descrito. Uma versão que só corrigiu bugs ou atualizou dependências pode deixar "Próxima versão" vazia nas candidatas, mas uma final sempre tem a sua seção (uma linha basta).

## Publicação e metadados

| Destino | O que | Como | Liga quando |
|---|---|---|---|
| Docker Hub | `rafaelpontani/taba`, `rafaelpontani/taba-cli` | Secrets `DOCKERHUB_USERNAME` e `DOCKERHUB_TOKEN` (escopo **Read, Write, Delete**: com Read & Write as imagens sobem, mas `registry-descriptions.yml` não muda as descrições) | Sempre |
| GHCR | `ghcr.io/rafaelpontani/taba`, `taba-cli` e `charts/taba` | `GITHUB_TOKEN` (`packages: write`) | Sempre |
| GitHub Release | Binários, pacotes (inclusive os arquivos dos conectores sem registro, D70.3, e o jar do driver do OMB, D243), chart, `SHA256SUMS` | `GITHUB_TOKEN` | Sempre |
| crates.io | `taba-client`, depois `taba-cli` | Trusted Publishing (`rust-lang/crates-io-auth-action`); o primeiro publish de cada crate usa o secret `CARGO_REGISTRY_TOKEN` | Variável `PUBLISH_CRATES=true` |
| nuget.org | `Taba.Client`, `.Abstractions`, `.Extensions.DependencyInjection` (+ `.snupkg`) | Trusted Publishing (`NuGet/login`) | Variável `NUGET_USER` (a conta dona da política) |
| npm | `taba-client` (o conector Node.js, com a versão da release; uma candidata vai para a dist-tag `next`) | Trusted Publishing (`npm publish` por OIDC, D229) | Variável `CONNECTOR_NPM=true` |
| PyPI | `taba-client` (o conector Python, com a versão da release na forma da PEP 440; uma candidata é `0.3.9rc1`, que o `pip` só instala com `--pre`) | Trusted Publishing (`pypa/gh-action-pypi-publish`, `skip-existing`, D230) | Variável `CONNECTOR_PYPI=true` |
| RubyGems | `taba-client` (o conector Ruby, com a versão da release na forma do RubyGems; uma candidata é `0.3.9.rc1`, que o `gem` só instala com `--pre`) | Trusted Publishing: o job troca o seu token OIDC por uma chave de API de 15 minutos com `curl` e roda `gem push`; uma versão que já está no RubyGems é pulada (D232) | Variável `CONNECTOR_RUBYGEMS=true`; `RUBYGEMS_OWNER` (o id numérico da conta) para a primeira publicação a partir de um publisher pendente |
| Maven Central | `io.github.rafaelpontani:taba-client` (o conector Java, com a versão da release como está: o Maven ordena `0.3.9-rc.1` antes de `0.3.9`) | Sem Trusted Publishing: um token de usuário do Central Portal (secrets `MAVEN_CENTRAL_USERNAME`, `MAVEN_CENTRAL_PASSWORD`) e uma chave GPG própria (`MAVEN_GPG_PRIVATE_KEY`, `MAVEN_GPG_PASSPHRASE`). O job assina o jar, os jars de fontes e de javadoc e o pom, acrescenta `.md5` e `.sha1`, envia o bundle à API do Portal (`publishingType=AUTOMATIC`) e espera a validação; uma versão que já está no Maven Central é pulada (D242) | Variável `CONNECTOR_MAVEN=true` |
| Proxy de módulos do Go | `github.com/rafaelpontani/taba/connectors/go` (o conector Go): a tag `connectors/go/v<versão>` no commit da release, depois o proxy é consultado, o que a lista no pkg.go.dev | Nada a enviar: o job cria a tag com o `GITHUB_TOKEN` (D231) | Variável `CONNECTOR_GO=true` |
| Terraform Registry, OpenTofu Registry | `rafaelpontani/taba` (provider) | O repositório espelho `rafaelpontani/terraform-provider-taba` (D211): `TERRAFORM_MIRROR_TOKEN` empurra, os registries leem as Releases assinadas dele | Variável `TERRAFORM_PROVIDER_REPO` |
| npm, PyPI, nuget.org, plugin do Pulumi | `pulumi-taba`, `pulumi-taba`, `Taba.Pulumi`; os arquivos do plugin e o SDK Go no espelho `rafaelpontani/pulumi-taba` (D212, D213) | Trusted Publishing no npm, no PyPI e no nuget.org; `PULUMI_MIRROR_TOKEN` empurra para o espelho | Variáveis `PULUMI_NPM`, `PULUMI_PYPI`, `PULUMI_NUGET_USER`, `PULUMI_PROVIDER_REPO` (cada uma liga o seu destino) |

nuget.org e crates.io **não permitem apagar versão publicada**; os dois jobs são idempotentes (pulam a versão que já existe) e as candidatas saem como pré-release semver, que `cargo add`/`dotnet add` não escolhem sem pedir. Os jobs que publicam rodam no environment **`release`** (restrinja-o às branches `main` e `release`; a aprovação manual das finais é opcional).

**Metadados dos pacotes:**

- **NuGet** (`connectors/csharp/Directory.Build.props`): `RepositoryUrl`, `PackageProjectUrl`, `PackageReadmeFile`, build determinístico, SourceLink, `.snupkg`; o build passa `RepositoryCommit` (vira `<repository commit>` no `.nuspec`) e `PackageReleaseNotes` (o link da Release).
- **Cargo** (`connectors/rust/*/Cargo.toml`): `repository`, `homepage`, `readme`, `keywords`, `categories`; o `cargo publish` grava o commit em `.cargo_vcs_info.json`. Como o `set-version.sh` altera arquivos, o publish usa `--allow-dirty` e o arquivo marca `"dirty": true`; o vínculo verificável é o Trusted Publishing, que o crates.io mostra com o link da execução.
- **Imagens**: labels `org.opencontainers.image.{source,url,revision,version,created,licenses}`.

## Confiança: como verificar um artefato

Qualquer pessoa confere, sem confiar na palavra do repositório, que um artefato saiu deste workflow e de qual commit:

```bash
gh attestation verify oci://ghcr.io/rafaelpontani/taba:0.1.0 -R rafaelpontani/taba
cosign verify ghcr.io/rafaelpontani/taba:0.1.0 \
  --certificate-identity-regexp '^https://github.com/rafaelpontani/taba/.github/workflows/release.yml@refs/heads/(main|release)$' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
gh release download v0.1.0 -R rafaelpontani/taba && sha256sum -c SHA256SUMS
gh attestation verify taba-0.1.0-x86_64-unknown-linux-musl -R rafaelpontani/taba
```

> **Repositório privado:** as atestações do GitHub exigem repositório público (ou GitHub Enterprise Cloud), e uma assinatura de repositório privado apontaria para um workflow que ninguém vê. Enquanto o repositório é privado, o `plan` marca `signed=false`: atestações, assinaturas cosign e o Scorecard são pulados (o `verify` diz isso no resumo) e o resto do pipeline (a ordem, o digest único, as tags e os metadados dos pacotes) segue igual. Ao tornar o repositório público, eles ligam sozinhos.

O que sustenta essa confiança:

- **Actions fixadas por SHA** (com o comentário da versão) e atualizadas pelo Dependabot (`.github/dependabot.yml`: actions, o Rust dos workflows, cargo nos dois workspaces, nuget e as bases Docker; os PRs vão para a `release` com prefixo `ci`/`chore`, que não gera versão).
- **Permissões mínimas:** `permissions: {}` no topo e cada job pede só o que usa; `checkout` com `persist-credentials: false`.
- **Sem segredos de longa duração** para crates.io e nuget.org (OIDC); assinaturas keyless no log público do Sigstore (Rekor).
- **Lint dos workflows** (`actionlint`, `zizmor`), **auditoria das dependências** (`cargo audit`), **dependências fixadas** ([abaixo](#dependências-fixadas)) e **CodeQL** em todo PR, e o **OpenSSF Scorecard** público.
- [SECURITY.md](../../SECURITY.md): como relatar uma vulnerabilidade e quais versões recebem correção.

### Dependências fixadas

A verificação `Pinned-Dependencies` do OpenSSF Scorecard baixa a nota pública por toda dependência que um Dockerfile, um workflow ou um script de shell baixa sem hash (D226). O job `pinned-dependencies` do `ci.yml` roda a mesma verificação no pull request e falha com qualquer aviso, para uma mudança que baixaria a nota do `main` não chegar lá. Localmente, antes de abrir um pull request para `release` ou `main`:

```bash
.github/scripts/pinned-deps.sh   # curl, tar, sha256sum; fora do Linux, também o Docker
```

Ele baixa o binário do Scorecard numa versão fixa (conferido pelo sha256) e examina o que o git commitaria (os arquivos versionados e os novos que não são ignorados). Como corrigir cada tipo de aviso:

| Aviso | Correção |
|---|---|
| `containerImage not pinned by hash` | `FROM imagem:tag@sha256:<digest>` (a tag fica para leitura; `docker buildx imagetools inspect imagem:tag` dá o digest). A pasta entra no ecossistema `docker` do `.github/dependabot.yml` (`chore` quando nada publicado é construído dela) |
| `GitHubAction not pinned by hash` | `uses: dono/action@<sha do commit> # vX.Y.Z` |
| `npmCommand not pinned by hash` | `npm ci` com um `package-lock.json` versionado, nunca `npm install` ou `npm i <pacote>` (exemplos: `connectors/gateway-contract/drivers/node/sdk-*`, `connectors/pulumi/scripts/pins/nodejs`) |
| `pipCommand not pinned by hash` | `pip install --require-hashes -r <arquivo>` com um arquivo de requisitos gerado por `pip-compile --generate-hashes` (exemplos: `connectors/gateway-contract/drivers/python/requirements-*.txt`, `connectors/pulumi/scripts/pins/requirements-build.txt`) |
| `downloadThenRun` / `pipeCommand` | Não passar um download direto para um shell; baixar uma versão fixa e conferir o sha256 antes de executar |

Os comandos que regeneram as travas estão nos READMEs ao lado delas ([contrato do gateway](../../connectors/gateway-contract/README.md#pinned-dependencies), [travas do Pulumi](../../connectors/pulumi/scripts/pins/README.md)). As linhas `Info: Possibly incomplete results: error parsing shell code` não baixam a nota: são strings `bash -c "..."` com `$(...)` que o analisador do Scorecard não lê.

### Vulnerabilidades conhecidas

O check `Vulnerabilities` do OpenSSF Scorecard roda o OSV scanner em todo arquivo de trava da `main` (os dois `Cargo.lock`, os `go.mod` dos providers Terraform e Pulumi e do SDK Go do Pulumi, os requirements e `package-lock.json` dos drivers do contrato do gateway e das travas do Pulumi) e baixa a nota a cada aviso aberto. A correção é atualizar a dependência para uma versão corrigida, na mesma trava e com os mesmos comandos de regeneração de cima; para o SDK Go do Pulumi, que o `generate.sh` refaz a cada execução, as versões corrigidas são pisos em `SDK_FLOORS` de [`connectors/pulumi/scripts/generate.sh`](../../connectors/pulumi/scripts/generate.sh). Um aviso sem correção que a trava consiga receber é ignorado por um `osv-scanner.toml` ao lado dessa trava (o scanner lê o da pasta do arquivo de trava), uma entrada por aviso, com o motivo e uma data de revisão (`ignoreUntil`) (D227). Hoje são quatro: as variantes `old` dos drivers Python e Node do contrato do gateway (SDKs de antes da troca do protocolo Query, que pedem `urllib3`, `@smithy/config-resolver`, `fast-xml-parser` e `uuid` de linhas sem correção), o provider Pulumi (`golang.org/x/crypto/openpgp`, importado pelo `pulumi-terraform-bridge`, sem versão corrigida, e `otlptrace`) e o seu SDK Go (`otlptrace`: o GHSA-fjhj-hvgg-j937 lista o módulo sem versão corrigida, embora o código afetado tenha saído dele na 1.3.0). O do SDK Go é copiado de `scripts/pins/go/` pelo `generate.sh`. O job `vulnerabilities` do `ci.yml` roda o scan em todo pull request e falha com qualquer aviso aberto; o `vulnerabilities.yml` roda todo dia na `main` e na `release`, porque um aviso publicado depois do merge baixa a nota sem mudança nenhuma no repositório (o job `rust-audit` já existia, e os avisos RustSec de novembro de 2026 chegaram à `main` assim). Localmente, antes do pull request (precisa de Docker fora do Linux):

```
.github/scripts/vulnerabilities.sh
```

O script baixa o OSV scanner de uma versão fixa, confere o sha256 e varre uma cópia do que o git commitaria (sem `target/` nem `node_modules/`). Roda com `--no-resolve`: o `pom.xml` do driver do OMB depende do conector Java do repositório, que não está no Maven Central nessa versão, e a resolução transitiva dele derrubaria o scan inteiro; as travas são lidas como estão.

### Fuzzing

O check `Fuzzing` do OpenSSF Scorecard procura uma integração de fuzzer; o repositório tem o ClusterFuzzLite (`.clusterfuzzlite/`: `project.yaml`, um `Dockerfile` sobre o builder Rust do OSS-Fuzz fixado por digest, e `build.sh`). Os alvos são um crate cargo-fuzz, [`crates/taba-node/fuzz`](../../crates/taba-node/fuzz) (workspace próprio, fora do `cargo test` e do `cargo clippy` do servidor), um por decodificador que lê os bytes de um cliente antes de a assinatura ou o conteúdo serem conferidos: `gateway_sqs_query` e `gateway_sns_query` (os formulários do protocolo Query), `gateway_sqs_json` (o protocolo JSON), `gateway_sigv4` (o cabeçalho `Authorization`, o `X-Amz-Date` e a decodificação de percentuais), `gateway_names` (receipt handles, nomes de fila e de tópico, ARNs de assinatura) e `gateway_amqp` (os frames, métodos e cabeçalhos de conteúdo do AMQP 0-9-1 e as respostas PLAIN e AMQPLAIN, lidos antes de o token ser conferido), e `stream_batch` (os bytes RecordBatch v2 de uma publicação num stream ou do fetch de uma réplica: o cabeçalho, o CRC e cada registro com seus cabeçalhos, [53](53-streams.md#armazenamento)). Um alvo só chama a função: qualquer panic, overflow ou erro de memória é um crash (D228). O `fuzzing.yml` faz fuzzing em todo pull request para `main`/`release` por 5 minutos, só nos alvos que a mudança alcança (`code-change`), e todo dia na `main` em todos os alvos por 30 minutos (`batch`); um crash falha a execução e o log traz a entrada que o reproduz. O corpus não é guardado entre execuções (não há repositório de armazenamento), e o workflow fica fora dos checks obrigatórios. Localmente (nightly e cargo-fuzz):

```
cd crates/taba-node
cargo +nightly fuzz run gateway_sqs_query -- -max_total_time=60
```

O mesmo build do CI, em Docker: `docker build -t taba-cflite -f .clusterfuzzlite/Dockerfile .` e depois `docker run --rm -e SANITIZER=address -e FUZZING_LANGUAGE=rust taba-cflite compile`. Um crash é corrigido no decodificador com um teste unitário que tem a entrada, ao lado do módulo; um decodificador novo de entrada externa ganha o seu alvo na mesma mudança. O `crates/taba-node/fuzz/Cargo.lock` é mais um arquivo de trava que o OSV scanner lê ([acima](#vulnerabilidades-conhecidas)).

### Configuração do repositório (fora do código)

| Onde | O quê |
|---|---|
| Rulesets de branch (`main`, `release`) | PR obrigatório, os checks do `ci.yml`, sem force-push, sem apagar |
| Ruleset de tag (`v*.*.*`) | Só o GitHub Actions cria; ninguém atualiza nem apaga. As flutuantes (`v0`, `v0.1`, `v0.1-rc`) não casam com o padrão e podem mover |
| Pages | Source: GitHub Actions; o environment `github-pages` restrito a `main` ([Site da documentação](#site-da-documentação)) |
| Releases | **Immutable Releases** ligado: depois de publicada, nem a tag nem os assets mudam |
| Environment `release` | Restrito às branches `main` e `release`; guarda os secrets do Docker Hub e os do provider Terraform (`TERRAFORM_GPG_PRIVATE_KEY`, `TERRAFORM_GPG_PASSPHRASE`, `TERRAFORM_MIRROR_TOKEN`) o token do espelho do Pulumi (`PULUMI_MIRROR_TOKEN`) e os do Maven Central (`MAVEN_CENTRAL_USERNAME`, `MAVEN_CENTRAL_PASSWORD`, `MAVEN_GPG_PRIVATE_KEY`, `MAVEN_GPG_PASSPHRASE`) |
| Variáveis | `PUBLISH_CRATES`, `NUGET_USER`, `DOCKERHUB_NAMESPACE` (padrão `rafaelpontani`), `TERRAFORM_PROVIDER_REPO`, `PULUMI_PROVIDER_REPO`, `PULUMI_NPM`, `PULUMI_PYPI`, `PULUMI_NUGET_USER`, `CONNECTOR_NPM`, `CONNECTOR_PYPI`, `CONNECTOR_RUBYGEMS`, `RUBYGEMS_OWNER`, `CONNECTOR_MAVEN`, `CONNECTOR_GO` |
| crates.io / nuget.org / npm / PyPI / RubyGems | O trusted publisher: repositório `rafaelpontani/taba`, workflow `release.yml`, environment `release` |
| Maven Central | A conta do [Central Portal](https://central.sonatype.com) com login pelo GitHub, que verifica sozinha o namespace `io.github.rafaelpontani`; um token de usuário (View Account → Generate User Token); uma chave GPG (RSA 4096, só assinatura) cuja chave pública está no `keyserver.ubuntu.com` e no `keys.openpgp.org` |

### Site da documentação

O site da documentação ([rafaelpontani.github.io/taba](https://rafaelpontani.github.io/taba/pt-BR/), [24-convencoes.md](24-convencoes.md#site-da-documentação)) é montado em todo pull request e publicado só a partir de `main` (D269).

- **Pull request:** o job `docs-site` do `ci.yml` roda `npm ci`, `npm run build` (o VitePress falha com página que não existe, menu que cita página nenhuma ou erro de template), `npm run check` (âncoras e imagens do build) e `npm run check-examples` (os tutoriais mostram os programas de exemplo como são) em `site/`. Os programas em si rodam no `connector-contract` (`connectors/examples/run.sh`, os cinco tutoriais em curl e nos oito conectores, na imagem do nó dos testes de contrato).
- **Publicação:** `docs-site.yml`, num push para `main` que muda `doc/`, `openapi/`, `site/` ou os programas de exemplo, e à mão: o mesmo build, `actions/upload-pages-artifact` e `actions/deploy-pages`, com `pages: write` e `id-token: write` só no job de deploy, environment `github-pages` e grupo de `concurrency` `pages` (sem cancelar no meio).
- **Dependências:** `site/package.json` com versões exatas e `site/package-lock.json` (`npm ci`), atualizadas pelo Dependabot (`npm` em `/site`, `chore`); o lock file é varrido pelo `vulnerabilities.sh` como os outros.
- **O que o mantenedor faz uma vez (não um agente):** Settings → Pages → Source: **GitHub Actions**; restringir o environment `github-pages` à branch `main`; pôr a URL do site no "About" (website) do repositório. Enquanto o Pages não estiver ligado, o `docs-site.yml` falha no passo de deploy.

### Provider Terraform

O provider é empacotado a cada versão e, desde a `v0.3.8-rc.3`, publicado nos registries pelo espelho (D211, [40-terraform.md](40-terraform.md#publicação)). O mantenedor configurou isso uma vez, com os passos abaixo (guardados para refazer: uma chave nova, um token novo, outro repositório); sem a variável `TERRAFORM_PROVIDER_REPO` o job `terraform-registry` não roda e os zips ficam só na Release.

1. **O repositório espelho:** público, `rafaelpontani/terraform-provider-taba`. Pode ser criado vazio: o primeiro `mirror.sh` empurra a branch `main` e, dali em diante, troca a árvore dele a cada versão.
2. **A chave de assinatura:** uma chave **RSA** (4096 bits; o Terraform Registry recusa ECC), com senha, usada só para isso: `gpg --full-generate-key` (tipo "RSA and RSA"), depois `gpg --armor --export-secret-keys <id>` para a secreta e `gpg --armor --export <id>` para a pública.
3. **O token do espelho:** um token de acesso pessoal fine-grained (Settings → Developer settings → Fine-grained tokens) com o dono `rafaelpontani`, **Only select repositories** = `terraform-provider-taba`, a permissão **Contents: Read and write** (Metadata só leitura vem junto) e uma data de vencimento; nada em `rafaelpontani/taba`. No formulário atual a permissão entra por **Add permissions** → Contents, depois **Read and write**; um token só com o repositório escolhido clona, mas o push dele recebe `403`. O `GITHUB_TOKEN` de um workflow não escreve em outro repositório.
4. **No ambiente `release`** de `rafaelpontani/taba`: os segredos `TERRAFORM_GPG_PRIVATE_KEY` (a chave secreta em ASCII armor), `TERRAFORM_GPG_PASSPHRASE` e `TERRAFORM_MIRROR_TOKEN`; depois a variável do repositório `TERRAFORM_PROVIDER_REPO=rafaelpontani/terraform-provider-taba` (por último: é ela que liga o job). Os prompts do `gh secret set` são iguais, então é fácil trocar um pelo outro, e isso só aparece no job: o token na senha dá `gpg: signing failed: Bad passphrase`, a senha no token dá `URL rejected: No host part in the URL` no `mirror.sh`. Para gravar a senha só quando ela assina, como o job faz:

   ```bash
   read -rsp "senha: " P; echo
   echo teste | gpg --batch --pinentry-mode loopback --passphrase "$P" -u <id> --clearsign >/dev/null \
     && printf "%s" "$P" | gh secret set TERRAFORM_GPG_PASSPHRASE --env release -R rafaelpontani/taba
   unset P
   ```
5. **Depois da primeira Release no espelho:**
   - **Terraform Registry:** a publicação passou para dentro do **HCP Terraform** (o registry.terraform.io/sign-in só leva até lá). No app.terraform.io, numa organização (`taba`), **Registry → Public namespaces**: reivindicar o namespace `rafaelpontani` (isso instala o GitHub App do HCP Terraform na conta; um bloqueador de pop-up faz falhar), pôr a chave pública em **Settings → GPG keys** do namespace e depois **Publish provider** com o repositório espelho (categoria Communication & Messaging). Um namespace pertence a uma organização só.
   - **OpenTofu Registry:** os formulários de issue de `opentofu/registry`, **Submit new Provider** (`rafaelpontani/terraform-provider-taba`) e **Submit new Provider Signing Key** (namespace `rafaelpontani`, a chave pública); só pelo formulário no navegador, não pelo `gh`. Um bot valida cada um e abre um pull request que o time do OpenTofu aceita.

   Os registries leem as Releases seguintes sozinhos.

O token vence: renove-o antes da data, ou o job falha no `mirror.sh` depois de todo o resto publicado (o job pode rodar de novo para a mesma versão: o `mirror.sh` é idempotente).

### Provider Pulumi

O provider é empacotado a cada versão e publicado pelo espelho e pelos três registries de pacotes (D212, D213, [41-pulumi.md](41-pulumi.md#publicação)). **Tudo isso está configurado e roda a cada versão**: o espelho desde a v0.3.9, o nuget.org desde a 0.3.11, o npm desde a 0.3.17 e o PyPI desde a 0.3.18. Os passos abaixo são o que o mantenedor criou uma vez, guardados para refazer (um repositório novo, um token vencido). Cada destino é independente, e a variável dele é o último passo (liga o job); sem ela, o job não roda e os arquivos ficam só na Release.

1. **O repositório espelho:** público, `rafaelpontani/pulumi-taba`, criado vazio. O primeiro `mirror.sh` empurra a `main`; dali em diante ele troca a árvore a cada versão e cria as tags `vX.Y.Z` e `sdk/vX.Y.Z` e a Release.
2. **O token do espelho:** um token de acesso pessoal fine-grained com o dono `rafaelpontani`, **Only select repositories** = `pulumi-taba`, a permissão **Contents: Read and write** e uma data de expiração; nada em `rafaelpontani/taba` (o `GITHUB_TOKEN` de um workflow não escreve em outro repositório). Um token que só lê clona mas recebe `403` no push; um valor errado recebe `401` no clone. Defina-o sem o valor passar pelo histórico nem pela tela:

   ```bash
   read -rsp "token: " T; echo
   printf "%s" "$T" | gh secret set PULUMI_MIRROR_TOKEN --env release -R rafaelpontani/taba
   unset T
   gh variable set PULUMI_PROVIDER_REPO --body rafaelpontani/pulumi-taba -R rafaelpontani/taba   # por último
   ```
3. **npm** (`pulumi-taba`, sem escopo como o `taba-client`, D229): um trusted publisher só se define num pacote que já existe, então a primeira versão é publicada à mão com o `.tgz` da Release, com o mantenedor logado (`npm login --auth-type=web`, depois `npm publish <arquivo> --access public`, que pede o 2FA); nenhum token de acesso é criado. Depois, no pacote, **Settings → Trusted Publisher**, escolha GitHub Actions: repositório `rafaelpontani/taba`, workflow `release.yml`, environment `release`, e marque **Allow npm publish** (desde setembro de 2026 um trusted publisher novo só permite `npm stage publish`). A configuração expira se o workflow não publicar em 2 dias, então faça-a logo antes de uma candidata. Em seguida, `gh variable set PULUMI_NPM --body true -R rafaelpontani/taba`. O `repository` do `package.json` gerado precisa ser `rafaelpontani/taba` (o npm o confere com o workflow): o `scripts/generate.sh` o escreve. O conector Node.js `taba-client` foi configurado do mesmo jeito, com a variável `CONNECTOR_NPM`.
4. **PyPI** (`pulumi-taba`): na conta, **Publishing → Add a new pending publisher** (funciona antes de o projeto existir): projeto `pulumi-taba`, dono `rafaelpontani`, repositório `taba`, workflow `release.yml`, environment `release`. O PyPI recusa um segundo publisher pendente com o mesmo repositório, workflow e environment, e um token escolhe o publisher pendente mais específico, então configure um projeto novo de cada vez: espere o primeiro existir antes de registrar o publisher pendente do seguinte (D230). Em seguida, `gh variable set PULUMI_PYPI --body true -R rafaelpontani/taba`.
5. **nuget.org** (`Taba.Pulumi`): a política de Trusted Publishing da conta que já publica o `Taba.Client` (repositório `rafaelpontani/taba`, workflow `release.yml`, environment `release`) é a mesma, então `PULUMI_NUGET_USER` tem o valor de `NUGET_USER`. Um id de pacote é reservado pelo primeiro push: se a política não cobrir um id novo, publique a primeira versão à mão com uma chave de API cujo escopo inclua `Taba.Pulumi`. Em seguida, `gh variable set PULUMI_NUGET_USER --body <conta> -R rafaelpontani/taba`.

A primeira versão publicada é o teste da cadeia inteira: use um candidato (`-rc.N`), que vai para a tag `next` do npm e para uma pré-release no PyPI e no GitHub, e confira como um usuário faria (`pulumi plugin install ... --server github://api.github.com/rafaelpontani/pulumi-taba` e um programa que instala o pacote da linguagem). A listagem no Pulumi Registry é uma etapa à parte, depois da primeira versão final ([roadmap](32-roadmap.md)). Uma versão publicada não se apaga do npm, do PyPI nem do nuget.org, então um erro vira uma versão nova.

O token do espelho expira: renove-o antes da data, ou o job falha no `mirror.sh` depois de os pacotes estarem publicados (o job pode rodar de novo para a mesma versão: é idempotente).

## O que ainda não está automatizado

- 🟡 **Job de integração**: os testes de contrato dos conectores (`contract-connectors.yml`) e os dos gateways (`contract-gateway.yml`, `contract-gateway-broker.yml`) **rodam no CI**, em pull requests para `release`. O `docker/validate.sh` roda no `release.yml` (job `validate`), antes da tag de cada versão. `connectors/csharp/scripts/integration.sh` **não roda no CI**: existe e funciona à mão.
- ⬜ Os casos e2e do chart (`deploy/helm/tests/run.sh 01 05 …`, com kind) rodam à mão.
- ⬜ Publicação do conector PHP no Packagist (Rust, C#, Node.js, Python, Ruby, Java e Go estão automatizados; PRB-079). Enquanto isso o arquivo dele vai para a Release (job `connector-packages`).
- ⬜ Verificação automática da **documentação** no CI: ver `doc/pt-BR/scripts/verificar.mjs` abaixo.

## Verificação automática desta documentação

`node doc/pt-BR/scripts/verificar.mjs` (da raiz) confere, sem rede e sem compilar:

| Verificação | Falha quando |
|---|---|
| Links Markdown entre arquivos de `doc/pt-BR` e para o repositório | O arquivo ou a âncora não existe |
| Metadados | Falta `resumo`, `status`, `verificado-em` ou `fontes` no topo, ou falta a seção "Fontes e provas" |
| Metadados em YAML válido (todas as pastas de idioma) | Um valor sem aspas tem `: ` ou ` #`, ou começa com um indicador do YAML (`` ` `` `[` `{` `"` …): a página do GitHub e o preview do VS Code não conseguem ler o bloco. `node doc/pt-BR/scripts/metadados.mjs --corrigir` põe esses valores entre aspas duplas |
| Parâmetros de configuração | Uma chave de `config/params/mod.rs` não aparece em [22-configuracao.md](22-configuracao.md), ou o documento cita uma chave inexistente |
| Códigos de erro | Um `ErrorCode` do código não aparece em [19-erros-e-limites.md](19-erros-e-limites.md) (ou vice-versa) |
| Rotas | Uma rota registrada no código (`.route(…)` e o mapa do cluster) não é citada nos documentos de API |
| Casos de uso | Um `UC-…` citado nos documentos não existe nos cartões de 26a/26b |
| Métricas | Uma métrica de `telemetry/metrics/defs.rs` não aparece em [13-observabilidade.md](13-observabilidade.md) |
| Diagramas | Toda imagem `../diagrams/img/…` existe, e todo bloco `🖼️ DIAGRAMA PLANEJADO` que sobrar traz `tipo:` e `objetivo:` |

Um segundo script, `node doc/pt-BR/scripts/verificar-idiomas.mjs`, confere que as pastas de idioma dizem a mesma coisa: todo documento existe em todas as pastas (pelo prefixo numérico), os metadados têm as chaves de cada idioma (`summary`, `sources`, `verified-on` em `en-US`), links e âncoras resolvem dentro de cada pasta, e os códigos `UC-…`, `D…` e `PRB-…`, os blocos de código, as imagens e as tabelas são os mesmos dos dois lados. Os dois podem entrar no CI como um job de PR barato (só Node).

## Fontes e provas

- `.github/workflows/{ci,build-server,build-connector-rust,build-connector-csharp,contract-connectors,contract-gateway,contract-gateway-broker,release,scorecard,codeql,vulnerabilities,fuzzing,docs-site,registry-descriptions}.yml`, `.github/codeql/codeql-config.yml`, `.clusterfuzzlite/`, `crates/taba-node/fuzz/`, `.github/actions/node-binary/action.yml`, `.github/actions/rust/action.yml`, `.github/rust-toolchain.toml`, `.github/scripts/set-version.sh`, `.github/scripts/package-connectors.sh`, `docker/hub/`, `.github/dependabot.yml`, `.releaserc.json`, `.github/actions/{registry-login,provenance}/action.yml`, `Dockerfile`, `Dockerfile.ci`, `docker-compose.dev.yml`, `docker/validate.sh`, `docker/cluster.sh`, `connectors/csharp/Directory.Build.props`, `connectors/rust/{Cargo.toml,client/Cargo.toml,cli/Cargo.toml}`, `SECURITY.md`.
- Decisões: D159 a D163, D226 a D228, D269, D348, D365 ([30-decisoes.md](30-decisoes.md)).
- Casos de uso: não há casos `UC-` de pipeline; a validação é `docker/validate.sh` ([25-testes.md](25-testes.md)), rodado pelo job `validate`.

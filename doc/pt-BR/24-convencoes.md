---
título: Convenções
resumo: As regras de quem altera o código — idioma, estrutura de pastas, regras de código Rust, convenções da API e da configuração, testes, documentação, diagramas, commits — e o checklist ao terminar uma mudança.
tipo: guia
status: estável
verificado-em: 2026-12-23
fontes: [AGENTS.md, Cargo.toml, crates/taba-node/src, crates/taba-node/tests, .releaserc.json, doc/diagrams, site, connectors/examples]
---

# Convenções

> Este é o guia humano das regras que o `AGENTS.md` da raiz dá a agentes de IA. Em caso de dúvida, o `AGENTS.md` e o código valem.

## Idioma

| O quê | Idioma |
|---|---|
| **Documentação** | Uma pasta por idioma em `doc/`, com o código do idioma: `doc/pt-BR/` (português do Brasil) e `doc/en-US/` (inglês dos EUA). **Toda mudança vale para todas as pastas** (ver [Documentação em vários idiomas](#documentação-em-vários-idiomas)) |
| **Nomes no código**: variáveis, funções, tipos, módulos, campos, **testes**, chaves de configuração, rotas, **códigos de erro**, eventos | **Inglês**. Nada de identificador em português, **nem em teste** |
| **Comentários** e **mensagens para o usuário** (erro da API, log, ajuda da linha de comando) | **Inglês**. Todo o código, inclusive o texto de uma linha de log, é em inglês |
| **Nomes em disco**: tabelas e colunas do SQLite, `_topic.db`, `${topic}`, chaves do `state` | Inglês |
| **Raiz do repositório** (`README.md`, `AGENTS.md`) | **en-US** (`README-pt-BR.md` é a versão em português do README) |

## Documentação em vários idiomas

- Cada idioma fica numa pasta própria, `doc/<idioma>/` (hoje `pt-BR` e `en-US`), com os **mesmos arquivos**: o prefixo numérico (`NN-`) é a identidade do documento, e o resto do nome está no idioma da pasta (`22-configuracao.md` em `pt-BR`, `22-configuration.md` em `en-US`). `README.md`, `llms.txt` e os `scripts/` seguem a mesma regra.
- **Toda mudança na documentação deve ser aplicada a todas as pastas de idioma** na mesma alteração: o conteúdo, os metadados (`verificado-em` / `verified-on`), a seção "Fontes e provas" e os links. Uma pasta que fica para trás faz a documentação se contradizer. Quem não domina um idioma altera as outras pastas mesmo assim e registra a lacuna no [roadmap](32-roadmap.md) (um `PRB-NNN` com o nome do arquivo), em vez de deixá-la em silêncio.
- O que é **identificador ou saída do programa** não se traduz em idioma nenhum: rotas, chaves, códigos de erro, campos JSON, códigos `UC-…` e o que o servidor devolve hoje (o `message` de um erro e o texto dos logs, em inglês).
- Os arquivos gerados (`26a`, `26b`, `30`, `31`) saem por idioma dos scripts de cada pasta; edite a fonte, não a saída.
- Para acrescentar um idioma: copie uma pasta completa para `doc/<idioma>/`, traduza, ponha o idioma na tabela de [`doc/README.md`](../README.md) e nas tabelas de tradução dos diagramas ([Índice dos diagramas](#índice-dos-diagramas)).

## Estrutura de pastas

```
taba/
  Cargo.toml                    workspace do servidor (um crate)
  crates/taba-node/             o servidor: biblioteca `taba_node` + binário `taba`
    src/                        módulos (mapa em 04-arquitetura.md)
    tests/                      testes de integração e de cluster
      common/                   TestNode, TestCluster, real.rs, otlp.rs
      uc_coverage.rs            confere os códigos de caso de uso
  connectors/                   conectores (uma pasta por linguagem; workspace próprio para o Rust)
    rust/{client,cli}/  csharp/  README.md
  docker/                       cluster.sh, validate.sh, seed-demo.sh, haproxy.cfg, test-cpu.sh
  Dockerfile  Dockerfile.ci  docker-compose.yml
  examples/csharp-console/      exemplo de uso do conector C#
  doc/                          README.md, diagrams/, uma pasta por idioma
  doc/pt-BR/                    esta documentação
  doc/en-US/                    a mesma documentação em inglês
  site/                         o site da documentação (VitePress), montado a partir de doc/
  connectors/examples/          run.sh e os programas curl dos tutoriais (os outros: connectors/<linguagem>/examples/)
  doc/plans/                    planos em desenvolvimento (só nas branches de trabalho; nunca em release ou main)
  .github/                      workflows, actions e scripts
```

**`doc/plans/`** é a única parte de `doc/` que não descreve o código como ele está: guarda planos ainda em desenvolvimento, existe só na branch de trabalho, é apagada quando o plano é executado (o que ele decidiu vai para a documentação permanente) e é barrada de `release` e `main` pelo job `Development plans` do `ci.yml` ([AGENTS.md](../../AGENTS.md#development-plans-docplans)).

**Módulo** = pasta com `mod.rs` + `tests.rs` lado a lado; o `mod.rs` **começa com um comentário `//!`** que diz o que o módulo faz e em que documento está o desenho, e **termina** com `#[cfg(test)] mod tests;`. Os testes unitários **ficam no arquivo irmão**, não dentro do código.

## Regras de código (Rust)

- **Direção das dependências** `core ← storage ← engine ← cluster ← http ← node`: cada módulo conhece só os da esquerda. `core` não importa ninguém ([04-arquitetura.md](04-arquitetura.md)). Um **trait** fica na camada **mais baixa** de que o chamador precisa, junto das implementações real e de teste.
- **Passar mensagens, não compartilhar estado.** O escritor único por banco é uma fila de comandos executada uma de cada vez; prefira isso a `Arc<Mutex<…>>` espalhado.
- **Nunca segurar um lock durante um `.await`.**
- **Nunca chamar, com um guard na mão, algo que trava o mesmo `Mutex` de novo.** O `std::sync::Mutex` não é reentrante: a thread bloqueia em si mesma, sem erro e sem log. Um guard criado no escrutínio de um `match`, `if let`, `while let` ou `for` vive até o fim desse bloco, então tire o valor antes (`let known = self.lock().get(k).cloned();`) e use-o depois. Quando duas travas forem necessárias, pegue-as na mesma ordem em todo lugar (o mapa de peers, depois o estado do peer). O `clippy::significant_drop_in_scrutinee` está ligado no workspace e o CI falha nele ([36f-problemas-conhecidos.md](36f-problemas-conhecidos.md#ki-006-um-accept-de-canal-que-travou-os-peers-duas-vezes), D179).
- **SQLite fora do executor assíncrono** (`rusqlite` é síncrono): thread dedicada ou `spawn_blocking`; leituras longas usam conexões próprias em WAL.
- **Sem `unwrap()` fora de testes.** Erros usam um tipo próprio (`TabaError`) que mapeia direto para o catálogo de códigos.
- **Cancelamento limpo:** toda tarefa de fundo recebe um `CancellationToken` (é o que o drain usa).
- **Tudo que toca o mundo fica atrás de um trait** (`Transport`, `Clock`), para os testes injetarem rede e tempo.
- **Comente como o código vizinho** (densidade e estilo); não introduza padrões novos sem necessidade.

## Convenções da API

Detalhadas em [15-api-visao-geral.md](15-api-visao-geral.md). Em resumo:

- JSON `camelCase`, datas RFC 3339 UTC com milissegundos, durações em **segundos inteiros**, IDs **GUID v7** em minúsculas.
- **Todo erro é um `ErrorCode` do catálogo** (`core/error`) com **status fixo**. **Código novo no catálogo exige a linha em [19-erros-e-limites.md](19-erros-e-limites.md) e o caso na tabela de teste.**
- Campo desconhecido na requisição → `400 validation.unknown-field`; **na resposta, ignore o que não conhece**.
- O status vai só na linha HTTP; o `Retry-After` só no cabeçalho.
- Rota nova: define permissão, categoria de rate limit e status; atualize [16](16-api-cliente.md)/[17](17-api-operacao.md)/[18](18-api-cluster.md).

## Convenções de configuração

`config/params/mod.rs` é a **tabela de chaves e padrões** (fonte única). **Parâmetro novo entra na tabela _e_ no `Config`**; um teste confere que todo parâmetro da tabela é lido. Chave desconhecida no `.yml` é recusada. Variável: `TABA_` + chave em maiúsculas, `.` e `-` → `_`. Duração sempre com unidade. Documente em [22-configuracao.md](22-configuracao.md) (e o padrão efetivo, se o código aplica um que a tabela não tem).

## Testes

Resumo (detalhes em [25-testes.md](25-testes.md)):

- Cada teste **cita os casos de uso** que cobre numa linha `/// UC: UC-XXX-NNN` logo acima do `#[test]`. O `uc_coverage` falha se o código não existir.
- Teste unitário no `tests.rs` irmão; integração em `tests/`; cluster em `tests/` com `TestCluster`; conectores têm testes próprios que também citam `UC`.
- **Nomes de teste em inglês** e descritivos (`creating_a_queue_returns_201_with_location_and_the_defaults`).
- **Um teste nunca espera um tempo fixo**: espera um estado ou um evento de diagnóstico que o nó emite, com timeout só como rede de segurança ([como](25-testes.md#esperar-um-sinal-não-um-tempo), D246).

## Comandos do dia a dia

```bash
cargo build
cargo test                                            # unitários e de integração
cargo clippy --all-targets -- -D warnings
cargo fmt --all
cargo test --test uc_coverage -- --nocapture          # placar dos casos de uso
cargo run -- init --out ./secrets                     # certificado e token raiz

cd connectors/rust && cargo test --workspace --all-features && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all
cd connectors/csharp && dotnet test Taba.Client.Tests
cd connectors/go && go test -race .                    # Go 1.7+ (GOPATH or modules)
cd connectors/php && php tests/run.php                 # PHP 5.6+
cd connectors/ruby && ruby -Ilib -Itest -e 'Dir["test/*_test.rb"].each { |f| require File.expand_path(f) }'   # Ruby 2.1+

docker compose -f docker-compose.yml -f docker-compose.dev.yml up --build -d   # cluster de 3 nós, imagem local
docker/validate.sh                                    # validação de ponta a ponta (≈ 5 min)
```

**Antes de fechar** mudança que afete **cluster, canal, Compose ou conectores**, rode `docker/validate.sh`.

### Ambiente (armadilhas conhecidas)

- **Disco:** o `target/` cresce rápido. O perfil `dev` guarda só as tabelas de linha (`debug = "line-tables-only"`), mas `cargo clean -p taba-node` apaga os binários de teste velhos (cada mudança deixa um novo). Com pouco espaço, use `CARGO_INCREMENTAL=0` ou apague `target/debug/incremental`. "no space on device" do `rustc` e `LNK1180` do `link.exe` são isso.
- **SQLite:** o `rusqlite` compila a SQLite embutida (`bundled`): o build precisa de um **compilador C** (MSVC, `gcc` ou `clang`). No alvo `-gnu` do Windows, o `cc` não pode achar o `gcc` do Cygwin.
- **Windows com Git Bash:** o `link.exe` do coreutils esconde o do MSVC. Se o link falhar, use `cargo +stable-x86_64-pc-windows-gnu …` (`rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal`). Comandos Docker com caminhos precisam de `MSYS_NO_PATHCONV=1`.
- **Build do site no Windows:** `vitepress build` falha em `resolvePageImports` (`reading 'imports'`) quando a pasta atual tem o drive em minúscula (`c:\`, como o terminal do VS Code abre); de `C:\` funciona (`cmd //c "cd /d C:\caminho\do\taba\site && npx vitepress build"`). No Linux (CI) não acontece.
- **Executável em uso:** no Windows, `cargo test` falha com "Acesso negado" ao remover `target/debug/taba.exe` se um nó compilado ainda estiver rodando.

## Ao terminar uma implementação

Na **mesma mudança** do código:

1. **Corrija o `.md` técnico** quando o código decidiu algo que o documento não dizia ou contraria. O desenho vive nos documentos, e o código é conferido contra eles.
2. **Decisão firme** → [30-decisoes.md](30-decisoes.md) (na doc histórica: `08a`); **limite** → o próprio `.md` técnico, na seção de limites; **trabalho futuro** ou **escolha de desenho** ainda por fazer → [roadmap](32-roadmap.md) (abaixo).
3. **Casos de uso** novos ou mudados entram como cartão (`### UC-XXX-NNN`) em [26a](26a-casos-de-uso-implementados.md) (com teste) ou [26b](26b-casos-de-uso-planejados.md) (sem teste), nas duas línguas, e cada teste os cita com `/// UC:`. Um caso sem teste fica em 26b, com a razão no próprio cartão. `cargo test --test uc_coverage` confere os códigos citados.
4. **Módulo novo** entra no mapa de [04-arquitetura.md](04-arquitetura.md), e o `mod.rs` dele começa com `//!`.
5. **Parâmetro novo**: tabela, `Config`, [22-configuracao.md](22-configuracao.md). **Erro novo**: catálogo, [19-erros-e-limites.md](19-erros-e-limites.md), teste.

### O que fica em aberto

Toda implementação que descobre algo em aberto o registra **na mesma mudança**, sem notas soltas:

- **Bug** (um comportamento errado que um teste pode mostrar): um teste orientado a evento que o reproduz, e a correção; o que ela decidiu vai para as decisões. Se o teste passa, não era bug: o teste fica como prova.
- **Limite** de uma funcionalidade (um comportamento que fica como está): escrito no documento técnico dela, na seção de limites.
- **Trabalho futuro** (melhoria, medição, calibragem) ou **escolha de desenho** ainda por fazer: uma tarefa no [roadmap](32-roadmap.md), com o próximo código livre (`PRB-NNN` para um problema ou limite com proposta, `D…` para uma escolha de desenho), o efeito e a proposta. Feita, sai do roadmap: a decisão vai para [30-decisoes.md](30-decisoes.md) (um `PRB` para os "problemas resolvidos") e para o documento técnico.
- Os próximos códigos livres seguem os mais altos já usados no 30 e no roadmap; `D217` e `PRB-108` estão tomados por planos ainda em desenvolvimento.
- **Os códigos (`D…`, `PRB-…`, `UC-…`) nunca são reaproveitados.**

## Casos de uso

Formato `UC-<ÁREA>-<NNN>` (três letras e três dígitos). Um caso que deixa de existir fica `(retirado)`; um novo ganha o próximo número livre da área. Ao mudar o comportamento descrito num `.md`, atualize os casos **no mesmo commit** (e o total do índice). Um caso só vale como coberto com ao menos um teste que o cite, **no nível da coluna "Nível"** ([26-casos-de-uso.md](26-casos-de-uso.md)).

## Diagramas

Gerados com o **Archify** a partir de JSON. **A fonte da verdade é o JSON**; SVG e HTML são saídas.

```
doc/diagrams/
  source/  *.json           fonte (em inglês, en-US), versionada: é o que se edita
  i18n/    <idioma>.json    uma tabela de tradução por idioma extra (pt-BR.json)
  img/<idioma>/ *.svg       exportado por idioma, versionado: é o que os .md embutem
  html/<idioma>/ *.html     interativo, NÃO versionado (só com --html)
  scripts/generate.sh       valida, renderiza e exporta o SVG de todos os idiomas
  scripts/respace.mjs       recalcula o y das mensagens de diagramas de sequência
```

- **Nunca edite SVG ou HTML.** Edite `source/<nome>.json` e rode `doc/diagrams/scripts/generate.sh <nome>` (sem nome, gera todos), a partir da **raiz**; faça commit do JSON **e** do SVG juntos.
- **Diagramas de sequência:** insira/remova/reordene no array `messages` (qualquer `y` na nova), rode `node doc/diagrams/scripts/respace.mjs doc/diagrams/source/<nome>.json`, depois `generate.sh`. Limites do perfil `showcase`: ≥ 28 px entre mensagens que dividem espaço; proporção do `viewBox` ≤ ~1,55 (se estourar, **divida o diagrama**); largura ≤ ~1085 px.
- **Diagramas de arquitetura (incl. C4):** sem reespaçamento automático; ajuste `pos` e `size` mantendo vizinhos conectados adjacentes (folga de `6,5 px × caracteres + 21 px` por rótulo de conexão), `boundaries` só `region`/`security-group` e `meta.viewBox` omitido nos novos.
- **Desenhados por script** (sem JSON): `ring-hash.svg`, `spread-topic.svg`, `fifo-groups.svg` (`generate-hash.mjs`) e o hero do README (`generate-hero.mjs`, com Chrome headless e `ffmpeg`).
- **Capturas de tela** (PNG, sem JSON): `tui-cluster`, `tui-topics`, `tui-queue-chart`, `tui-node`, `tui-stream`, `tui-stream-strip`, `tui-stream-partitions`, `tui-stream-charts`, `tui-gateways`, `tui-transactions`, `tui-transaction-detail`, `tui-transaction-review` e `tui-transaction-committed` são capturas reais da interface do `taba-cli`, uma por idioma. `doc/diagrams/scripts/capture-tui.sh` sobe o Compose, gera carga com `tui-load.mjs` e grava com o VHS num contêiner (Docker e Node ≥ 22; cerca de 7 minutos, porque os gráficos precisam de histórico). Gere de novo quando a interface mudar; `SHOTS="stream gateways"` grava só algumas sessões (`cluster`, `topics`, `stream`, `gateways`, `transactions`), e `TABA_CLI_BIN` usa um build Linux local do `taba-cli` em vez do da Release.
- **Pré-requisitos:** Node ≥ 22, Archify (`~/.claude/skills/archify` ou `ARCHIFY_BIN`), Chrome/Edge (`ARCHIFY_CHROME`).
- Ao mudar o comportamento descrito num `.md`, **atualize o diagrama** correspondente e regere. Um ponto novo de diagrama, ainda por desenhar, é marcado com um bloco `🖼️ DIAGRAMA PLANEJADO` com `tipo:` e `objetivo:` (o `verificar.mjs` confere).

### Índice dos diagramas

Gerado pelo levantamento dos `![…](../diagrams/img/…)` desta pasta. Um diagrama com "—" na última coluna não é usado por esta documentação (ver a nota abaixo da tabela).

| Diagrama | Tipo | Fonte | Usado em |
|---|---|---|---|
| `ring-before-after` | architecture | `source/ring-before-after.json` | [06](06-anel-e-replicacao.md) |
| `ring-hash` | script | `doc/diagrams/scripts/generate-hash.mjs` | [06](06-anel-e-replicacao.md) |
| `disk-storage` | architecture | `source/disk-storage.json` | [08](08-armazenamento.md) |
| `write-architecture` | architecture | `source/write-architecture.json` | [10](10-publicacao.md) |
| `c4-level0-context` | architecture | `source/c4-level0-context.json` | [01](01-visao-geral.md) |
| `c4-level1-containers` | architecture | `source/c4-level1-containers.json` | — |
| `layers` | architecture | `source/layers.json` | [04](04-arquitetura.md) |
| `ci-cd` | workflow | `source/ci-cd.json` | [27](27-ci-cd.md) |
| `consumption` | sequence | `source/consumption.json` | [12](12-entrega.md) |
| `consumption-scenario1-local-list` | sequence | `source/consumption-scenario1-local-list.json` | [12](12-entrega.md) |
| `consumption-scenario2-other-node` | sequence | `source/consumption-scenario2-other-node.json` | [12](12-entrega.md) |
| `consumption-scenario3-waiting` | sequence | `source/consumption-scenario3-waiting.json` | [12](12-entrega.md) |
| `topic-decision` | workflow | `source/topic-decision.json` | [09](09-topicos.md) |
| `distributor-publishing` | sequence | `source/distributor-publishing.json` | [09](09-topicos.md) |
| `entities` | architecture | `source/entities.json` | [03](03-conceitos.md) |
| `message-states` | lifecycle | `source/message-states.json` | [12](12-entrega.md) |
| `node-states` | lifecycle | `source/node-states.json` | [07](07-cluster.md) |
| `node-register-failure` | sequence | `source/node-register-failure.json` | [07](07-cluster.md) |
| `fifo-groups` | script | `doc/diagrams/scripts/generate-hash.mjs` | [09](09-topicos.md) |
| `fifo-publishing` | sequence | `source/fifo-publishing.json` | [09](09-topicos.md) |
| `volatile-queue-creation` | sequence | `source/volatile-queue-creation.json` | [09](09-topicos.md) |
| `volatile-queue-deletion` | sequence | `source/volatile-queue-deletion.json` | [09](09-topicos.md) |
| `volatile-queue-manager-change` | sequence | `source/volatile-queue-manager-change.json` | [09](09-topicos.md) |
| `hero` | script | `doc/diagrams/scripts/generate-hero.mjs` | — |
| `compose-deployment` | architecture | `source/compose-deployment.json` | [02](02-inicio-rapido.md) |
| `node-join` | sequence | `source/node-join.json` | [07](07-cluster.md) |
| `invisibility` | sequence | `source/invisibility.json` | — |
| `mind-map` | architecture | `source/mind-map.json` | [29](29-mapa-mental.md) |
| `mind-map-cluster` | architecture | `source/mind-map-cluster.json` | [29](29-mapa-mental.md) |
| `mind-map-disk` | architecture | `source/mind-map-disk.json` | [29](29-mapa-mental.md) |
| `mind-map-delivery` | architecture | `source/mind-map-delivery.json` | [29](29-mapa-mental.md) |
| `mind-map-write` | architecture | `source/mind-map-write.json` | [29](29-mapa-mental.md) |
| `mind-map-invisibility` | architecture | `source/mind-map-invisibility.json` | [29](29-mapa-mental.md) |
| `mind-map-observability` | architecture | `source/mind-map-observability.json` | [29](29-mapa-mental.md) |
| `mind-map-sync` | architecture | `source/mind-map-sync.json` | [29](29-mapa-mental.md) |
| `mind-map-topics` | architecture | `source/mind-map-topics.json` | [29](29-mapa-mental.md) |
| `node-overview` | architecture | `source/node-overview.json` | [04](04-arquitetura.md) |
| `observability-flow` | dataflow | `source/observability-flow.json` | [13](13-observabilidade.md) |
| `test-pyramid` | architecture | `source/test-pyramid.json` | [25](25-testes.md) |
| `node-ports` | architecture | `source/node-ports.json` | [15](15-api-visao-geral.md) |
| `write-reception` | sequence | `source/write-reception.json` | [10](10-publicacao.md) |
| `transaction` | sequence | `source/transaction.json` | [55](55-transacoes.md) |
| `process-restart` | sequence | `source/process-restart.json` | [07](07-cluster.md) |
| `node-removal` | sequence | `source/node-removal.json` | [07](07-cluster.md) |
| `excluded-node-return` | sequence | `source/excluded-node-return.json` | [07](07-cluster.md) |
| `sync-phases` | workflow | `source/sync-phases.json` | [07](07-cluster.md) |
| `spread-topic` | script | `doc/diagrams/scripts/generate-hash.mjs` | [06](06-anel-e-replicacao.md) |
| `security-zones` | architecture | `source/security-zones.json` | [14](14-seguranca.md) |
| `tui-cluster` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-topics` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-queue-chart` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-node` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-stream` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-stream-partitions` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-stream-charts` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-stream-strip` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-gateways` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-transactions` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-transaction-review` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-transaction-committed` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `tui-transaction-detail` | captura | `doc/diagrams/scripts/capture-tui.sh` | [20b](20b-cli-ui.md) |
| `architecture-in-brief` | architecture | `source/architecture-in-brief.json` | [46](46-arquitetura-resumida.md) |

> `hero` é usado pelo `README.md` da raiz, e as capturas `tui-*` também. `c4-nivel1-conteineres` e `invisibilidade` ficaram da documentação histórica e **estão desatualizados** (descrevem a API "interna" e a lista de invisíveis em disco, que o código não tem): foram substituídos por `no-visao-geral`, `estados-mensagem` e `consumo`.

## Site da documentação

A documentação também é publicada como site, **[rafaelpontani.github.io/taba](https://rafaelpontani.github.io/taba/pt-BR/)** (inglês na raiz, português em `/taba/pt-BR/`), montado pelo [VitePress](https://vitepress.dev/) a partir de `site/` (D266 a D274). `doc/` continua sendo a fonte e continua legível no GitHub: o site lê os arquivos onde estão e não muda nada neles.

- **Como rodar:** `cd site && npm ci && npm run dev` (ou `npm run build` e `npm run preview`, em `http://localhost:4173/taba/`); `npm run check` confere as âncoras e imagens do build e `npm run check-examples` os tutoriais ([site/README.md](../../site/README.md)).
- **Abas e menu:** cinco abas (Instalação, Arquitetura, Tutoriais, Documentação, API), cada uma com o seu menu lateral. `site/.vitepress/sections.mts` tem a tabela única: qual aba é dona de cada página (a URL dela: `/taba/<aba>/<nome do arquivo>`) e os grupos de cada menu, pelo prefixo `NN`. **Um documento novo entra num grupo de menu dessa tabela**; o build falha se uma página não estiver em nenhum menu ou se um menu citar uma página que não existe. Instalação é 42 a 45, Arquitetura é 46, Tutoriais são 47 a 52, o resto é Documentação.
- **O que vira página:** todo `.md` de `doc/<idioma>/` (o `README.md` é o índice da aba Documentação); `doc/plans/`, `doc/diagrams/`, `doc/README.md` e os scripts não. A página inicial e as duas páginas da API só existem no site (`site/pages/<idioma>/`); as da API são geradas de `openapi/*.json` no build.
- **Links:** um link entre documentos vira a página do site, com a âncora; um link cujo texto é um nome de arquivo mostra o título da página; um link para um arquivo fora de `doc/` vai para o arquivo no GitHub (`blob/main`). As âncoras são as do GitHub (`github-slugger`, acentos mantidos), então um link que funciona no GitHub funciona no site.
- **A troca de idioma** pareia as páginas pelo prefixo `NN`, como as pastas já fazem; o `resumo`/`summary` é a descrição da página, e `status`, `verificado-em` e `fontes` são um selo no topo.
- **Abas de código:** um trecho entre `<!-- tabs -->` e `<!-- /tabs -->` tem um `#### Rótulo` e um bloco de código por aba e nada mais (o build falha se não); o GitHub mostra em sequência, o site em abas, e a escolha do leitor fica lembrada de página em página.
- **Tutoriais testados:** o código dos tutoriais 47 a 51 são os programas de `connectors/<linguagem>/examples/` (Rust: `connectors/rust/client/examples/`, curl: `connectors/examples/curl/`), cada um começando com um comentário que diz o seu próprio caminho. `node site/scripts/check-examples.mjs` falha quando um bloco difere do arquivo (`--fix` copia os arquivos para as páginas, em todos os idiomas), e `connectors/examples/run.sh` roda todos os programas contra um nó de verdade e confere o que imprimem (job `connector-contract`). Para mudar o código de um tutorial, mude o programa, rode os dois e depois o `--fix`.
- **O que não escrever em `doc/`:** texto fora de código que o Vue leria como template (`{{ … }}`, uma `<tag>` desconhecida que não está em código); em código inline e em blocos de código não há problema.

## Commits e versões

- **Conventional Commits** em inglês curto ou português, com escopo: `feat(connectors/csharp): …`, `fix(cluster): …`. O tipo decide a versão ([27-ci-cd.md](27-ci-cd.md)): `feat`, `fix` e `perf` geram versão; `docs`, `chore`, `ci`, `refactor` e `test` **não**. `feat!:` ou `BREAKING CHANGE:` conta como `minor` enquanto o projeto está em `0.x`.
- A mensagem diz **o que mudou e por quê** (o histórico é o git; não há registro cronológico da implementação).
- Uma tag única `vX.Y.Z` para o repositório todo (servidor e conectores andam juntos). Ninguém cria tag à mão.
- **O Taba está em produção** e toda versão publicada é permanente (crates.io e nuget.org não apagam versões; as Releases são imutáveis). As APIs, as chaves de configuração, os formatos em disco, o leiaute do backup em S3 e a API pública dos conectores são contratos: uma mudança incompatível é marcada como breaking e descreve a atualização na documentação.
- **Fluxo:** branch a partir da `release` → PR para a `release` (checks do CI obrigatórios, merge commit) → candidata `rc` publicada → validação (`docker/validate.sh`; os testes do chart e do conector C# quando mudaram) → PR `release → main` ("Release vX.Y.Z") → final → PR `main → release`. Ninguém dá push direto em `main` ou `release`: as duas são protegidas por rulesets ([27-ci-cd.md](27-ci-cd.md#fluxo-de-branches-e-tags)). Correção de uma final segue o mesmo caminho.

## Fontes e provas

- `AGENTS.md` (as regras de código, idioma, fim de implementação, o que fica em aberto, casos de uso e diagramas), `Cargo.toml` (perfil `dev`), `.releaserc.json`, `18-estrutura-codigo.md` (17.3 a 17.7), `doc/diagrams/scripts/`, `site/` (`.vitepress/sections.mts`, `.vitepress/markdown.mts`, `scripts/check-examples.mjs`), `connectors/examples/run.sh`.
- Casos de uso: UC-CFG (tabela de parâmetros lida), UC-CNV (erros e status); veja [26a](26a-casos-de-uso-implementados.md).

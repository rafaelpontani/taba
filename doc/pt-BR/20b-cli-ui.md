---
título: Interface em tela cheia do taba-cli (TUI)
resumo: Como usar a interface em tela cheia do `taba-cli` como ela é hoje — como abrir, as opções e a configuração, as telas (Cluster, Tópicos com gráficos e mensagens, streams com partições e atraso dos grupos, Tokens, Perfis, Gateways, Transações), como montar uma transação, todas as teclas, o que cada ação pede do token e o que ainda não existe.
tipo: guia
status: parcial
verificado-em: 2026-12-31
fontes: [connectors/rust/cli/src/tui, doc/diagrams/scripts/capture-tui.sh, connectors/rust/cli/src/commands/tui.rs, connectors/rust/cli/src/settings, connectors/rust/cli/locales, connectors/rust/cli/tests, doc/pt-BR/20-cli.md, doc/pt-BR/14-seguranca.md]
---

# Interface em tela cheia do `taba-cli` (TUI)

> **Status: 🟨 parcial.** Estão prontos o **Cluster**, os **Tópicos** (filas, streams e distribuidores: lista, formulários, gráficos, mensagens e as partições de um stream), os **Tokens**, os **Perfis** e os **Gateways** (leitura e gráficos). Faltam escutar mensagens em laço, repetir uma publicação, ordenar as mensagens lidas, ler um stream como grupo de consumidores e a aba Configuração de um tópico (veja [Ainda não existe](#ainda-não-existe)). Os comandos de uma linha só, em [20-cli.md](20-cli.md).

`taba-cli tui` abre uma interface de terminal, em tela cheia, para **acompanhar e operar** um cluster: ver a saúde dos nós, drená-los, criar e apagar tópicos, ver os gráficos de uma fila, publicar e ler mensagens, gerenciar tokens e trocar de perfil. Ela usa o **mesmo perfil, o mesmo token e as mesmas rotas** dos comandos ([20-cli.md](20-cli.md)); **não cria nada no servidor**, e tudo o que ela faz também se faz pelos comandos.

## Abrir

```bash
taba-cli                                  # num terminal, abre a interface
taba-cli tui --profile homologacao        # com um perfil específico
taba-cli tui --lang pt-BR --history-retention 30m
```

| Opção | Variável | Padrão | O que faz |
|---|---|---|---|
| `--profile <nome>` | `TABA_CLI_PROFILE` | o perfil padrão | Qual perfil usar. Fixa a escolha: a caixa de escolha do perfil não abre |
| `--lang <código>` | `TABA_CLI_LANG` | o do sistema | Idioma: `en-US` ou `pt-BR` |
| `--no-mouse` | — | mouse ligado | Não captura o mouse (a roda de rolagem) |
| `--history-retention <tempo>` | — | `1h` (no máximo `6h`) | Quanto histórico dos gráficos guardar |
| `--history-interval <tempo>` | — | `5s` (no mínimo `1s`) | De quanto em quanto tempo medir para os gráficos |
| — | `NO_COLOR` | — | Se existir e não for vazia, tira as cores |
| — | `TABA_CLI_ASCII` | — | Com `1`, troca ícones e barras por ASCII (também vale quando o locale não é UTF-8) |

- **Precisa de um terminal** (entrada e saída). Fora dele `taba-cli tui` imprime a ajuda e sai com `2`; `taba-cli` sem comando faz o mesmo.
- **Tamanho mínimo: 60 colunas por 16 linhas.** Abaixo disso um aviso substitui a tela; ao redimensionar, ela volta sozinha. A interface é pensada para 80×24 ou mais.
- A interface é a feature `tui` do Cargo, **ligada por padrão** nos binários e na imagem Docker. Uma compilação com `--no-default-features` não a tem e `tui` responde com um erro de uso.
- Os comandos diretos (`topic list`, `publish`…) **não** ligam o terminal em modo cru: só `tui` faz isso.

## Configurar

A interface lê o mesmo `config.yml` dos perfis ([20-cli.md](20-cli.md#perfis)). Além dos perfis, ele guarda duas seções que são só dela:

```yaml
ui:
  language: pt-BR
history:
  retention: 1h
  interval: 5s
```

| Chave | Quem grava | Padrão | O que faz |
|---|---|---|---|
| `ui.language` | a tecla `l` | o idioma do sistema | O idioma escolhido, lembrado para a próxima vez |
| `history.retention` | você | `1h` | Quanto histórico dos gráficos guardar (`90`, `90s`, `5m`, `1h`; no máximo `6h`) |
| `history.interval` | você | `5s` | O intervalo das medições (mínimo `1s`) |

- **Idioma**, o primeiro que existir: `--lang` → `TABA_CLI_LANG` → `ui.language` → o idioma do sistema (`LC_ALL`, `LC_MESSAGES`, `LANG`; no Windows, o da interface) → `en-US`. `pt`, `pt_BR` e `pt-BR.UTF-8` valem como `pt-BR`. A tecla `l` troca na hora e grava em `ui.language`. Traduzem-se rótulos, dicas e avisos; **não** se traduzem teclas, rotas, campos JSON, códigos de erro nem os nomes de condições, e o `message` do servidor aparece como ele mandou.
- **Histórico:** as medições valem **só durante a sessão** (memória; nada vai ao disco). Um gráfico aberto cedo diz quantos minutos há. Para histórico longo use o Prometheus ([13-observabilidade.md](13-observabilidade.md)). A opção da linha de comando vence a chave do arquivo.
- **Qual perfil abre:** `--profile`, `TABA_CLI_PROFILE` ou `TABA_CLI_URL` fixam a escolha. Sem nenhum deles e com **mais de um** perfil, abre uma caixa para escolher, com o perfil padrão (●) já selecionado: `Enter` conecta e `Esc` usa o padrão. Com **um** perfil só, assume-o sem perguntar. **Sem nenhum perfil**, abre o formulário do primeiro (já marcado como padrão); `Esc` o pula e usa o endereço embutido (`http://127.0.0.1:8080`, sem token). Nada é lido do servidor antes da escolha. A tecla `o` abre a mesma caixa em qualquer tela, e aí `Esc` só a fecha.
- **O token** vem do perfil (`token-file` ou `token`). Quase tudo o que a interface mostra e faz sobre o cluster pede o **token raiz** ou `admin` (tabela abaixo); com um token comum ela mostra a lista de nós e diz o que falta.

### O que cada ação pede do token

A interface habilita ou desabilita cada ação **antes** de chamar, e uma ação que não pode rodar aparece apagada **com o motivo**; quem decide é sempre o servidor ([14-seguranca.md](14-seguranca.md)). `manage` e `admin` **incluem** `create`, `publish` e `consume`.

| Ação | Token mínimo |
|---|---|
| Ver a lista de nós, os tópicos e as estatísticas (dentro dos prefixos do token) | qualquer token válido |
| Criar um tópico | `create` |
| Editar, apagar ou **esvaziar** um tópico | `manage` sobre o tópico |
| Publicar uma mensagem | `publish` |
| Ler, confirmar e devolver mensagens | `consume` |
| Começar uma transação | `publish` ou `consume` (cada item pede a sua) |
| Aba Tokens; condições, detalhe, gráficos, drain, retorno e backup de nós; **aba Gateways**; as transações do cluster todo | `admin` (ou o token raiz) |
| Parar o cluster; criar, alterar ou revogar um token `admin` | o token raiz |

## A tela

```text
 taba-cli · local · http://127.0.0.1:8080        ● saudável         14:32 UTC
 [1 Cluster]  2 Tópicos   3 Tokens   4 Perfis   5 Gateways   6 Transações
┌──────────────────────────────────────────────────────────────────────────┐
│                       o conteúdo da aba em foco                          │
└──────────────────────────────────────────────────────────────────────────┘
 Enter ações · / filtrar · n novo · h ajuda · q sair             ⟳ 2s  pt-BR
```

*(Ilustrativa: o desenho de verdade muda com a aba e com a largura.)*

- **Linha de status:** o perfil, a URL, a **pior condição** do cluster (sempre uma palavra **e** um ícone, nunca só cor) e o relógio (UTC). Quando um nó não respondeu à leitura aparece o selo **incompleto: nó X não respondeu**; a interface nunca soma nós por conta própria.
- **Abas:** Cluster, Tópicos, Tokens, Perfis, Gateways e Transações (`1` a `6`). **Não há aba de mensagens**: uma mensagem sempre pertence a um tópico, então elas se abrem a partir da aba Tópicos.
- **Transação aberta:** enquanto houver uma, uma linha sob as abas diz o que ela tem e por quanto tempo as suas mensagens ainda estão retidas, em todas as abas ([Transações](#transações)).
- **Filtro:** enquanto uma lista está filtrada, uma linha abaixo das abas tem o texto e quantos itens ele deixa ([O filtro](#o-filtro)).
- **Rodapé:** as teclas da tela em foco, o estado da atualização (`⟳ 2s`, pausado, ou **velho** com a hora do último dado bom) e o idioma. Em 80 colunas algumas dicas são cortadas; `h` mostra todas.
- **Sem conexão, `401`, `403`, `429` ou `503`:** o quadro mostra `✖ offline` (ou o que falta) **sem apagar o último dado bom**, tenta de novo com intervalos crescentes (até 30 s) e obedece o `Retry-After`. Nunca trava.
- **Rolagem:** tudo rola (setas, `PgUp`/`PgDn`, `Home`/`End` e a roda do mouse); a barra de rolagem só aparece quando o conteúdo excede. O mouse é opcional: **toda ação tem tecla**. Só a roda é usada (o clique não faz nada).
- **Atualização:** o Cluster e os Gateways a cada 2 s e 5 s; as listas de tópicos e tokens a cada 5–10 s; pausa quando um formulário ou caixa está aberto.

## Teclas

Setas e teclas do Vim fazem o mesmo (`↑↓` e `k j`). As letras são mnemônicas e **iguais nos dois idiomas**. Letra minúscula é a ação comum; maiúscula é a crítica ou a de "todos". `h` (ou `?`, `F1`) mostra a lista completa da tela em foco, e `:` abre a **paleta de comandos**, que acha qualquer ação pelo nome (no idioma atual ou em inglês) e a executa.

| Teclas | Ação |
|---|---|
| `1` a `6` · `[` `]` · `Alt+←` `Alt+→` | Ir a uma aba · anterior / seguinte |
| `Tab` · `Shift+Tab` | Painel seguinte / anterior |
| `↑ ↓` `k j` · `PgUp PgDn` `Ctrl+u Ctrl+d` · `Home End` | Mover · rolar · primeiro / último (`g G` também, onde `g` não é outra ação) |
| `Enter` | Numa lista: abre o **menu de ações** do item selecionado (dentro de uma caixa: confirma) |
| `Esc` | Fecha ou cancela; sobe um nível (da tela cheia de um gráfico à lista de gráficos, daí ao tópico) |
| `/` · `s` `S` | Filtrar a lista enquanto digita ([O filtro](#o-filtro)) · ordenar / inverter |
| `r` · `p` | Atualizar agora · pausar ou retomar a atualização |
| `l` · `o` | Idioma · trocar de perfil |
| `T` | Começar uma transação, ou rever a aberta |
| `h` `?` `F1` · `:` | Ajuda · paleta de comandos |
| `Ctrl+s` | Enviar o formulário aberto |
| `q` `Ctrl+c` | Sair (se há um formulário alterado, pergunta) |

| Tela | Teclas próprias |
|---|---|
| **Cluster** | `Enter` ações do nó · `i` detalhe · `d` drenar · `u` devolver · `b` flush de backup deste nó · `B` flush de todos · `S` parar o cluster · `m` gráficos do cluster |
| **Tópicos** | `Enter` ações do tópico · `n` novo · `e` editar · `Del` `d` apagar · `v` mostrar ou esconder as dead-letter · `i` resumo · `g` gráficos · `x` mensagens · `t` partições (de um stream) |
| **Mensagens** (de um tópico) | `Enter` abrir a mensagem · `p` publicar · `r` ler · `a` confirmar (ack) · `A` confirmar todas · `v` devolver à fila · `D` para a dead-letter (só numa transação) · `P` esvaziar a fila · `Esc` volta à lista |
| **Mensagens** (de um stream) | `↑ ↓` rolam (para baixo lê os registros mais antigos) · `← →` partição · `Espaço` ao vivo ou parado · `Home` os mais novos · `End` os mais antigos · `Enter` abrir o registro · `p` publicar · `r` ler a partição de novo a partir dos mais novos · `/` ir a um offset, a uma chave ou a um momento · `f` buscar · `n` próxima ocorrência · `c` grupo de referência · `R` mover um grupo · `Esc` volta à lista |
| **Partições** (de um stream) | `↑ ↓` escolhem a partição · `Enter` lê os seus registros · `Esc` volta à lista |
| **Gráficos** (nó, tópico ou gateways) | `↑ ↓ Home End` escolhem o gráfico · `Enter` tela cheia · `+` `-` janela · `Espaço` congela · `z` escala · `e` exportar CSV |
| **Tokens** | `Enter` ações do token · `n` novo · `e` editar · `c` clonar · `Del` `x` revogar |
| **Perfis** | `Enter` ações do perfil · `c` conectar · `n` novo · `e` editar · `d` tornar padrão · `Del` `x` remover · `t` testar a conexão |
| **Gateways** | `Enter` os números do protocolo selecionado · `g` os gráficos do fluxo daquele nó |
| **Transações** | `Enter` o que houve com a selecionada · `Espaço` ao vivo ou parada · `f` abrir uma pelo `id` |
| **Revisão de uma transação** (`T`) | `Enter` confirmar · `Del` `x` tirar o item · `e` reter as mensagens por mais 120 s · `d` descartar · `Esc` continuar montando |

### O filtro

`/` filtra a lista de **qualquer aba**, sempre do mesmo jeito (D397):

- **Cada tecla já filtra.** Não há caixa nem `Enter` a esperar: a linha abaixo das abas mostra o texto e quantos itens sobram (`/ pag  12 de 340`). Apagar tudo mostra tudo de novo.
- **As setas andam pela lista enquanto você digita**, e `PgUp`, `PgDn`, `Home` e `End` também. `Enter` mantém o filtro e devolve as letras aos atalhos; `/` continua do mesmo texto.
- **Ele continua ligado enquanto você navega**: abra uma fila e volte, ou vá a outra aba e retorne. Cada aba tem o seu texto, e conectar com outro perfil começa sem nenhum.
- **`Esc` limpa**, e o cursor fica no item em que estava.

Várias palavras precisam estar todas lá, em qualquer ordem e sem diferenciar maiúsculas: `pag eu` acha `loja-pagamentos-eu`. O que é procurado: o nome de um tópico ou token; o nome e o endereço de um perfil; o id de um nó; o nó e o protocolo de um gateway; o id, a origem, o estado e os tópicos de uma transação. Nas mensagens de um tópico, `/` e `f` são outras teclas ([Mensagens](#mensagens-de-um-tópico)).

**Nomes longos.** Um nome que não cabe na coluna é cortado no meio, então o começo e o fim aparecem (`company-p…r-bank-17`), e **a linha selecionada o mostra inteiro**, em quantas linhas precisar (D398). Vale para tópicos, tokens e perfis.

**Formulários.** `Tab` e `Shift+Tab` (ou `↑ ↓` entre campos) andam pelos campos, `Espaço` marca uma caixa, `←` `→` trocam uma opção, `Ctrl+s` envia e `Esc` cancela. O erro do servidor (`código: mensagem`) aparece **dentro** do formulário, que continua aberto. Uma colagem em bloco funciona em qualquer campo de texto (e AltGr, como `/` e `@` no teclado ABNT2, também).

**Confirmações.** Uma ação que apaga ou interrompe pede confirmação e o botão padrão é **Cancelar**. Para *parar o cluster*, *apagar um tópico* e *esvaziar a fila* a pessoa **digita o nome** (do cluster ou do tópico).

### O menu de ações

`Enter` numa linha de Tópicos, Tokens, Perfis ou da lista de nós abre um menu do que se pode fazer **com aquele item**, com o nome do alvo em cada entrada (por exemplo *Editar o tópico*, *Apagar o tópico*, *Publicar uma mensagem*, *Ler mensagens*) para não confundir um tópico com uma mensagem. `↑ ↓` escolhem, `Enter` executa, `Esc` fecha. Uma entrada que não pode rodar agora aparece apagada, e a linha sob o menu diz o motivo. As teclas de atalho de cada tela continuam valendo direto da lista.

| Item | Entradas do menu |
|---|---|
| Tópico | Resumo · Gráficos · Publicar uma mensagem · Ler mensagens · Esvaziar a fila · Editar · Apagar |
| Stream | Resumo · Partições do stream · Gráficos · Publicar uma mensagem · Ler mensagens · Editar · Apagar (nada a esvaziar) |
| Nó | Detalhe · Gráficos · Drenar · Devolver · Flush deste nó · Flush de todos · Parar o cluster |
| Token | Editar · Clonar · Revogar |
| Perfil | Conectar · Editar · Tornar padrão · Testar · Remover |

## Cluster

![A aba Cluster num cluster de quatro nós sob carga: sem condições, a tabela de nós e os três gráficos do nó selecionado](../diagrams/img/pt-BR/tui-cluster.png)

A aba Cluster mostra, de cima para baixo, as **condições** ativas do cluster (a pior primeiro, com ícone e palavra; sem nenhuma, uma linha "saudável"; `Enter` numa condição explica o que significa e o que fazer), a **tabela de nós** e, embaixo, **três gráficos do nó selecionado** (memória, mensagens em memória e requisições em andamento). `Tab` alterna entre as condições e os nós.

- **Tabela de nós:** id (início…fim, porque os ids de nós criados juntos começam iguais), estado, drain, memória como barra com %, mensagens em disco, blocos em sincronização e requisições em andamento; a partir de 100 colunas, também disco livre e rejeições `429`. Um nó inacessível fica vermelho e diz isso; um nó sem limite de memória (modo desenvolvimento) mostra "sem limite".
- **Detalhe do nó** (`i`): id, estado, drain, versão, início e tempo no ar; memória contra o limite (amarelo a 80 %, vermelho a 95 %); mensagens em memória e em disco; os sinais do nó (canais, quórum, blocos em sincronização, abaixo da replicação, nós congelados); e o **backup S3**, só quando está configurado (acessível, pendentes, último sucesso, segmentos).
- **Drenar** (`d`): mostra o que acontece e acompanha `pendingMessages` até `drained`. Um nó em drain ou drenado oferece **devolver** (`u`); ele volta como nó novo. Um cluster de **um só nó** em drain recusa tudo, inclusive o próprio retorno (`503 cluster.node-draining`): é um limite do servidor (PRB-061).
- **Flush de backup** (`b` um nó, `B` todos): mostra um relatório por nó (completo ou não, pendentes, tempo esgotado). Sem S3 configurado o servidor responde `422 backup.not-configured` e a interface diz isso.
- **Parar o cluster** (`S`): pede o **nome do cluster digitado**. Os nós ficam `drained` e continuam como processos; pará-los é com o orquestrador.
- **Gráficos do cluster** (`m`): uma **lista de seis indicadores à esquerda** (memória contra o limite, mensagens prontas, mensagens em disco, requisições em andamento, rejeições `429`, RTT do canal), cada um com o valor atual; o gráfico do indicador sob o cursor aparece ao lado. `↑ ↓` escolhem, `Enter` dá a ele a **tela cheia** e `Esc` volta (primeiro da tela cheia, depois dos gráficos).
- **Com um token comum** a aba mostra só a lista de nós e troca o resto pelo aviso de que o token precisa ser `admin` ou o raiz.

![O detalhe de um nó (i): armazenamento, sinais e o backup no S3](../diagrams/img/pt-BR/tui-node.png)

## Tópicos

![A aba Tópicos: filas, um distribuidor e uma fila FIFO com profundidade, taxas de publicação e consumo, e os três gráficos da fila selecionada](../diagrams/img/pt-BR/tui-topics.png)

A lista mostra o nome, o tipo (`fila`, `fila fifo`, `fila vol`, `stream`, `distribuidor`, `dead-letter`), a profundidade, as taxas de publicação e consumo, a idade da mais antiga e o estado (ícone e a pior condição, sem tradução). A dead-letter fica escondida até `v` e, quando aparece, vem apagada e sem limites no detalhe, pois segue a fila de origem; um distribuidor mostra "—" onde não há fila. `/` [filtra](#o-filtro) e `s` ordena (nome, mais novo, mais antigo, profundidade). A lista lê as páginas de 200 em 200, até 5 000 tópicos. Se as estatísticas falham, a tabela mostra os tópicos sem números e diz "números indisponíveis".

Sob a tabela ficam **três gráficos do tópico selecionado**, lado a lado, com os valores atuais no título (os que couberem): mensagens, fluxo e idade de uma fila; [atraso dos grupos, fluxo e fim de cada partição](#gráficos-de-um-stream) de um stream. Sob um distribuidor, que não guarda nada, aparece o resumo. Eles usam a mesma leitura dos gráficos do tópico, uma por intervalo e só enquanto a lista é mostrada.

![A lista com o stream clicks selecionado e os seus três gráficos embaixo: o atraso dos grupos, o fluxo por segundo e o maior fim das partições](../diagrams/img/pt-BR/tui-stream-strip.png)

- **Criar** (`n`): nome, **tipo** (uma opção entre três, `fila`, `stream` ou `distribuidor`, trocada com `←` `→` ou `Espaço`), FIFO, volátil, tempo ocioso, bytes máximos da mensagem, ttl, máximo de entregas, **partições**, **bytes máximos por partição**, tags (`chave=valor`) e prefixos. Os campos que não valem para o tipo escolhido ficam travados **e vazios** a cada troca de tipo, então o que aparece é o que vai: um stream tem partições (1 a 1000; vazio é o padrão do servidor), bytes por partição, ttl e bytes máximos da mensagem, e não tem FIFO, volátil, tempo ocioso, entregas nem prefixos. A validação é a do envio; o resto é do servidor.
- **Editar** (`e`): tipo, FIFO e volátil aparecem **travados** com o motivo ("não muda depois"), e também os campos dos outros tipos. Só o que mudou vai ao servidor, e os limites aceitam número ou `default` (volta ao padrão do nó). Num stream as **partições só crescem**: um número menor é recusado no formulário antes do envio; os bytes por partição e o ttl podem mudar, como no `taba-cli topic update`.
- **Apagar** (`Del` ou `d`): pede o nome do tópico digitado e avisa que as mensagens (e a dead-letter) se perdem.
- **Resumo** (`i`): numa caixa, o nome, o id, a criação, as tags e os limites; um stream mostra `(stream, N partições)` e os limites como mensagem · ttl · partição.
- **Gráficos do tópico** (`g`): uma tela com a linha `Tópicos › nome · Gráficos`. Na esquerda, a lista de três indicadores, cada um com o valor de agora; ao lado, o gráfico do que está sob o cursor; `Enter` dá a ele a tela cheia.
  - **Mensagens:** visíveis e invisíveis.
  - **Fluxo** por segundo: entrada (publicadas), saída (entregues) e apagadas (ack).
  - **Idade** da mais velha da fila e dos **três maiores grupos** (os grupos barulhentos).
- Um distribuidor não tem fila: não tem gráficos de fila e as teclas que dependem dela são recusadas com o motivo.
- Um stream tem [gráficos próprios](#gráficos-de-um-stream) e uma tela de [Partições](#partições-de-um-stream).

![O gráfico de fluxo de uma fila em tela cheia: mensagens que entram, saem e são confirmadas por segundo](../diagrams/img/pt-BR/tui-queue-chart.png)

## Mensagens de um tópico

`x` na lista (ou *Ler mensagens* e *Publicar uma mensagem* do menu) abre a tela `Tópicos › nome · Mensagens`. No alto ficam os contadores da fila (visíveis, invisíveis, profundidade, a mais antiga); abaixo, a tabela do que **você leu** nesta tela.

> **A API não lista as mensagens de uma fila.** A tabela mostra só o que a interface leu a pedido, e os contadores do alto são a verdade da fila. **Abrir a tela, escolher um tópico ou atualizar nunca lê a fila:** ler é *entregar* (conta uma entrega e deixa a mensagem invisível aos outros consumidores), então só acontece quando você pede.

- **Ler** (`r`): abre um formulário com **quantas mensagens** (padrão 10) e o **tempo de invisibilidade** (padrão 30 s); `Enter` passa de um campo ao seguinte e envia no último. Cada leitura **substitui a lista** pelo que ela trouxe (a primeira linha fica selecionada; se nada veio, a lista fica vazia e uma linha avisa). Linhas de uma leitura anterior somem, e uma mensagem delas ainda retida não pode mais ser confirmada daqui (o recibo estava na linha): ela volta à fila quando o tempo acaba.
- **A tabela:** hora, id, grupo, entregas, estado (`invisível 27s`, `visível de novo`, `apagada`), tamanho e um trecho do corpo.
- **Abrir uma mensagem** (`Enter`): uma caixa com o estado, o grupo, o tipo, o tamanho, as entregas, a hora da leitura e o corpo. Enquanto a retenção dura, os segundos que faltam aparecem ao vivo e há duas ações: `v` **altera o tempo** de invisibilidade (um formulário com 30 s; `0` devolve a mensagem à fila) e `d` (ou `Del`, ou `a`) **apaga** (ack). Quando o tempo **acaba** com a mensagem aberta, a caixa avisa que o recibo não vale mais e que a mensagem **não pode mais ser alterada nem apagada daqui** (a fila volta a entregá-la), e essas teclas ficam apagadas. `Esc`, `Enter` ou `q` fecham a caixa.
- **Como o corpo é mostrado:** por padrão, **exatamente como foi enviado** (pode ser preciso ver os bytes originais). `f` mostra **formatado** quando é JSON válido (reindentado com dois espaços) ou YAML simples (mapas e textos; listas e outros YAML ficam como enviados); um corpo que não é nenhum dos dois avisa e é mostrado como enviado. `b` mostra os bytes **em base64** (linhas de 76). Apertar a tecla em uso volta a *como enviado*, e a borda do corpo diz a forma em uso. Cada linha guarda os primeiros 1 MiB do corpo (256 KiB num stream) para essas visões; um corpo maior avisa que foi cortado.
- **Ler um corpo longo** (D399): `↑` `↓`, `PgUp` `PgDn`, `Home` `End` e a roda do mouse o rolam, e a borda diz quais linhas estão na tela (`↑↓ 12–23 de 245`). `/` **busca um texto no corpo**: cada tecla destaca todas as ocorrências, sem diferenciar maiúsculas, e vai à primeira; `↑` `↓` durante a digitação, ou `n` e `N` depois do `Enter`, vão à próxima e à anterior. `Esc` durante a digitação limpa. Uma mensagem aberta a partir de uma busca na lista (`f`) já está no texto.
- **Publicar** (`p`): o corpo é um **editor de várias linhas** (linhas numeradas; `Enter` quebra a linha, as setas andam, `↑` na primeira linha e `↓` na última vão ao campo vizinho, uma colagem mantém as linhas), o tipo de conteúdo, a caixa **Corpo em base64**, o id do grupo e o id de deduplicação (a fila FIFO usa os dois). Com a caixa marcada, o texto digitado é lido como base64 e o que se envia são os **bytes decodificados**; um texto que não é base64 é recusado no formulário. `Ctrl+s` envia, e o resultado (id da mensagem, ou a recusa) fica numa linha sob a tabela.
- **Confirmar e devolver:** `a` confirma (apaga) a mensagem selecionada, `A` todas as que ainda estão retidas, `v` devolve a selecionada à fila. O recibo só vale enquanto a mensagem está retida.
- **Esvaziar a fila** (`P`): pede o nome do tópico digitado, diz quantas mensagens se perdem e que **todos os nós** serão avisados. No fim mostra quantas foram removidas, ou a falha `503 cluster.prune-incomplete` com os nós que não concluíram (repetir é seguro). Mensagens publicadas durante o esvaziamento não são cobertas.
- As teclas são recusadas, com o motivo, num **distribuidor** e numa fila **dead-letter** (não se publica nela) e quando o token não tem a permissão (`publish`, `consume` ou `manage`).

### Mensagens de um stream

Um stream **guarda** os seus registros: ler um deles não entrega nem move nada ([53-streams.md](53-streams.md)). Por isso, num stream a tela **navega** pelas partições sem precisar de pedido, do mais novo ao mais antigo:

![As mensagens do stream clicks com analytics como grupo de referência: as partições com o seu atraso em cada uma, os registros do mais novo ao mais antigo com a hora em que foram publicados, a chave e os cabeçalhos, e pendente nos que o grupo ainda não processou](../diagrams/img/pt-BR/tui-stream.png)

- **À esquerda, as partições**, cada uma com os registros que guarda; `←` `→` escolhem uma. À direita, os seus registros, **o mais novo no topo**. Abrir a tela (`x`, *Ler mensagens* do menu, ou `Enter` numa linha da tela de [Partições](#partições-de-um-stream)) mostra os últimos 100 registros da partição, lidos de `GET /topics/{topic}/messages?partition=&offset=` com o fim que a leitura de `/partitions` deu.
- **Rolar para baixo lê os registros mais antigos**, de 100 em 100, quando o cursor chega perto do fim da lista, até o primeiro registro que a partição guarda; `End` vai direto aos mais antigos e `Home` volta aos mais novos. A tela guarda no máximo 1000 linhas e descarta a ponta mais distante.
- **Ao vivo** (`Espaço`): a tela abre **parada**, nos registros daquele momento, então nada se move enquanto você rola. `Espaço` vai aos mais novos e os acompanha: a cada leitura das partições (o intervalo do histórico dos gráficos), o que foi gravado entra **no topo**. Na primeira linha o cursor acompanha o mais novo; mais abaixo, fica no seu registro. `Espaço` de novo para. A linha acima da tabela diz a partição, os seus offsets e os que estão na tela, e o título da tabela diz se está ao vivo ou parado.
- **Publicar** (`p`) abre *Publicar um registro*: o corpo (o mesmo editor de várias linhas), o tipo de conteúdo, a caixa **Corpo em base64**, a **chave** (ela escolhe a partição), a **partição** (`0` a partições − 1; vazia usa a da chave) e os **cabeçalhos**. Os cabeçalhos são uma área de várias linhas, **um `nome=valor` por linha** (`nome: valor` também; o primeiro `=` ou `:` separa o nome, então o valor pode ter `=`; linhas em branco e linhas que começam com `#` são ignoradas), com a contagem ao lado do rótulo. Como faz o servidor, um nome vazio, um nome que começa com `taba.` (reservado) e um nome repetido são recusados, e o erro diz a linha e põe o cursor nela. A linha do resultado diz a partição e o offset que o registro ganhou.
- **`r`** (ler) lê de novo a partição sob o cursor a partir dos registros mais novos, como os outros tópicos leem no `r`; **ir a** (`/`) abre *Ler uma partição*: a **partição**, uma **chave** (vai à partição da chave, calculada como o servidor faz, murmur2 como o cliente Java do Kafka, acima da partição digitada), **a partir de** e quantos (1 a 1000). **A partir de** é um offset, `earliest`, `latest` ou um **momento**: um instante RFC 3339 (`2026-12-07T14:05:00Z`), uma data (o início dela, UTC), uma hora de hoje (`14:05`, UTC, como as linhas mostram) ou um tempo atrás (`15m`, `2h`, `1d`); um momento é lido com `from=<instante>`, o primeiro registro publicado nele ou depois. Os registros lidos substituem as linhas (o mais novo no topo), a tela fica parada ali e o cursor fica no registro onde a leitura começou. Uma **chave filtra** as linhas: só os registros dela aparecem, o mais novo no topo, e os mais antigos são lidos como no **Buscar**; uma leitura sem chave mostra todos os registros. A rolagem continua a partir deles, e depois de uma leitura o formulário oferece a mesma partição e o `nextOffset` (D346).
- **A tabela** mostra, para cada registro, **a hora em que foi publicado** (`publishedAt`, UTC; não a hora em que foi lido, D344), a **posição** (`partição:offset`), a **chave**, o número de cabeçalhos e o estado `guardado`; abrir um registro mostra a partição, o offset, a chave, os cabeçalhos, a data completa da publicação e a hora em que foi lido.
- **Buscar** (`f`) é um **filtro** num stream: um texto procurado, sem diferenciar maiúsculas, na chave, nos cabeçalhos, no corpo, no id e na posição. As linhas passam a ser **só os registros que o têm** (o mais novo no topo), a tela **deixa de seguir o fim** e os **registros mais antigos são lidos** uma página por vez até haver 50 linhas abaixo do cursor, até 1000 registros lidos por rodada e até o primeiro registro guardado. `n`, ou `↓` nas últimas linhas, lê mais para trás. O título da tabela diz o texto e quantos registros foram lidos; a linha de estado, quantos o têm. Outro texto recomeça nos registros mais novos; `←` `→` levam o filtro para a outra partição. **`Esc`** (o rodapé mostra *limpar filtro*), `Espaço`, `Home` ou um texto vazio **encerram o filtro**, e o `Esc` seguinte fecha a tela: todos os registros de novo, do mais novo (`Espaço` também os acompanha). Numa **fila** não filtra (as mensagens seguradas continuam na lista): vai à próxima linha com o texto, do cursor para baixo, `n` à seguinte, e as linhas que o têm ficam destacadas (D346).
- **Grupo de referência** (`c`): um grupo de consumidores do stream mostrado **como referência**, um após o outro em ordem de nome e depois nenhum. A linha acima da tabela diz onde ele está na partição (offset confirmado e atraso), a lista de partições mostra o **atraso dele em cada partição**, e cada registro mostra `pendente` (offset ≥ o offset confirmado: o grupo ainda não o processou) ou `processado`. **Nada é lido como o grupo**: um membro tomaria partições dos consumidores de verdade e faria commit (D345). Os grupos são os da última leitura de `/partitions`.
- **Mover um grupo** (`R`, `manage`): *Mover um grupo de consumidores* pede o grupo (o de referência, ou o primeiro) e **para**: `earliest`, `latest` ou um momento o movem em **todas** as partições; um offset (o que está sob o cursor vem oferecido) o move só na **partição que está sendo navegada**. Depois, **o nome do grupo é digitado** para confirmar, como ao esvaziar uma fila, e vai `PUT /topics/{topic}/offsets`. Os membros perdem os empréstimos (leases) e leem da nova posição na próxima leitura. A linha de resultado diz onde ele ficou em cada partição, o grupo passa a ser o de referência e as partições são lidas de novo (D347).
- Confirmar, devolver, mudar a invisibilidade e esvaziar (`a`, `A`, `v`, `P`) são recusados com o motivo: não há o que confirmar.

## Partições de um stream

`t` na lista (ou *Partições do stream* no menu) abre a tela `Tópicos › nome · Partições`, lida de `GET /topics/{topic}/partitions` no intervalo do histórico dos gráficos. Numa fila ou num distribuidor a tecla é recusada com o motivo.

![As partições do stream clicks: primário, réplicas, início, fim e registros guardados de cada partição, e o atraso total de cada grupo de consumidores com o offset confirmado e o atraso na partição sob o cursor](../diagrams/img/pt-BR/tui-stream-partitions.png)

- **A tabela**: uma linha por partição com a partição, o primário, as réplicas, o início, o fim e os registros guardados (fim − início). Acima dela, uma linha com o número de partições, os registros guardados e os grupos de consumidores.
- **Os grupos de consumidores**: para cada grupo, o **atraso total** em todas as partições (o maior primeiro) e o offset confirmado e o atraso da **partição sob o cursor**. `↑ ↓` escolhem a partição e `Enter` lê os seus registros ([Mensagens de um stream](#mensagens-de-um-stream)). O atraso é o fim confirmado menos o offset confirmado pelo grupo.
- **Cada partição é lida do seu primário**, então isto não é a visão de um nó. Uma partição cujo primário não respondeu vem sem offsets e sem grupos: a linha dela é marcada (amarela, `—`) e uma linha sob a tabela a nomeia e avisa que os totais ficam baixos.

### Gráficos de um stream

`g` num stream abre os seus três gráficos, alimentados pela **mesma leitura** de `/partitions` da tela de Partições (um stream nunca lê as estatísticas de fila):

![Os gráficos do stream clicks: o atraso dos grupos de consumidores, os registros acrescentados por segundo e o fim de cada partição](../diagrams/img/pt-BR/tui-stream-charts.png)

| Gráfico | O que mostra |
|---|---|
| **Atraso dos grupos** | o **maior** atraso e uma linha por grupo seguido (o total nas partições): os maiores quando apareceram, no máximo três, como no gráfico de idade de uma fila |
| **Fluxo por segundo** | como numa fila, o que entra e o que sai: **entrada**, os registros gravados, e **saída**, uma linha por grupo seguido, com os registros que ele processou (quanto o seu offset confirmado andou). É medido entre duas leituras seguidas, contando só as partições que responderam nas duas; um offset que recuou (troca de primário, um grupo que foi movido) conta 0, nunca uma taxa negativa, e um grupo movido para a frente conta como se tivesse processado o que pulou |
| **Fim de cada partição** | uma linha por partição (no máximo 8 desenhadas), para ver partições desiguais; a lista mostra o maior fim |

- Uma leitura em que uma partição não respondeu deixa um **buraco** na linha dela, e os pontos ficam marcados como incompletos: a nota sob o gráfico diz que algumas amostras vêm de leituras incompletas.
- A janela, o congelamento, a escala e a exportação em CSV são os de todo gráfico. Os três também aparecem na faixa sob a [lista de tópicos](#tópicos), onde o último mostra só o maior fim; `g` continua do que a faixa já amostrou.

## Tokens

Uma tabela com nome, id, permissões, prefixos e validade; o **segredo nunca está na lista**. Um token expirado aparece em vermelho e um que expira em até 7 dias, em amarelo. `/` [filtra](#o-filtro) e `s` ordena (mais novo, mais antigo, nome, id).

- **Criar** (`n`): nome, as permissões (`publish`, `consume`, `create`, `manage`, `admin`), prefixos e validade. `admin` não tem prefixos e só o token raiz pode marcá-lo. A validade aceita vazio ou `none` (sem prazo), `30d` `12h` `90m` (a partir de agora), uma data (`2027-01-31`, início do dia em UTC) ou um instante RFC 3339.
- **O segredo aparece uma vez**, num popup: `c` o copia (OSC 52, se o terminal permitir) e `s` o grava em `taba-token-<id>.txt` na pasta atual (`0600` no Unix, nunca sobre um arquivo existente). Passados 30 s, ou quando a janela perde o foco, ele é escondido (pontos), e `c` ainda o copia. Fechar sem copiar nem salvar pede um segundo `Esc`. Ele nunca vai para um log, um erro ou o aviso do rodapé.
- **Editar** (`e`): só o nome e a validade; permissões e prefixos aparecem travados com o motivo (para mudá-los, **clone**).
- **Clonar** (`c`): abre *Criar* já preenchido. No popup do segredo, a caixa **Revogar o antigo ao fechar** (`r`) começa **desmarcada**.
- **Revogar** (`Del` ou `x`): confirmação que começa em **Cancelar**; vale em todos os nós.
- Sem o token raiz nem `admin`, a aba explica o `403` e qual token está em uso, em vez de mostrar uma lista vazia; sem autenticação no servidor, diz que não há tokens.

## Perfis

A lista mostra os perfis do `config.yml`, com o padrão (●) e o que está em uso. `Enter` abre o menu; `c` **conecta**: as próximas chamadas vão ao servidor do perfil, os históricos e as telas recomeçam, e a resposta que ainda vinha do servidor antigo é descartada.

- **Novo** (`n`) e **editar** (`e`): nome, `url`, `token-file`, `token`, `ca-file` e a caixa do perfil padrão; os outros campos do perfil (`output` e os tempos) são mantidos como estão. `Ctrl+t` testa os valores **ainda não salvos**.
- **Padrão** (`d`), **remover** (`Del` ou `x`, com confirmação em **Cancelar**) e **testar** (`t`, que faz `GET /topics?limit=1`).
- Gravar só troca `default` e `profiles` no arquivo: `ui` e `history` ficam como estão. O arquivo é reescrito inteiro e **comentários feitos à mão não são preservados**.
- Um token digitado no formulário vai para o arquivo **como foi digitado** (o `config.yml` não é criptografado) e a tela nunca o desenha (aparece como pontos); o formulário recomenda o `token-file`.
- O comando `taba-cli profile`, sem subcomando, ainda abre a tela de perfis antiga ([20-cli.md](20-cli.md#perfis)); a aba Perfis a substitui.

## Gateways

A aba mostra o que cada **gateway** ([39-gateway.md](39-gateway.md)) de cada nó está fazendo: as duas portas AWS (SQS e SNS), o AMQP e o Kafka, cada um desligado por padrão. Uma linha por **nó e protocolo**, lida de `GET /nodes/{nodeId}/gateways` (uma chamada por nó, **por nó**: um cliente ligado ao nó A não aparece no nó B).

![A aba Gateways num cluster de quatro nós com SQS, SNS, AMQP e Kafka ligados: uma linha por nó e protocolo com o estado, a porta, as conexões, as requisições e os erros](../diagrams/img/pt-BR/tui-gateways.png)

| Coluna | O que é |
|---|---|
| **Nó** | o nó dono daquela porta (o `*` marca o nó em uso); o id aparece só na primeira linha de cada nó |
| **Protocolo** | `SQS`, `SNS`, `AMQP` ou `KAFKA` |
| **Estado** | `ligado` ou `desligado`, que vem da configuração do nó (`gateway.<protocolo>.enabled`) |
| **Porta** | a porta em que o nó está **escutando** (o SQS e o SNS dividem a mesma); vazia quando o gateway está desligado |
| **Conex.** | conexões longas abertas agora (AMQP e Kafka; o SQS e o SNS atendem uma chamada por conexão) |
| **Req** | chamadas que o gateway fez à API do cliente |
| **Erros** | quantas dessas chamadas falharam (em vermelho quando não é zero) |

- **`Enter`** numa linha abre os números completos daquele protocolo naquele nó: além do que a tabela mostra, as conexões **aceitas** (total), **fechadas** e **recusadas**. `Esc`, `Enter` ou `q` fecham.
- **Desligado não é falha.** Um gateway desligado mostra `desligado`, sem porta e com zeros — é uma decisão da configuração, não uma leitura que falhou. Um gateway ligado e nunca usado também mostra zeros, e isso é a verdade.
- **Um nó que não responde** não é lido (a interface nem chama) e fica marcado **sob a tabela**, como no Cluster; um que parou de responder depois de já ter respondido mantém os últimos números, com o selo de leitura incompleta.
- **As mensagens por protocolo ainda não são contadas** (PRB-162): a rota não devolve `messagesIn`/`messagesOut`, e nem a tabela nem os gráficos inventam zeros para elas. Os números do mesmo gateway em **outro** nó são outros; quem soma é você.
- As métricas `taba.gateway.*` do Prometheus e do OTLP contam o mesmo ([13-observabilidade.md](13-observabilidade.md)), para quem quer histórico e alerta.

### Gráficos do fluxo

O **`g`** numa linha abre os gráficos do **nó dono daquela linha**, uma linha por protocolo (`SQS`, `SNS`, `AMQP`, `KAFKA`), cada um com o seu marcador e a sua cor na legenda:

| Gráfico | O que mostra |
|---|---|
| **Conexões** | as conexões longas abertas agora (AMQP e Kafka; o SQS e o SNS atendem uma chamada por conexão) |
| **Requisições por segundo** | as chamadas que o gateway fez à API do cliente, de duas leituras seguidas |
| **Erros por segundo** | quantas dessas chamadas falharam, de duas leituras seguidas |

- As linhas são os protocolos **daquele nó**: um cliente ligado ao nó A não aparece no nó B. Um protocolo desligado continua sendo uma linha, no zero.
- Um contador que **diminui** é um nó que reiniciou: o gráfico deixa um buraco ali e nunca desenha uma taxa negativa.
- O histórico é só o **amostrado desde que os gráficos abriram** (a cada 5 s, o mesmo intervalo dos gráficos do Cluster), e a nota sob o gráfico diz quanto já foi coletado. Para histórico longo e alerta, use o `GET /metrics`.
- A janela, o congelamento, a escala e a exportação em CSV são os de todo gráfico ([abaixo](#gráficos-janela-escala-e-exportação)); um nó que nunca respondeu não tem o que desenhar, e o `g` diz isso no rodapé.
- A leitura do nó pode falhar depois de já ter respondido: os gráficos mantêm os últimos números, com o selo de **leitura incompleta** na linha acima deles.

## Transações

Uma transação faz várias coisas juntas: **ou todas acontecem, ou nenhuma acontece** ([55-transacoes.md](55-transacoes.md)). Usar a interface sem elas não muda; `T`, em qualquer aba, começa uma.

### Montar uma

1. **`T` começa.** A caixa diz o que é uma transação e os passos; `Esc` fecha a caixa e a transação continua aberta, numa linha sob as abas.
2. **Receba.** Abra uma fila (`2`, depois `x`) e leia com `r`. Com uma transação aberta o formulário sugere reter as mensagens por 120 s, para dar tempo.
3. **Decida o que fazer com cada uma.** `a` dá ack, `v` devolve, `D` manda para a dead-letter, `A` dá ack em todas as outras. Nada é enviado: a linha mostra o que **vai** acontecer. Outra tecla troca a primeira, e a mesma tecla tira a mensagem.
4. **Publique.** `p`, em quantos tópicos quiser. O formulário tem a caixa **Na transação**, já marcada; desmarque para publicar na hora, fora da transação.
5. **`T` de novo, e `Enter`.** A revisão lista tudo, e `Enter` confirma numa só chamada. Uma caixa então diz para onde foi cada mensagem.

![A revisão de uma transação aberta: uma mensagem recebida para dar ack e as publicações, antes de confirmar](../diagrams/img/pt-BR/tui-transaction-review.png)

![A transação confirmada: o seu id e para onde foi cada mensagem](../diagrams/img/pt-BR/tui-transaction-committed.png)

Para **mostrar numa aula** que é tudo ou nada: deixe a fila de destino aberta noutro terminal enquanto publica (ninguém vê a mensagem), confirme (ela aparece), e depois repita deixando a retenção de uma mensagem recebida acabar enquanto outro consumidor a pega: a transação é abortada e nada é publicado.

| O que acontece | O que a interface faz |
|---|---|
| **Abortada**: uma mensagem não era mais sua | A transação continua aberta, com o item marcado. `Del` tira e `Enter` manda o resto, como outra transação |
| **Recusada**: um tópico que não existe, uma permissão | O mesmo, e ela não conta como transação |
| **Sem resposta** | Não se sabe se foi aplicada, então nada nela pode mudar: `Enter` repete com o mesmo `id`, e nada é feito duas vezes |
| **Ainda sendo aplicada** (`202`) | Está decidida; a interface pergunta até acabar |
| A retenção de uma mensagem acabou | A linha e a revisão avisam. `e` retém por mais tempo as que ainda são suas |

### A aba

![A aba Transações: quantas foram confirmadas e abortadas, o gráfico por segundo e as últimas transações do cluster](../diagrams/img/pt-BR/tui-transactions.png)

`6` mostra quantas foram confirmadas e abortadas desde que os nós iniciaram, as duas por segundo num gráfico, e as últimas transações do cluster, de quem quer que as tenha mandado: um programa (`Taba`), o RabbitMQ, o Kafka ou você. O que está em andamento fica no alto. **A lista fica parada**, como estava quando você abriu a aba: `r` lê de novo, e `Espaço` acompanha o cluster ao vivo, até outro `Espaço`.

`Enter` abre uma e mostra **o que há nela**: o que o estado significa, cada mensagem recebida e o que foi feito com ela, os grupos de consumidores movidos e para onde foi cada publicação. Numa abortada, o que teria sido feito, com o item que não passou marcado e o motivo. `↑ ↓` percorrem os itens. O corpo das mensagens só aparece nas desta sessão.

![Uma transação abortada, aberta: o motivo, a mensagem recebida que não passou, marcada, e as publicações que não aconteceram](../diagrams/img/pt-BR/tui-transaction-detail.png)

`f` abre uma pelo `id`, o que um programa registrou no log, e `/` [filtra](#o-filtro) a lista. Sem `admin` a aba tem só as desta sessão, e `f` abre as que o seu token mandou.

### Limites

- A transação que está sendo montada fica **só na memória da interface**: sair ou trocar de perfil a perde. Nada foi feito, e as mensagens voltam às suas filas quando a retenção acaba.
- Há uma por vez.
- Ela não move os offsets de um grupo de consumidores: use `POST /transactions` ou um conector.
- O detalhe de uma transação Kafka tem só o que a lista tem: o Kafka não diz o que há nela.

## Gráficos: janela, escala e exportação

Valem para os gráficos do nó, do cluster, do tópico e dos gateways.

| Tecla | O que faz |
|---|---|
| `+` · `-` | Janela maior · menor (1, 5, 15, 30 ou 60 min, nunca acima da retenção) |
| `Espaço` | Congela o gráfico (e retoma) |
| `z` | Escala automática, ou a partir do zero |
| `e` | Exporta a série visível em CSV: abre um popup com o nome do arquivo (`taba-<nó>-<série>.csv`, `taba-<tópico>-charts.csv` ou `taba-<nó>-gateways.csv`) e **nunca grava sobre um arquivo existente** |
| `Enter` · `Esc` | Tela cheia · sair dela |

Cada linha tem nome na legenda **e** marcador próprio, não só cor. O título mostra o valor de agora. As taxas vêm de contadores: um contador que diminui (nó reiniciado) é um reinício, nunca uma taxa negativa. Uma leitura incompleta (`partial`) é guardada marcada como tal. O histórico é só o amostrado desde que a interface abriu.

## Ainda não existe

| O quê | Situação |
|---|---|
| **Escutar** uma fila (long polling com auto-ack) | Não feito: hoje só se lê sob pedido (`r`). Para um laço contínuo use `taba-cli subscribe` |
| **Repetir** uma publicação *n* vezes | Não feito: use `taba-cli publish --count` |
| **Ordenar** as mensagens lidas, e os gráficos da seleção | Não feito. Buscar um texto já existe (`f`, [Mensagens de um stream](#mensagens-de-um-stream)) |
| Aba **Configuração** de um tópico | Não feita. Os grupos de um stream estão na sua tela de [Partições](#partições-de-um-stream); os grupos barulhentos de uma fila aparecem no gráfico de idade |
| Ler um stream **como grupo de consumidores** (empréstimos, geração, commit) | Não feito (D333, D345, PRB-160): a interface lê uma partição a partir de um offset e mostra um grupo só como referência (`c`); ela pode mover um grupo (`R`). Use `taba-cli consume --consumer-group` |
| Um valor de cabeçalho **com quebra de linha** | Não cabe na área de cabeçalhos, um por linha (PRB-159); use `taba-cli publish` |
| Filtro de tópicos por **tag** e por **condição** | Não feito; só o nome |
| Clique do mouse; layout estreito pensado para menos de 80 colunas | Só a roda do mouse; abaixo de 80 colunas algumas dicas são cortadas |
| **Subir** ou **matar** o processo de um nó | Fora do escopo: é do orquestrador |

## Problemas comuns

| Sintoma | Causa e saída |
|---|---|
| `taba-cli tui` imprime a ajuda e sai com `2` | Não há terminal (entrada ou saída redirecionada); rode num terminal |
| "Preciso de pelo menos 60 colunas por 16 linhas" | Aumente a janela; a tela volta sozinha |
| A aba Cluster só lista os nós e pede o token raiz | O token do perfil não é `admin` nem raiz; use `o` para outro perfil |
| Uma tecla aparece apagada com um motivo na linha de baixo | O token não tem a permissão, o nó não está num estado que aceite a ação |
| Símbolos estranhos no lugar de ícones e barras | `TABA_CLI_ASCII=1` |
| Sem cores | `NO_COLOR` está definida |
| "incompleto: nó X não respondeu" | Um nó não respondeu em 5 s; os números são os dos outros nós |
| `D` diz que só uma transação manda para a dead-letter | `T` começa uma |
| A mensagem aberta diz que não pode mais ser alterada | O tempo de invisibilidade acabou; leia de novo (`r`) |
| Tempo de espera e falhas de rede | O rodapé mostra `velho` e a hora do último dado bom; a interface tenta de novo sozinha |

## Fontes e provas

- Código: `connectors/rust/cli/src/tui` (um módulo por pasta, com `tests.rs` ao lado), `src/commands/tui.rs`, `src/settings` e os catálogos de idioma em `connectors/rust/cli/locales/{en-US,pt-BR}.yml` (um teste confere que os dois têm as mesmas chaves).
- Testes: `cargo test -p taba-cli` (testes unitários do núcleo, instantâneos de tela em 80×24 e 120×40 nos dois idiomas em `tests/snapshots/`, `tests/commands.rs`, `tests/packaging.rs` e, opcional, `tests/live_node.rs` contra um nó real com `TABA_LIVE_URL`). As imagens são da interface num terminal real, contra um cluster de quatro nós em Compose (`doc/diagrams/scripts/capture-tui.sh`): o script monta uma transação, revisa e confirma. Nem tudo o que a interface faz foi exercitado assim.
- As permissões: [14-seguranca.md](14-seguranca.md). As rotas: [16-api-cliente.md](16-api-cliente.md) e [17-api-operacao.md](17-api-operacao.md). Os comandos e os perfis: [20-cli.md](20-cli.md).

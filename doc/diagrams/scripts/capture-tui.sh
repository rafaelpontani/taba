#!/usr/bin/env bash
# Captura telas reais da TUI do taba-cli (doc/<lang>/20b, README) num cluster do Compose sob carga.
#
#   doc/diagrams/scripts/capture-tui.sh            # todos os idiomas (en-US e pt-BR)
#   doc/diagrams/scripts/capture-tui.sh --lang pt-BR
#
# Precisa de Docker e Node 22. Sobe o Compose da raiz se não estiver de pé, baixa o taba-cli
# Linux do último Release, gera carga com tui-load.mjs e grava com o VHS (em contêiner, na rede
# do Compose) os PNG em doc/diagrams/img/<lang>/tui-*.png. Os gráficos só mostram o que foi
# medido desde que a TUI abriu e as taxas são médias móveis de 5 min, por isso cada gravação
# espera o histórico encher (WARMUP, 330 s).
# Rode da raiz do repositório.
#
#   SHOTS="stream gateways" capture-tui.sh       # só essas sessões (padrão: cluster topics stream gateways transactions)
#   TABA_CLI_BIN=/caminho/taba-cli capture-tui.sh # um taba-cli Linux local em vez do último Release
#
# Sessões e capturas: cluster (tui-cluster, tui-node), topics (tui-topics, tui-queue-chart),
# stream (tui-stream-strip, tui-stream-charts, tui-stream-partitions, tui-stream), gateways (tui-gateways) e transactions
# (tui-transactions, tui-transaction-detail, tui-transaction-review, tui-transaction-committed).
set -euo pipefail

LANGS=(en-US pt-BR)
if [[ "${1:-}" == "--lang" ]]; then LANGS=("$2"); fi

SHOTS=(${SHOTS:-cluster topics stream gateways transactions})
VHS_IMAGE="${VHS_IMAGE:-ghcr.io/charmbracelet/vhs:v0.10.0}"
WARMUP="${WARMUP:-330}"
NETWORK="${NETWORK:-taba_default}"
ROOT="$(pwd)"
WORK="$(mktemp -d)"
# No Git Bash, gh e docker são programas Windows: precisam do caminho C:/... (MSYS_NO_PATHCONV abaixo).
if command -v cygpath > /dev/null; then WORK="$(cygpath -m "$WORK")"; fi
trap 'rm -rf "$WORK"; [[ -n "${LOAD_PID:-}" ]] && kill "$LOAD_PID" 2>/dev/null || true' EXIT

export MSYS_NO_PATHCONV=1

if ! docker compose ps --status running --format '{{.Name}}' | grep -q taba; then
  docker compose up -d --wait
fi

docker compose run --rm --entrypoint cat taba-cli /secrets/root-token > "$WORK/root-token" 2>/dev/null

if [[ -n "${TABA_CLI_BIN:-}" ]]; then
  cp "$TABA_CLI_BIN" "$WORK/taba-cli"
else
  VERSION="$(gh release view -R rafaelpontani/taba --json tagName -q .tagName)"
  gh release download "$VERSION" -R rafaelpontani/taba -p "taba-cli-${VERSION#v}-x86_64-unknown-linux-musl" -O "$WORK/taba-cli"
fi
chmod +x "$WORK/taba-cli"

cat > "$WORK/config.yml" <<'EOF'
default: production
profiles:
  production:
    url: http://haproxy:8080
    token-file: /vhs/root-token
EOF

# Uma transação abortada de id conhecido, para abrir na tela (tui-transaction-detail).
ABORTED="$(node -e 'const t=Date.now().toString(16).padStart(12,"0"),u=crypto.randomUUID();console.log(`${t.slice(0,8)}-${t.slice(8)}-7${u.slice(15)}`)')"

node doc/diagrams/scripts/tui-load.mjs --aborted "$ABORTED" --token-file "$WORK/root-token" --seconds $((WARMUP + 120)) > "$WORK/load.log" 2>&1 &
LOAD_PID=$!

# Uma sessão da TUI por tela e por idioma: o histórico dos gráficos de um tópico só é medido
# enquanto a lista de tópicos está aberta, e o do cluster enquanto a aba Cluster está.
tape() { # tape <lang> <nome> <teclas antes da espera> <passos depois da espera>
  cat > "$WORK/$2-$1.tape" <<EOF
Output $2-$1.gif
Set Shell bash
Set FontSize 16
Set Width 1440
Set Height 800
Set Padding 16
Set Theme "Catppuccin Mocha"
Env TABA_CLI_CONFIG "/vhs/config.yml"
Hide
Type "clear && /vhs/taba-cli tui --lang $1 --history-interval 1s --no-mouse"
Enter
Sleep 3s
$3
Sleep ${WARMUP}s
Show
Sleep 1s
$4
EOF
}

for lang in "${LANGS[@]}"; do
  tape "$lang" cluster "" "Screenshot tui-cluster-$lang.png
Type \"i\"
Sleep 2s
Screenshot tui-node-$lang.png"
  # O filtro (/) escolhe o tópico pelo nome, seja qual for a lista do cluster.
  tape "$lang" topics "Type \"2\"
Sleep 2s
Type \"/orders\"
Enter
Sleep 1s" "Screenshot tui-topics-$lang.png
Type \"g\"
Sleep 2s
Down
Enter
Sleep 2s
Screenshot tui-queue-chart-$lang.png"
  # O stream clicks: os gráficos (medidos durante a espera), as partições com o atraso dos grupos e
  # as mensagens com o grupo analytics como referência (c), que marca o que ele ainda não processou.
  tape "$lang" stream "Type \"2\"
Sleep 2s
Type \"/clicks\"
Enter
Sleep 1s" "Screenshot tui-stream-strip-$lang.png
Type \"g\"
Sleep 2s
Screenshot tui-stream-charts-$lang.png
Escape
Sleep 1s
Type \"t\"
Sleep 4s
Screenshot tui-stream-partitions-$lang.png
Escape
Sleep 1s
Type \"x\"
Sleep 4s
Type \"c\"
Sleep 1s
Screenshot tui-stream-$lang.png"
  tape "$lang" gateways "Type \"5\"" "Screenshot tui-gateways-$lang.png"
  # Uma transação montada à mão: lê reservations, dá ack numa mensagem, devolve outra, publica em shipments e confirma.
  tape "$lang" transactions "Type \"6\"" "Screenshot tui-transactions-$lang.png
Type \"/$ABORTED\"
Enter
Sleep 2s
Screenshot tui-transaction-detail-$lang.png
Escape
Sleep 1s
Type \"2\"
Sleep 2s
Type \"/reservations\"
Enter
Sleep 1s
Type \"x\"
Sleep 1s
Type \"T\"
Sleep 1s
Escape
Sleep 1s
Type \"r\"
Sleep 1s
Enter
Sleep 1s
Enter
Sleep 2s
Type \"a\"
Sleep 1s
Down
Type \"v\"
Sleep 1s
Escape
Sleep 1s
Escape
Sleep 1s
Type \"/\"
Backspace 20
Type \"shipments\"
Enter
Sleep 1s
Type \"x\"
Sleep 1s
Type \"p\"
Sleep 1s
Type '{\"shipment\":1}'
Ctrl+S
Sleep 1s
Type \"T\"
Sleep 1s
Screenshot tui-transaction-review-$lang.png
Enter
Sleep 2s
Screenshot tui-transaction-committed-$lang.png"
done

# Todas as sessões gravam em paralelo, sob a mesma carga.
pids=()
for lang in "${LANGS[@]}"; do
  for name in "${SHOTS[@]}"; do
    docker run --rm --network "$NETWORK" -v "$WORK:/vhs" -w /vhs "$VHS_IMAGE" "$name-$lang.tape" > "$WORK/vhs-$name-$lang.log" 2>&1 &
    pids+=($!)
  done
done
failed=0
for pid in "${pids[@]}"; do wait "$pid" || failed=1; done
if [[ $failed == 1 ]]; then
  tail -n 20 "$WORK"/vhs-*.log >&2
  exit 1
fi
cat "$WORK/load.log"

for lang in "${LANGS[@]}"; do
  for png in "$WORK"/tui-*-"$lang".png; do
    shot="$(basename "$png" "-$lang.png")"
    cp "$png" "$ROOT/doc/diagrams/img/$lang/$shot.png"
    echo "doc/diagrams/img/$lang/$shot.png"
  done
done

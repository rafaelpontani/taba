#!/usr/bin/env bash
# The reference of the AMQP 0-9-1 protocol: the real RabbitMQ, in the oldest series still in wide use (3.13, the one of
# bench/systems/rabbitmq) and the newest one. A line of scenarios/amqp/reference/ must pass on both, with no line skipped:
# there is no emulator here, the reference is the system itself.
#
# For `source` from lib.sh.

# version -> image, pinned by digest (D226).
gw_reference_image() {
  case "$1" in
    3.13) echo "rabbitmq:3.13.7@sha256:87178a0ee3e2f52980ba356d38646ed1056705ff2d5ff281f8965456eaa0c1e3" ;;
    4.4) echo "rabbitmq:4.4.1@sha256:081a2fa04e33290157429b45fd6ec58ac4ed4007d7851fdc33d9d18f626699d7" ;;
    *) gw_die "unknown RabbitMQ version: $1 (3.13 or 4.4)" ;;
  esac
}
gw_reference_versions() { echo "3.13 4.4"; }

GW_REFERENCE=""

# The rabbitmq_delayed_message_exchange plugin built for each version: its release and sha256 (D226, D355). A version
# with no release built for it (4.2.0 only declares the broker 4.2) has none, and the scenarios that need the plugin
# (GW_PLUGIN_FILES) do not run on it.
gw_delayed_plugin() {
  case "$1" in
    3.13) echo "3.13.0 3479180df03fa830fd59ccf638a60eee8f0e8261524a8616685522d7b8d9a9ee" ;;
    *) echo "" ;;
  esac
}

# The extra scenario files of the reference <version>: those of the plugins it has.
gw_reference_extra_files() {
  [ -z "$(gw_delayed_plugin "$1")" ] || echo "${GW_PLUGIN_FILES[*]}"
}

# Downloads the plugin of <version> into .out/plugins (once), checks its sha256 and prints the docker options that load
# and enable it; prints nothing for a version without one.
gw_delayed_plugin_options() {
  local plugin release sum dir file
  plugin="$(gw_delayed_plugin "$1")"
  [ -n "$plugin" ] || return 0
  read -r release sum <<<"$plugin"
  dir="$GW_DIR/.out/plugins"
  file="$dir/rabbitmq_delayed_message_exchange-$release.ez"
  mkdir -p "$dir"
  if [ ! -f "$file" ]; then
    curl -fsSL -o "$file.part" \
      "https://github.com/rabbitmq/rabbitmq-delayed-message-exchange/releases/download/v$release/rabbitmq_delayed_message_exchange-$release.ez" \
      || gw_die "could not download the delayed-message plugin $release"
    mv "$file.part" "$file"
  fi
  echo "$sum  $file" | sha256sum -c --quiet - >&2 || { rm -f "$file"; gw_die "the delayed-message plugin $release does not match its sha256"; }
  printf '[rabbitmq_delayed_message_exchange].\n' >"$dir/enabled_plugins"
  echo "-v $(gw_hostpath "$dir")/rabbitmq_delayed_message_exchange-$release.ez:/opt/rabbitmq/plugins/rabbitmq_delayed_message_exchange-$release.ez:ro -v $(gw_hostpath "$dir")/enabled_plugins:/etc/rabbitmq/enabled_plugins:ro"
}

# Starts RabbitMQ <version> with one user (the reference has no tokens: scenarios/amqp/taba/ never runs on it).
gw_target_reference_up() {
  local version="$1" image plugin
  image="$(gw_reference_image "$version")"
  # gw_die inside $(...) only ends the subshell: stop here too, not later with the plugin's scenarios failing.
  plugin="$(gw_delayed_plugin_options "$version")" || exit 1
  GW_REFERENCE="gb-rabbitmq-${version//./}-$$"
  GW_CONTAINERS+=("$GW_REFERENCE")
  gw_step "Starting RabbitMQ $version ($image)${plugin:+ with the delayed-message plugin}"
  # shellcheck disable=SC2086 # the plugin options are words on purpose
  docker run -d --name "$GW_REFERENCE" --network "$GW_NETWORK" $plugin \
    -e RABBITMQ_DEFAULT_USER=gb -e RABBITMQ_DEFAULT_PASS=gbsecret "$image" >/dev/null
  local deadline=$((SECONDS + 120))
  # The log line, not rabbitmq-diagnostics: a docker exec as root before the server starts writes the Erlang cookie with
  # the wrong owner, and the server does not start.
  until docker logs "$GW_REFERENCE" 2>&1 | grep -q "Server startup complete"; do
    [ "$SECONDS" -lt "$deadline" ] || { docker logs --tail 30 "$GW_REFERENCE" >&2; gw_die "RabbitMQ $version did not start"; }
    sleep 2
  done
  GW_RUN_ID="${GW_RUN_ID:-$(date +%m%d%H%M%S)}"
  GW_URI="amqp://gb:gbsecret@$GW_REFERENCE:5672"
  GW_CREDS=("ok=gb:gbsecret")
}

# What a framework declared on the reference (phase 1 of the plan): the definitions, without users and permissions.
gw_reference_definitions() {
  docker exec "$GW_REFERENCE" rabbitmqctl -q export_definitions - 2>/dev/null
}

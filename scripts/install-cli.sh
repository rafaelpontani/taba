#!/bin/sh
# Installs the taba-cli (the Taba command line).
#
#   curl -fsSL https://raw.githubusercontent.com/rafaelpontani/taba/main/scripts/install-cli.sh | sh
#
# Linux, macOS and Windows (Git Bash / MINGW64, MSYS, Cygwin), x86_64 and arm64: downloads the binary of the latest final
# GitHub Release and checks its SHA256. Afterwards, `taba-cli upgrade` updates it.
# On Debian, Ubuntu, Fedora, RHEL, openSUSE and the like it installs the .deb or .rpm of the Release (it needs root or
# sudo), and on Windows the .msi (for the current user, no administrator); where that is not possible, it puts the binary
# in the destination folder.
# When the Release has no binary for the system (macOS and Windows before they were published), it uses
#   1. `cargo install taba-cli --locked`, when cargo exists; otherwise
#   2. a `taba-cli` shell shim that runs the image rafaelpontani/taba-cli in Docker.
# On native Windows (PowerShell) use scripts/install-cli.ps1.
#
# Environment:
#   TABA_CLI_VERSION   version to install, for example 0.1.1 (default: the latest final version)
#   TABA_CLI_DIR       destination folder (default: $HOME/.local/bin); setting it installs the binary, not the package
#   TABA_CLI_PACKAGE=0 installs the binary even where the package could be used
#   TABA_CLI_DOCKER=1  forces the Docker shim
set -eu

REPO=rafaelpontani/taba
DEST=${TABA_CLI_DIR:-$HOME/.local/bin}
version=${TABA_CLI_VERSION:-}
version=${version#v}

fail() { echo "install-cli: $*" >&2; exit 1; }

warn_path() {
  case ":$PATH:" in
    *":$1:"*) ;;
    *) echo "Note: $1 is not in your PATH; add: export PATH=\"$1:\$PATH\"" ;;
  esac
}

install_with_cargo() {
  echo "cargo install taba-cli --locked${version:+ --version $version}"
  # shellcheck disable=SC2086
  cargo install taba-cli --locked ${version:+--version $version}
  warn_path "$HOME/.cargo/bin"
  taba-cli --version 2>/dev/null || "$HOME/.cargo/bin/taba-cli" --version || true
}

install_docker_shim() {
  tag=${version:-latest}
  mkdir -p "$DEST"
  # Inside the container 127.0.0.1 is not the host; MSYS_NO_PATHCONV keeps Git Bash from rewriting arguments.
  cat > "$DEST/taba-cli" <<SHIM
#!/bin/sh
export MSYS_NO_PATHCONV=1
exec docker run --rm -i -e TABA_CLI_URL="\${TABA_CLI_URL:-http://host.docker.internal:8080}" -e TABA_CLI_TOKEN rafaelpontani/taba-cli:$tag "\$@"
SHIM
  chmod 755 "$DEST/taba-cli"
  echo "Installed: $DEST/taba-cli (runs rafaelpontani/taba-cli:$tag in Docker)"
  warn_path "$DEST"
}

# deb, rpm, msi or nothing: what this system installs; on Linux, when there is a way to become root.
package_kind() {
  if [ "${TABA_CLI_PACKAGE:-}" = 0 ] || [ -n "${TABA_CLI_DIR:-}" ]; then return; fi
  case "$(uname -s)" in
    Linux) ;;
    MINGW*|MSYS*|CYGWIN*) echo msi; return ;;
    *) return ;;
  esac
  # By the distribution and not by the commands: dpkg and rpm also exist where they do not manage the system.
  # shellcheck disable=SC1091
  family=$(. /etc/os-release 2>/dev/null && echo " ${ID:-} ${ID_LIKE:-} ") || return 0
  case "$family" in
    *" debian "*|*" ubuntu "*) kind=deb tool=dpkg ;;
    *" fedora "*|*" rhel "*|*" centos "*|*suse*) kind=rpm tool=rpm ;;
    *) return ;;
  esac
  command -v "$tool" >/dev/null 2>&1 || return 0
  if [ "$(id -u)" != 0 ]; then
    # sudo asks for the password on the terminal, not on the input, which is this script in `curl | sh`.
    command -v sudo >/dev/null 2>&1 || return 0
    sudo -n true 2>/dev/null || (: </dev/tty) 2>/dev/null || return 0
  fi
  echo "$kind"
}

as_root() {
  if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi
}

# download <file>: brings it from the Release to $tmp and checks its SHA256; fails if the Release does not have it.
download() {
  expected=$(grep "[ *]$1\$" "$tmp/SHA256SUMS" | cut -d' ' -f1 || true)
  [ -n "$expected" ] || return 1
  echo "Downloading $1..."
  curl -fsSL -o "$tmp/$1" "$base/$1" || fail "download failed: $base/$1"
  if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$tmp/$1" | cut -d' ' -f1)
  else
    actual=$(shasum -a 256 "$tmp/$1" | cut -d' ' -f1)
  fi
  [ "$expected" = "$actual" ] || fail "SHA256 of $1 does not match (expected $expected, got $actual)"
}

# Installs the package; fails (and the binary is used) if the Release has none or the system refuses it.
install_package() {
  case "$1-$arch" in
    deb-x86_64)  package="taba-cli_${version}_amd64.deb" ;;
    deb-aarch64) package="taba-cli_${version}_arm64.deb" ;;
    msi-x86_64)  package="taba-cli-$version-x64.msi" ;;
    msi-aarch64) package="taba-cli-$version-arm64.msi" ;;
    rpm-*)       package="taba-cli-$version-1.$arch.rpm" ;;
  esac
  download "$package" || return 1
  if [ "$1" = msi ]; then
    # Git Bash would rewrite the options that begin with a slash.
    MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' msiexec /i "$(cygpath -w "$tmp/$package")" /qn /norestart \
      || { echo "The installer failed; using the binary."; return 1; }
    installed="$(cygpath -u "$LOCALAPPDATA")/Programs/Taba/taba-cli.exe"
    # A Docker shim of an earlier install would come first.
    if head -c 2 "$DEST/taba-cli" 2>/dev/null | grep -q '#!'; then rm -f "$DEST/taba-cli"; fi
    echo "Installed: $installed (open the terminal again to have it in the PATH)"
    "$installed" --version || true
    return 0
  fi
  if [ "$(id -u)" != 0 ]; then echo "Installing the package with sudo..."; fi
  # Without apt or dnf: the package needs nothing else. An older version can be chosen on purpose.
  case "$1" in
    deb) as_root dpkg -i "$tmp/$package" ;;
    rpm) as_root rpm -U --oldpackage --replacepkgs "$tmp/$package" ;;
  esac || { echo "The package could not be installed; using the binary."; return 1; }
  echo "Installed: /usr/bin/taba-cli"
  first=$(command -v taba-cli || true)
  if [ -n "$first" ] && [ "$(readlink -f "$first")" != "$(readlink -f /usr/bin/taba-cli)" ]; then
    echo "Note: another taba-cli comes first in your PATH: $first (delete it to use the new one)"
  fi
  /usr/bin/taba-cli --version || true
}

install_without_binary() {
  if command -v cargo >/dev/null 2>&1 && [ "${TABA_CLI_DOCKER:-}" != 1 ]; then
    install_with_cargo
  elif command -v docker >/dev/null 2>&1; then
    install_docker_shim
  else
    fail "install Rust (https://rustup.rs) and run: cargo install taba-cli --locked  (or install Docker)"
  fi
  exit 0
}

exe=
case "$(uname -s)" in
  Linux)  system=unknown-linux-musl ;;
  Darwin) system=apple-darwin ;;
  MINGW*|MSYS*|CYGWIN*) system=pc-windows-msvc; exe=.exe ;;
  *) system= ;;
esac
case "$(uname -m)" in
  x86_64|amd64)  arch=x86_64 ;;
  aarch64|arm64) arch=aarch64 ;;
  *) arch= ;;
esac

if [ "${TABA_CLI_DOCKER:-}" = 1 ]; then
  install_without_binary
fi
if [ -z "$system" ] || [ -z "$arch" ]; then
  echo "No Release binary for $(uname -s) $(uname -m)."
  install_without_binary
fi
target=$arch-$system

if [ -z "$version" ]; then
  # /releases/latest redirects to the newest final Release (candidates are pre-releases and are skipped).
  url=$(curl -fsSL -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest") \
    || fail "could not find the latest version"
  version=${url##*/v}
fi

base="https://github.com/$REPO/releases/download/v$version"
file="taba-cli-$version-$target$exe"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

curl -fsSL -o "$tmp/SHA256SUMS" "$base/SHA256SUMS" || fail "download failed: $base/SHA256SUMS"

kind=$(package_kind)
if [ -n "$kind" ] && install_package "$kind"; then
  exit 0
fi

if ! download "$file"; then
  echo "The Release $version has no binary for $target."
  install_without_binary
fi

mkdir -p "$DEST"
install -m 755 "$tmp/$file" "$DEST/taba-cli$exe"
# On Windows the .exe takes the place of a Docker shim of an earlier install, which has the same name without it.
if [ -n "$exe" ] && head -c 2 "$DEST/taba-cli" 2>/dev/null | grep -q '#!'; then rm -f "$DEST/taba-cli"; fi
echo "Installed: $DEST/taba-cli$exe"
warn_path "$DEST"
"$DEST/taba-cli$exe" --version || true

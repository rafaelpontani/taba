#!/bin/sh
# Builds the .deb and .rpm of taba-cli from a static Linux binary (build.sh, or the CI artifact). Needs only Docker.
#
#   package.sh <version> <amd64|arm64> <binary> <output folder>
#   package.sh --check <output folder>      installs, runs and removes the packages of this machine's architecture
#
# build-connector-rust.yml builds them and release.yml puts them on the Release (doc/en-US/27-ci-cd.md).
set -eu
export MSYS_NO_PATHCONV=1   # Git Bash on Windows would rewrite the paths of the containers

NFPM=goreleaser/nfpm:v2.49.2@sha256:e99e1949b642d2062086ad5d26e83259ff063ee5e05d7dfec2d031af6d3e9c61
DEBIAN=debian:12-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c
FEDORA=fedora:43@sha256:f01112b9a1f1d0504ad962d9adfa401425033f8ab067e0a821904ebdde5b8ca5

usage() { sed -n '2,7p' "$0" >&2; exit 2; }

# The path as Docker reads it (C:/... on Git Bash).
folder() { (cd "$1" && { pwd -W 2>/dev/null || pwd; }); }

if [ "${1:-}" = --check ]; then
  [ $# -eq 2 ] || usage
  out=$(folder "$2")
  case "$(docker version --format '{{.Server.Arch}}')" in
    arm64) deb=arm64 rpm=aarch64 ;;
    *)     deb=amd64 rpm=x86_64 ;;
  esac
  docker run --rm -v "$out:/packages:ro" "$DEBIAN" sh -euc "
    dpkg -i /packages/taba-cli_*_$deb.deb
    taba-cli --version
    test -x /usr/bin/taba-cli
    dpkg -S /usr/bin/taba-cli
    dpkg -r taba-cli
    test ! -e /usr/bin/taba-cli"
  docker run --rm -v "$out:/packages:ro" "$FEDORA" sh -euc "
    rpm -i /packages/taba-cli-*.$rpm.rpm
    taba-cli --version
    test -x /usr/bin/taba-cli
    rpm -qf /usr/bin/taba-cli
    rpm -e taba-cli
    test ! -e /usr/bin/taba-cli"
  echo "packages checked: $deb.deb and $rpm.rpm"
  exit 0
fi

[ $# -eq 4 ] || usage
version=$1 arch=$2 binary=$3 out=$4
case "$arch" in
  amd64) rpm=x86_64 ;;
  arm64) rpm=aarch64 ;;
  *) usage ;;
esac
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$binary" "$work/taba-cli"
cp "$here/../../../LICENSE" "$work/LICENSE"
cp "$here/../packaging/nfpm.yaml" "$work/nfpm.yaml"

for file in "taba-cli_${version}_$arch.deb" "taba-cli-$version-1.$rpm.rpm"; do
  docker run --rm --user "$(id -u):$(id -g)" -e VERSION="$version" -e ARCH="$arch" -v "$(folder "$work"):/work" -w /work \
    "$NFPM" package --config nfpm.yaml --packager "${file##*.}" --target "$file"
  cp "$work/$file" "$out/$file"
  echo "$out/$file"
done

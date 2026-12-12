#!/usr/bin/env bash
# The highlights of a version, from the "What's new" page (doc/en-US/54-whats-new.md, D368), for the top of its GitHub
# Release: the section "## vX.Y.Z (...)" of a final, the section "## Next version" of a candidate (X.Y.Z-rc.N). The
# heading of the section is left out (the Release already has the version as its title) and the links to other
# documents become absolute links to them at the version's tag. Prints nothing when the section is missing or empty.
#
#   .github/scripts/release-notes.sh 0.3.31          # the highlights of the final 0.3.31
#   .github/scripts/release-notes.sh 0.3.32-rc.1     # the "Next version" section
#   .github/scripts/release-notes.sh 0.3.32 --check  # fails unless 0.3.32 has its section in both languages and
#                                                    # "Next version" is back to empty (the "Release vX.Y.Z" pull request)
set -euo pipefail

version="${1:?usage: release-notes.sh <version> [--check]}"
mode="${2:-}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
en="$root/doc/en-US/54-whats-new.md"
pt="$root/doc/pt-BR/54-novidades.md"
repo="${GITHUB_REPOSITORY:-rafaelpontani/taba}"

# The lines of the section whose heading is <heading> or starts with "<heading> ", without the heading.
section() {
  awk -v want="$2" '
    /^## / {
      if (inside) exit
      if ($0 == want || index($0, want " ") == 1) { inside = 1; next }
    }
    inside { print }
  ' "$1"
}

# The lines that say something: not blank and not the placeholder of an empty "Next version".
content() { grep -v -E '^[[:space:]]*$|^_(Nothing yet|Nada ainda)\._$' || true; }

if [[ $mode == --check ]]; then
  [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "::error::'$version' is not the version of a final (X.Y.Z)" >&2; exit 1; }
  failed=0
  for file in "$en" "$pt"; do
    name="${file#"$root"/}"
    if [[ -z "$(section "$file" "## v$version" | content)" ]]; then
      echo "::error file=$name::$name has no section '## v$version (<date>)': write what the version brings (AGENTS.md, D368)"
      failed=1
    fi
  done
  for pair in "$en|## Next version" "$pt|## Próxima versão"; do
    file="${pair%%|*}"
    heading="${pair#*|}"
    name="${file#"$root"/}"
    if [[ -n "$(section "$file" "$heading" | content)" ]]; then
      echo "::error file=$name::$name still has text under '$heading': move it to the section of v$version"
      failed=1
    fi
  done
  exit "$failed"
fi

if [[ $version == *-* ]]; then
  heading="## Next version"
else
  heading="## v$version"
fi
text="$(section "$en" "$heading")"
[[ -n "$(content <<<"$text")" ]] || exit 0
# Relative links to the documents ([..](39-gateway.md#kafka)) only work inside doc/en-US: point them at the tag.
sed -E "s#\]\(([0-9][0-9a-z]*-[a-z0-9-]+\.md)#](https://github.com/$repo/blob/v$version/doc/en-US/\1#g" <<<"$text" \
  | sed -e '/./,$!d' -e :a -e '/^\n*$/{$d;N;ba' -e '}'

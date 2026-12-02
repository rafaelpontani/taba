#!/usr/bin/env bash
# Runs the chart tests.
#   ./run.sh              static (00) + every use case (they need kind/kubectl/helm)
#   ./run.sh static       only the static ones (no cluster)
#   ./run.sh 01 05 12     only these use cases (the number of uc-NN)
# Exit code: 0 all ok (skipped ones do not count as failures) · 1 some failure.
cd "$(dirname "${BASH_SOURCE[0]}")" || exit 1

if [ $# -eq 0 ]; then scripts=(00-static.sh uc-*.sh)
elif [ "$1" = static ]; then scripts=(00-static.sh)
else scripts=(); for n in "$@"; do scripts+=($(ls uc-"$n"-*.sh 2>/dev/null)); done
fi

declare -A result
failed=0
for s in "${scripts[@]}"; do
  printf '\n\033[1m== %s ==\033[0m\n' "$s"
  bash "$s"; code=$?
  case $code in
    0)  result[$s]=ok ;;
    77) result[$s]=skipped ;;
    *)  result[$s]=FAILED; failed=1 ;;
  esac
done

printf '\n\033[1mSummary\033[0m\n'
for s in "${scripts[@]}"; do printf '  %-40s %s\n' "$s" "${result[$s]}"; done
exit $failed

#!/usr/bin/env bash
# Run from any directory. The selector reads the worktree without changing the index.
set -euo pipefail
cd "$(dirname "$0")/.."
run_check() { bash scripts/check-commands.sh "$@"; }

checks=$(run_check plan)
printf '%s\n' "$checks"
if [[ ${1:-} == --plan ]]; then exit 0; fi
run_check selector
mapfile -t selected <<< "$checks"
for check in "${selected[@]}"; do
    case "$check" in
        application|packages\ *)
            if [[ $check == application ]]; then
                set -- true ""
            else
                set -- false "${check#packages }"
            fi
            run_check format
            run_check lint "$@"
            run_check test "$@"
            ;;
        website) run_check website; run_check links ;;
        CI\ *) continue ;;
        *) run_check "$check" ;;
    esac
done

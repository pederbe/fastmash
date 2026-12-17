#!/usr/bin/env bash
# Run from any directory. The selector reads the worktree without changing the index.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
rustc --edition 2024 scripts/check.rs -o "$tmp/select"
checks=$("$tmp/select")
printf '%s\n' "$checks"
if [[ ${1:-} == --plan ]]; then exit 0; fi
rustfmt --edition 2024 --check scripts/check.rs
rustc --edition 2024 --test scripts/check.rs -o "$tmp/test"
"$tmp/test"
mapfile -t selected <<< "$checks"
for check in "${selected[@]}"; do
    case "$check" in
        application)
            cargo fmt --all --check
            cargo clippy --locked --workspace --all-targets -- -D warnings
            cargo build --locked --manifest-path release/publication-test-server/Cargo.toml --target-dir target --bins
            cargo test --locked --release --workspace
            cargo build --locked --release --workspace --target-dir target
            version=$(cargo pkgid -p fastmash)
            corpus=(target/release/fastmash-corpus --binary target/release/fastmash --expected-version "${version##*@}")
            "${corpus[@]}"
            "${corpus[@]}" --stdin-file
            ;;
        tooling)
            bash .github/scripts/test-ci-scope.sh
            manifest=release/publication-test-server/Cargo.toml
            cargo fmt --manifest-path "$manifest" --check
            tests=(--test pgo_training --test release_delivery --test ci_workflow)
            cargo clippy --locked --manifest-path "$manifest" --target-dir target --bin fastmash-pgo-train "${tests[@]}" -- -D warnings
            cargo test --locked --manifest-path "$manifest" --target-dir target "${tests[@]}"
            ;;
        website)
            python3 -B scripts/check_public_references.py
            cargo test --locked -p fastmash --test documentation
            PYTHONDONTWRITEBYTECODE=1 bash scripts/build_site.sh
            lychee --offline --no-progress --fallback-extensions html --index-files index.html --root-dir docs/book docs/book
            ;;
        browser)
            npm run test:landing
            npm run test:docs
            ;;
        *) exit 1 ;;
    esac
done

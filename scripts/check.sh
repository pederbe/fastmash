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
manifest=release/publication-test-server/Cargo.toml
mapfile -t selected <<< "$checks"
for check in "${selected[@]}"; do
    case "$check" in
        workflow)
            for script in scripts/check.sh .github/scripts/*.sh; do bash -n "$script"; done
            bash .github/scripts/test-ci-scope.sh
            ;;
        tooling|packages-repository)
            for script in release/{prepare-linux,build,train-pgo,check-crate-packages,publish-crates,changelog}.sh; do
                bash -n "$script"
            done
            cargo fmt --manifest-path "$manifest" --check
            if [[ $check == packages-repository ]]; then
                shellcheck release/package-repository.sh release/publish-package-repository.sh \
                    release/package-publication-fixtures.sh release/test-package-publication.sh \
                    release/test-package-repository.sh release/check-installed.sh \
                    packaging/conda-forge/build.sh packaging/conda-forge/run_test.sh \
                    release/macos-archive.sh packaging/fedora/prepare-sources.sh
                cargo clippy --locked --manifest-path "$manifest" --target-dir target --all-targets -- -D warnings
                cargo test --locked --manifest-path "$manifest" --target-dir target
            else
                tests=(--test pgo_training --test release_delivery --test ci_workflow)
                cargo clippy --locked --manifest-path "$manifest" --target-dir target --bin fastmash-pgo-train "${tests[@]}" -- -D warnings
                cargo test --locked --manifest-path "$manifest" --target-dir target "${tests[@]}"
            fi
            ;;
        application|packages\ *)
            cargo fmt --all --check
            if [[ $check == application ]]; then
                cargo clippy --locked --workspace --all-targets -- -D warnings
                cargo build --locked --manifest-path "$manifest" --target-dir target --bins
                cargo test --locked --release --workspace
                cargo build --locked --release --workspace --target-dir target
            else
                read -ra packages <<< "${check#packages }"
                case " $check " in
                    *" fastmash "*|*" fastmash-corpus-driver "*)
                        cargo build --locked --manifest-path "$manifest" --target-dir target --bins
                        cargo build --release -p fastmash -p fastmash-corpus-driver --bins --locked --target-dir target
                        ;;
                esac
                for package in "${packages[@]}"; do
                    cargo clippy --locked -p "$package" --all-targets -- -D warnings
                    cargo test --locked --release -p "$package"
                done
            fi
            ;;
        corpus)
            version=$(cargo pkgid -p fastmash)
            corpus=(target/release/fastmash-corpus --binary target/release/fastmash --expected-version "${version##*@}")
            "${corpus[@]}"
            "${corpus[@]}" --stdin-file
            ;;
        licenses)
            cmp LICENSE-MIT crates/cli/LICENSE-MIT
            cmp LICENSE-APACHE crates/cli/LICENSE-APACHE
            cargo deny check
            ;;
        locale)
            icu=tools/icu-exemplars/Cargo.toml
            cargo fmt --manifest-path "$icu" --check
            cargo clippy --manifest-path "$icu" --target-dir target --all-targets --locked -- -D warnings
            cargo test --manifest-path "$icu" --target-dir target --locked
            cargo deny --manifest-path "$icu" check
            ;;
        website)
            python3 -B -m unittest discover -s scripts -p 'test_check_public_references.py'
            python3 -B scripts/check_public_references.py
            cargo test --locked -p fastmash --test documentation
            PYTHONDONTWRITEBYTECODE=1 bash scripts/build_site.sh
            lychee --offline --no-progress --fallback-extensions html --index-files index.html --root-dir docs/book docs/book
            ;;
        install-docs)
            cargo test --locked -p fastmash --test archive_installation documented_archive_method_installs_and_updates_the_extracted_executable -- --exact
            ;;
        browser)
            npm run test:landing
            npm run test:docs
            python3 -B scripts/benchmark_chart.py svg docs/src/benchmarks/core-jobs.tsv "$tmp/core-jobs.svg"
            WRANGLER_SEND_METRICS=false npx wrangler deploy --dry-run --outdir "$tmp/website-dry-run"
            TMPDIR="$tmp" node scripts/demo/record.mjs --preview --og
            ;;
        CI\ *) continue ;;
        *) exit 1 ;;
    esac
done

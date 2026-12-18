#!/usr/bin/env bash
# Commands used by both scripts/check.sh and hosted workflow steps.
set -euo pipefail
cd "$(dirname "$0")/.."
manifest=release/publication-test-server/Cargo.toml
icu=tools/icu-exemplars/Cargo.toml

workspace_test() { cargo test --locked --release --workspace "$@"; }
workspace_build() { cargo build --locked --release --workspace --target-dir target "$@"; }
tools_fmt() { cargo fmt --manifest-path "$manifest" --check; }
tools_lint() { cargo clippy --locked --manifest-path "$manifest" --target-dir target "$@" -- -D warnings; }
tools_test() { cargo test --locked --manifest-path "$manifest" --target-dir target "$@"; }

# Hosted jobs use the pinned cargo-deny action. Provide its inputs from the
# same settings used with the local executable.
check_dependencies() {
    local path=$1 mode=$2 command=check
    local -a arguments=(--all-features)
    case "$mode" in
        local) cargo deny --manifest-path "$path" "${arguments[@]}" "$command" ;;
        --github)
            printf 'manifest=%s\narguments=%s\ncommand=%s\n' \
                "$path" "${arguments[*]}" "$command" >> "${GITHUB_OUTPUT:?}"
            ;;
        *) echo "Invalid dependency check mode: $mode" >&2; return 1 ;;
    esac
}

# The planner validates package names. Keep the arguments separate here too.
check_packages() {
    local action=$1 workspace=$2 package
    local -a packages
    case "$workspace" in
        true)
            if [[ $action == lint ]]; then
                cargo clippy --locked --workspace --all-targets -- -D warnings
            else
                workspace_test
                workspace_build
            fi
            ;;
        false)
            read -ra packages <<< "${3:?missing package selection}"
            (( ${#packages[@]} > 0 )) || return 1
            for package in "${packages[@]}"; do
                if [[ $action == lint ]]; then
                    cargo clippy --locked -p "$package" --all-targets -- -D warnings
                else
                    cargo test --locked --release -p "$package"
                fi
            done
            ;;
        *) echo "Invalid workspace selection: $workspace" >&2; return 1 ;;
    esac
}

# The native and static executables use the same two input modes. Hosted
# runners can additionally retain evidence for each mode.
run_corpus() {
    local binary=target/release/fastmash version='' evidence='' logs=false mode
    if (( $# )); then
        binary=${1:?missing corpus executable}
        shift
    fi
    while (( $# )); do
        case "$1" in
            --version) version=${2:?missing version}; shift 2 ;;
            --evidence-prefix) evidence=${2:?missing evidence prefix}; shift 2 ;;
            --logs) logs=true; shift ;;
            *) echo "Unknown corpus option: $1" >&2; return 1 ;;
        esac
    done
    if [[ $logs == true && -z $evidence ]]; then
        echo 'Corpus logs require an evidence prefix' >&2
        return 1
    fi
    if [[ -z $version ]]; then
        version=$(cargo pkgid --locked -p fastmash)
        version=${version##*@}
    fi
    for mode in pipe file; do
        set -- --binary "$binary" --expected-version "$version"
        if [[ $mode == file ]]; then set -- "$@" --stdin-file; fi
        if [[ -n $evidence ]]; then
            set -- "$@" --keep-going --evidence-dir "$evidence$mode"
        fi
        if [[ $logs == true ]]; then
            target/release/fastmash-corpus "$@" 2>&1 | tee "$evidence$mode.log"
        else
            target/release/fastmash-corpus "$@"
        fi
    done
}

case "${1:?missing check command}" in
    plan|selector|browser)
        tmp=$(mktemp -d)
        trap 'rm -rf "$tmp"' EXIT
        ;;
esac
case "$1" in
    plan)
        rustc --edition 2024 scripts/check.rs -o "$tmp/select"
        "$tmp/select" "${@:2}"
        ;;
    selector)
        bash -n scripts/check.sh
        bash -n scripts/check-commands.sh
        rustfmt --edition 2024 --check scripts/check.rs
        rustc --edition 2024 --test scripts/check.rs -o "$tmp/test"
        "$tmp/test"
        ;;
    workflow)
        for script in .github/scripts/*.sh; do bash -n "$script"; done
        bash .github/scripts/test-ci-scope.sh
        ;;
    tooling|packages-repository)
        for script in release/{prepare-linux,build,train-pgo,check-crate-packages,publish-crates,changelog}.sh; do
            bash -n "$script"
        done
        tools_fmt
        if [[ $1 == packages-repository ]]; then
            shellcheck release/package-repository.sh release/publish-package-repository.sh \
                release/package-publication-fixtures.sh release/test-package-publication.sh \
                release/test-package-repository.sh release/check-installed.sh \
                packaging/conda-forge/build.sh packaging/conda-forge/run_test.sh \
                release/macos-archive.sh packaging/fedora/prepare-sources.sh
            tools_lint --all-targets
            tools_test
        else
            tests=(--test pgo_training --test release_delivery --test ci_workflow)
            tools_lint --bin fastmash-pgo-train "${tests[@]}"
            tools_test "${tests[@]}"
        fi
        ;;
    verification)
        cargo build --locked --manifest-path "$manifest" --target-dir target --bins
        ;;
    launchers)
        cargo build --release -p fastmash -p fastmash-corpus-driver --bins --locked --target-dir target
        ;;
    package-lint)
        tools_fmt
        tools_lint --all-targets
        ;;
    package-test) tools_test "${@:2}" ;;
    format) cargo fmt --all --check ;;
    lint|test) check_packages "$@" ;;
    workspace-test) workspace_test "${@:2}" ;;
    workspace-build) workspace_build "${@:2}" ;;
    corpus) run_corpus "${@:2}" ;;
    licenses)
        cmp LICENSE-MIT crates/cli/LICENSE-MIT
        cmp LICENSE-APACHE crates/cli/LICENSE-APACHE
        check_dependencies ./Cargo.toml "${2:-local}"
        ;;
    locale)
        cargo fmt --manifest-path "$icu" --check
        cargo clippy --manifest-path "$icu" --target-dir target --all-targets --locked -- -D warnings
        cargo test --manifest-path "$icu" --target-dir target --locked
        check_dependencies "$icu" "${2:-local}"
        ;;
    website)
        python3 -B -m unittest discover -s scripts -p 'test_check_public_references.py'
        python3 -B scripts/check_public_references.py
        cargo test --locked -p fastmash --test documentation
        PYTHONDONTWRITEBYTECODE=1 bash scripts/build_site.sh "${2:-local}"
        ;;
    install-docs)
        cargo test --locked -p fastmash --test archive_installation documented_archive_method_installs_and_updates_the_extracted_executable -- --exact
        ;;
    links|link-args)
        args=(--offline --no-progress --fallback-extensions html --index-files index.html --root-dir "$PWD/docs/book" docs/book)
        if [[ $1 == links ]]; then lychee "${args[@]}"; else printf '%s\n' "${args[*]}"; fi
        ;;
    browser)
        npm run test:landing
        npm run test:docs
        python3 -B scripts/benchmark_chart.py svg docs/src/benchmarks/core-jobs.tsv "$tmp/core-jobs.svg"
        WRANGLER_SEND_METRICS=false npx wrangler deploy --dry-run --outdir "$tmp/website-dry-run"
        TMPDIR="$tmp" node scripts/demo/record.mjs --preview --og
        ;;
    *) echo "Unknown check command: $1" >&2; exit 1 ;;
esac

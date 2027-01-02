#!/usr/bin/env bash
# Exercise dependency ownership, shared options and source/workflow changes.
set -euo pipefail
scope=$(realpath "$(dirname "$0")/ci-scope.sh")
runner=$(realpath "$(dirname "$0")/../../scripts/check-commands.sh")
fixture=$(mktemp -d)
trap 'rm -r "$fixture"' EXIT
cd "$fixture"
git init -q
git config user.email fixture@example.invalid
git config user.name fixture
mkdir -p crates/app/src crates/helper/src .github/workflows release/publication-test-server/tests scripts/demo site packaging/homebrew
printf '[workspace]\nmembers = ["crates/app", "crates/helper", "crates/driver"]\n' > Cargo.toml
printf '[package]\nname = "fastmash"\nversion = "1.0.0"\n[dependencies]\ncommon = "1"\n' > crates/app/Cargo.toml
printf '[package]\nname = "helper"\nversion = "1.0.0"\n[dependencies]\ncommon = "1"\ndevlib = "1"\n' > crates/helper/Cargo.toml
touch crates/app/src/lib.rs crates/helper/src/lib.rs .github/workflows/ci.yml release/publication-test-server/tests/release_delivery.rs scripts/build_site.py
touch packaging/homebrew/fastmash.rb release/publication-test-server/Cargo.toml
touch .github/workflows/homebrew.yml .github/workflows/macos.yml
touch crates/helper/README.md
printf 'original\n' > crates/helper/src/moved.rs
printf 'FROM ubuntu:old\n' > release/Containerfile
touch release-plz.toml renovate.json release/changelog.sh .github/workflows/release-plz.yml
cat > Cargo.lock <<'LOCK'
version = 4
[[package]]
name = "fastmash"
version = "1.0.0"
dependencies = ["common"]
[[package]]
name = "helper"
version = "1.0.0"
dependencies = ["common", "devlib"]
[[package]]
name = "common"
version = "1.0.0"
[[package]]
name = "devlib"
version = "1.0.0"
LOCK
website_paths=(
  .github/ISSUE_TEMPLATE/bug_report.yml .github/ISSUE_TEMPLATE/config.yml
  ARCHITECTURE.md GLOSSARY.md TESTING.md
  docs/book.toml docs/descriptions.json docs/theme/head.hbs docs/theme/fastmash.css
  docs/theme/navigation.js docs/theme/footer.js docs/theme/favicon.svg
  site/index.html site/landing.js site/landing.css site/landing-noscript.css
  site/demo.gif site/demo.mp4 site/demo.webm site/demo-poster.png site/og.png
  site/_headers site/release-version.txt site/diagrams/dark.json site/diagrams/rendered/example.svg
  scripts/demo/demo.html scripts/demo/record.mjs scripts/demo/og.html
  scripts/build_site.sh scripts/build_site.py scripts/test_build_site.py
  scripts/check_public_references.py scripts/test_check_public_references.py
  scripts/benchmark_chart.py scripts/test_landing_page.mjs scripts/test_docs.mjs
  package.json package-lock.json wrangler.jsonc
)
for path in "${website_paths[@]}"; do
  mkdir -p "$(dirname "$path")"
  touch "$path"
done
touch scripts/application-tool.sh install.sh
printf '# repository fixture\n' > release/package-repository.sh
# Exercise the real local runner and planner without recursively running checks.
# Keep traces outside the classifier's input, including untracked files.
mkdir -p .github/scripts crates/driver/src
cp "$scope" .github/scripts/
cp "$(dirname "$runner")/check.sh" scripts/
rustc --edition 2024 "$(dirname "$runner")/check.rs" -o .git/select
cat > scripts/check-commands.sh <<'TRACE'
set -eu
if [[ $1 == plan ]]; then shift; exec .git/select "$@"; fi
printf '%s' "$1" >> .git/calls
shift
for arg in "$@"; do printf '<%s>' "$arg" >> .git/calls; done
printf '\n' >> .git/calls
TRACE
printf '[package]\nname = "fastmash-corpus-driver"\nversion = "1.0.0"\n' > crates/driver/Cargo.toml
git add .
git commit -qm fixture
base=$(git rev-parse HEAD)
expect() {
  local output
  output=$(bash "$scope" "$base" --github)
  for line in "$@"; do
    if ! grep -Fxq "$line" <<< "$output"; then
      printf 'Expected %s, got:\n%s\n' "$line" "$output" >&2
      exit 1
    fi
  done
  git restore --source="$base" --staged --worktree .
}

change() {
  mkdir -p "$(dirname "$1")"
  printf 'changed\n' >> "$1"
  git add -- "$1"
}

# The local selector includes new files without staging them. Once staged,
# the exact same paths must produce the same flags in the PR classifier.
local_parity() {
  local index local_scope ci_scope
  index=$(git write-tree)
  for path in "$@"; do
    mkdir -p "$(dirname "$path")"
    printf 'new\n' > "$path"
  done
  local_scope=$(bash "$scope" "$base" --local)
  : > .git/calls
  CHECK_BASE="$base" bash scripts/check.sh > .git/local-plan
  [[ $(git write-tree) == "$index" ]]
  git add -- "$@"
  ci_scope=$(bash "$scope" "$base" --github)
  diff -u <(printf '%s\n' "$ci_scope") <(printf '%s\n' "$local_scope")
  # Compare dispatch (including argument boundaries and duplicates) with the
  # public PR plan. Selector always runs locally. The repository suite covers
  # tooling, and workspace commands ignore the affected package list.
  local plan
  plan=$(PRIVATE=false GITHUB_EVENT_NAME=pull_request .git/select --github <<< "$ci_scope")
  jq -r '
    .jobs as $j | .steps as $s |
    (if $s.application then "<true><>" else "<false><\(.packages)>" end) as $args |
    "selector",
    (if $j["packages-repository"] then "packages-repository" elif $s.tooling then "tooling" else empty end),
    (if $s.verification then "verification" else empty end),
    (if $s.launchers then "launchers" else empty end),
    (if $j.check and $j.test then "format", "lint"+$args else empty end),
    (if $j.test then "test"+$args else empty end),
    (if $s.corpus then "corpus" else empty end),
    (if $j.licenses then "licenses" else empty end),
    (if $j.locale then "locale" else empty end),
    (if $j.documentation then "website", "links" else empty end),
    (if $s.install_docs then "install-docs" else empty end),
    (if $s.browser then "browser" else empty end)
  ' <<< "${plan#plan=}" > .git/expected
  diff -u .git/expected .git/calls
  git restore --source="$base" --staged --worktree .
}
local_parity crates/helper/src/new.rs
local_parity crates/helper/new.md
local_parity release/windows-install.ps1 docs/src/install.md crates/app/src/new.rs
local_parity .github/workflows/docs.yml packaging/homebrew/new.rb
local_parity tools/icu-exemplars/src/main.rs deny.toml
local_parity crates/driver/src/new.rs crates/helper/src/new.rs
local_parity release/macos-archive.sh scripts/test_docs.mjs
local_parity crates/app/src/new.rs
local_parity crates/cli/src/profiling.rs crates/helper/src/new.rs

for path in crates/cli/{src,tests}/profiling.rs crates/cli/examples/profile-jobs.rs; do
  change "$path"
  expect capture=true
done
change crates/app/src/lib.rs
expect application=true capture=false
printf '  helpers:\n    uses: taiki-e/install-action@updated\n' > .github/workflows/ci.yml
expect capture=false
printf '  profiling:\n    runs-on: ubuntu-latest\n' > .github/workflows/ci.yml
expect capture=true
printf '\n[workspace.package]\nversion = "1.1.0"\n' >> Cargo.toml
expect capture=false
printf '\n[profile.release]\nlto = true\n[profile.profiling]\ndebug = true\n' >> Cargo.toml
expect capture=true
mkdir -p crates/cli/src
printf '#[cfg(feature = "hotpath")]\n' > crates/cli/src/main.rs
git add crates/cli/src/main.rs
expect capture=true
git mv .github/workflows/ci.yml .github/workflows/other.yml
expect capture=true

# Check both inclusion and exclusion for changes with a single owner.
change crates/helper/README.md
expect application=false packages= browser=false
change docs/src/install.md
expect application=false packages= install_docs=true browser=true
git mv crates/helper/src/moved.rs site/moved.md
expect application=false packages=helper browser=true
change release/windows-archive.ps1
expect application=false configuration=true windows_inputs=true macos_inputs=false linux_inputs=false
change release/macos-archive.sh
expect application=false macos_inputs=true windows_inputs=false linux_inputs=false packages_repository=true
for path in release/build.sh release/train-pgo.sh release/package.sh .github/workflows/linux-release.yml; do
  change "$path"
  expect application=false linux_inputs=true windows_inputs=false macos_inputs=false
done
change release/check-installed.sh
expect linux_inputs=true macos_inputs=true windows_inputs=false binstall=true packages_repository=true
change .github/workflows/windows-install.yml
change .github/workflows/macos.yml
expect windows_inputs=true macos_inputs=true linux_inputs=false
change release/publication-test-server/tests/ci_workflow.rs
expect configuration=true packages_repository=true windows_inputs=false linux_inputs=false macos_inputs=false
change release/publication-test-server/src/bin/fastmash-check-archive.rs
expect windows_inputs=true macos_inputs=true linux_inputs=false
change release/publication-test-server/src/bin/fastmash-check-package-bytes.rs
expect windows_inputs=false macos_inputs=true linux_inputs=true
change release/publication-test-server/src/bin/fastmash-installed-platform-fixture.rs
expect windows_inputs=false macos_inputs=false linux_inputs=true
change packaging/homebrew/README.md
expect homebrew=false application=false
change packaging/fedora/fastmash.spec
expect packages_repository=true application=false
change deny.toml
expect application=false license_inputs=true locale=true
change data/locales/collation-candidates.json
expect application=false packages=fastmash-locale-tools locale=true
change .github/actions/cargo-download-cache/action.yml
expect application=true linux_inputs=true windows_inputs=true macos_inputs=true locale=true binstall=true packages_repository=true
change scripts/check.rs
expect configuration=true application=false windows_inputs=false linux_inputs=false macos_inputs=false
change scripts/check-commands.sh
expect configuration=true application=true browser=true install_docs=true linux_inputs=true \
  macos_inputs=true packages_repository=true locale=true binstall=true homebrew=false

# Any development-only dependency, not a list of Unicode package names.
sed -i '/name = "devlib"/{n;s/1.0.0/2.0.0/;}' Cargo.lock
expect application=false packages=helper
printf '// helper change\n' > crates/helper/src/lib.rs
expect application=false packages=helper
sed -i '/name = "common"/{n;s/1.0.0/2.0.0/;}' Cargo.lock
expect application=true
sed -i 's/common = "1"/common = { version = "1", features = ["extra"] }/' crates/helper/Cargo.toml
expect application=true
printf '// application change\n' > crates/app/src/lib.rs
expect application=true
printf '# workflow change\n' > .github/workflows/ci.yml
expect application=false configuration=true packages=
printf '# installer workflow change\n' > .github/workflows/homebrew.yml
expect application=false configuration=false packages=
printf '# installer workflow change\n' > .github/workflows/homebrew.yml
printf '// application change\n' > crates/app/src/lib.rs
expect application=true configuration=false packages=fastmash
printf '# installer workflow change\n' > .github/workflows/homebrew.yml
printf '# archive builder change\n' > .github/workflows/macos.yml
expect application=false configuration=true packages=
printf 'FROM ubuntu:new\n' > release/Containerfile
expect application=false configuration=true packages= linux_inputs=true
printf '// release tooling change\n' > release/publication-test-server/tests/release_delivery.rs
expect application=false configuration=true packages=
printf '# release configuration change\n' > release-plz.toml
expect application=false configuration=true packages=
printf '# changelog formatter change\n' > release/changelog.sh
expect application=false configuration=true packages=
printf '{}\n' > renovate.json
expect application=false configuration=true packages= windows_inputs=false linux_inputs=false macos_inputs=false
printf '# release workflow change\n' > .github/workflows/release-plz.yml
expect application=false configuration=true packages=
printf '# package signing change\n' > release/package-repository.sh
expect application=false configuration=true packages=
printf '# release-file installation recipe\n' > packaging/homebrew/fastmash.rb
expect application=false configuration=false packages=
printf '# independent tool manifest change\n' > release/publication-test-server/Cargo.toml
expect application=false configuration=true packages=
printf '# website change\n' > scripts/build_site.py
expect application=false configuration=false packages=
printf '# release configuration change\n' > release-plz.toml
printf '// application change\n' > crates/app/src/lib.rs
expect application=true configuration=true packages=fastmash
# Website inputs share one route, without suppressing mixed application or workflow edits.
for path in "${website_paths[@]}"; do
  printf 'website change\n' > "$path"
  expect application=false configuration=false packages=
done
printf 'website change\n' > scripts/test_docs.mjs
printf '// application change\n' > crates/app/src/lib.rs
expect application=true configuration=false packages=fastmash
printf 'website change\n' > site/diagrams/dark.json
printf '# workflow change\n' > .github/workflows/ci.yml
expect application=false configuration=true packages=
# Shared installation behavior and unrelated scripts still select application checks.
printf 'website change\n' > site/index.html
printf '# installer change\n' > install.sh
expect application=true configuration=false packages=
printf '# application tool change\n' > scripts/application-tool.sh
expect application=true configuration=false packages=
printf '# documentation\n' > README.md
expect application=false packages=
rm README.md
bash "$scope" | grep -Fxq application=true

# CLI test dependencies do not enter the shipping dependency closure.
printf '\n[dev-dependencies]\ndevlib = "1"\n' >> crates/app/Cargo.toml
sed -i '0,/dependencies = \["common"\]/s//dependencies = ["common", "devlib"]/' Cargo.lock
git add .
git commit -qm 'CLI test dependency'
base=$(git rev-parse HEAD)
sed -i '/name = "devlib"/{n;s/1.0.0/2.0.0/;}' Cargo.lock
sed -i 's/devlib = "1"/devlib = "2"/' crates/app/Cargo.toml
expect application=false 'packages=fastmash helper'

# Same package name, different resolved versions: only the helper uses v1.
sed -i 's/\["common", "devlib"\]/["common 2.0.0", "devlib"]/' Cargo.lock
# Keep the helper on v1 while the CLI uses v2.
sed -i '/name = "helper"/{n;n;s/common 2.0.0/common 1.0.0/;}' Cargo.lock
printf '\n[[package]]\nname = "common"\nversion = "2.0.0"\n' >> Cargo.lock
sed -i 's/common = "1"/legacy = { package = "common", version = "1" }/' crates/helper/Cargo.toml
git add .
git commit -qm 'Different resolved versions'
base=$(git rev-parse HEAD)
sed -i '/name = "common"/{n;s/1.0.0/1.1.0/;}' Cargo.lock
sed -i 's/common 1.0.0/common 1.1.0/' Cargo.lock
sed -i 's/version = "1"/version = "1.1"/' crates/helper/Cargo.toml
expect application=false packages=helper
printf '\n[features]\nprivate = ["devlib/extra"]\n' >> crates/helper/Cargo.toml
expect application=false packages=helper
printf 'CI scope cases passed\n'

# The release caller must check the supplied binary and tag, preserve both
# transports and propagate driver errors even when saving the macOS logs.
cp "$runner" scripts/check-commands.sh
mkdir -p target/release captures
cat > target/release/fastmash-corpus <<'DRIVER'
#!/usr/bin/env bash
printf '<%s>\n' "$@"
exit "${DRIVER_STATUS:-0}"
DRIVER
chmod +x target/release/fastmash-corpus
corpus=(bash scripts/check-commands.sh corpus 'installed binary' --version 1.2.3 --evidence-prefix captures/corpus- --logs)
"${corpus[@]}" >/dev/null
for mode in pipe file; do
  args=(--binary 'installed binary' --expected-version 1.2.3)
  if [[ $mode == file ]]; then args+=(--stdin-file); fi
  args+=(--keep-going --evidence-dir "captures/corpus-$mode")
  diff -u <(printf '<%s>\n' "${args[@]}") "captures/corpus-$mode.log"
done
if DRIVER_STATUS=17 "${corpus[@]}" >/dev/null; then exit 1; else [[ $? == 17 ]]; fi
if bash scripts/check-commands.sh corpus '' --version 1.2.3 >/dev/null 2>&1; then exit 1; fi
printf 'Corpus command cases passed\n'

# Hosted actions take strings from step outputs. Compare them with what
# reaches the local executables, including both dependency manifests.
(
  cargo() {
    if [[ $1 == deny ]]; then printf '<%s>\n' "$@"; fi
  }
  lychee() { printf '<%s>\n' "$@"; }
  export -f cargo lychee
  touch LICENSE-{MIT,APACHE}
  mkdir -p crates/cli
  cp LICENSE-{MIT,APACHE} crates/cli/
  for check in licenses locale; do
    : > .git/outputs
    GITHUB_OUTPUT=.git/outputs bash scripts/check-commands.sh "$check" --github
    manifest=$(sed -n 's/^manifest=//p' .git/outputs)
    command=$(sed -n 's/^command=//p' .git/outputs)
    read -ra args < <(sed -n 's/^arguments=//p' .git/outputs)
    printf '<%s>\n' deny --manifest-path "${manifest:?}" "${args[@]}" "${command:?}" > .git/expected
    bash scripts/check-commands.sh "$check" > .git/actual
    diff -u .git/expected .git/actual
  done
  bash scripts/check-commands.sh link-args > .git/outputs
  read -ra args < .git/outputs
  (( ${#args[@]} > 0 ))
  printf '<%s>\n' "${args[@]}" > .git/expected
  bash scripts/check-commands.sh links > .git/actual
  diff -u .git/expected .git/actual
)
printf 'Hosted action arguments match local commands\n'

#!/usr/bin/env bash
# Compare affected workspace packages and their locked dependencies, without a build.
set -euo pipefail
python3 - "${1:-}" "${2:-}" <<'PY'

import pathlib
import subprocess
import sys
import tomllib

base = sys.argv[1]

def read(ref, path):
    if ref:
        result = subprocess.run(["git", "show", f"{ref}:{path}"], capture_output=True)
        return tomllib.loads(result.stdout.decode()) if result.returncode == 0 else {}
    file = pathlib.Path(path)
    return tomllib.loads(file.read_text()) if file.exists() else {}

def workspace(ref):
    return {
        f"{member}/Cargo.toml": read(ref, f"{member}/Cargo.toml")
        for member in read(ref, "Cargo.toml").get("workspace", {}).get("members", [])
    }

def dependency_options(document, kinds):
    tables = [("", document), *document.get("target", {}).items()]
    return {(target, kind, alias): spec for target, table in tables
            for kind in kinds for alias, spec in table.get(kind, {}).items()}

def canonical(alias, spec):
    return spec.get("package", alias) if isinstance(spec, dict) else alias

def resolve(packages, dependency):
    parts = dependency.split()
    return [p for p in packages if p["name"] == parts[0]
            and (len(parts) == 1 or p["version"] == parts[1])]

def closure(lock, name, production=None):
    packages = lock.get("package", [])
    pending = [p for p in packages if p["name"] == name]
    found = {}
    while pending:
        package = pending.pop()
        key = (package["name"], package["version"], package.get("source", ""))
        if key in found:
            continue
        dependencies = package.get("dependencies", [])
        if production is not None and package["name"] in production:
            options = dependency_options(production[package["name"]], ("dependencies", "build-dependencies"))
            names = {canonical(alias, spec) for (_, _, alias), spec in options.items()}
            dependencies = [d for d in dependencies if d.split()[0] in names]
            package = {**package, "dependencies": dependencies}
        found[key] = package
        for dependency in dependencies:
            pending.extend(resolve(packages, dependency))
    return found

paths = set()
application = not base
configuration = False
affected = set()
if base:
    diff = subprocess.check_output(["git", "diff", "--no-renames", "--name-only", "-z", base, "--"])
    if sys.argv[2] == "--local":
        diff += subprocess.check_output(["git", "ls-files", "--others", "--exclude-standard", "-z"])
    paths = set(diff.decode().split("\0")) - {""}
    before, after = workspace(base), workspace("")
    old_lock, new_lock = read(base, "Cargo.lock"), read("", "Cargo.lock")
    old_production = {m["package"]["name"]: m for m in before.values() if "package" in m}
    new_production = {m["package"]["name"]: m for m in after.values() if "package" in m}
    old_runtime = closure(old_lock, "fastmash", old_production)
    new_runtime = closure(new_lock, "fastmash", new_production)
    runtime = old_runtime | new_runtime
    runtime_names = {key[0] for key in runtime}
    application = old_runtime != new_runtime
    for manifest in before.keys() | after.keys():
        old, new = before.get(manifest, {}), after.get(manifest, {})
        if not new:
            application = True
            continue
        name = new["package"]["name"]
        directory = str(pathlib.PurePosixPath(manifest).parent) + "/"
        changed = any(path.startswith(directory) and not path.endswith(".md") for path in paths)
        changed |= closure(old_lock, name) != closure(new_lock, name)
        if changed:
            affected.add(name)
            application |= name in runtime_names and any(
                p.startswith(directory) and p != manifest and not p.endswith(".md") for p in paths)
        if manifest in paths and name in runtime_names:
            def production_manifest(document):
                return {**document, "dev-dependencies": {}, "target": {
                    target: {**table, "dev-dependencies": {}}
                    for target, table in document.get("target", {}).items()}}
            application |= production_manifest(old) != production_manifest(new)
        if manifest in paths and name not in runtime_names:
            # Features and shared dependency options can change without a lock delta.
            def shared_names(lock, runtime):
                packages = lock.get("package", [])
                return {p["name"] for root in packages if root["name"] == name
                        for dependency in root.get("dependencies", [])
                        for p in resolve(packages, dependency)
                        if (p["name"], p["version"], p.get("source", "")) in runtime}
            shared = shared_names(old_lock, old_runtime) | shared_names(new_lock, new_runtime)
            def shared_options(document):
                return {key: spec for key, spec in dependency_options(document, ("dependencies", "dev-dependencies", "build-dependencies")).items()
                        if canonical(key[2], spec) in shared}
            application |= shared_options(old) != shared_options(new)
            # A local feature matters to the application only if it enables a shared dependency.
            def shared_features(document):
                return {feature: [value for value in values if value.split("/")[0].removesuffix("?").removeprefix("dep:") in {
                    key[2] for key in shared_options(document)}]
                        for feature, values in document.get("features", {}).items()}
            application |= {k: v for k, v in shared_features(old).items() if v} != {
                k: v for k, v in shared_features(new).items() if v}

# Use the same base and both sides of renames for package and workflow inputs.
# Keep the platform routes independent, including for mixed changes.
website = {
    "ARCHITECTURE.md", "GLOSSARY.md", "TESTING.md",
    "scripts/build_site.sh", "scripts/build_site.py", "scripts/test_build_site.py",
    "scripts/check_public_references.py", "scripts/test_check_public_references.py",
    "scripts/benchmark_chart.py", "scripts/test_landing_page.mjs", "scripts/test_docs.mjs",
    "package.json", "package-lock.json", "wrangler.jsonc",
}
server = "release/publication-test-server/"
cache = ".github/actions/cargo-download-cache/action.yml"
inputs = {p for p in paths if not p.endswith(".md")}
# The shared runner supplies the workspace commands and the specialist suites.
commands = "scripts/check-commands.sh" in inputs
application |= commands
configuration |= commands
def matches(*names, prefixes=()):
    return bool(inputs.intersection(names)) or any(p.startswith(prefixes) for p in inputs)

shared = commands or matches(".github/workflows/release.yml", cache, server + "Cargo.toml",
                 server + "Cargo.lock", server + "src/lib.rs", server + "src/bytes.rs")
archive = matches(server + "src/bin/fastmash-check-archive.rs")
installed = matches("release/check-installed.sh", server + "src/installed.rs", server + "src/receipt.rs",
                    server + "src/bin/fastmash-check-installed.rs")
linux = shared or installed or matches(
    ".github/workflows/linux-release.yml", "release/Containerfile", "release/prepare-linux.sh",
    "release/build.sh", "release/train-pgo.sh", "release/package.sh",
    server + "src/bin/fastmash-pgo-train.rs", server + "src/bin/fastmash-check-package-bytes.rs",
    server + "src/bin/fastmash-test-package-installation.rs", server + "src/packages.rs",
    server + "src/notices.rs", server + "src/bin/fastmash-installed-platform-fixture.rs")
macos = shared or archive or installed or matches(
    "release/macos-archive.sh", "packaging/linux-source-test.rs", "packaging/conda-forge/run_test.rs",
    server + "src/bin/fastmash-check-package-bytes.rs",
    server + "tests/archive.rs", server + "tests/package_bytes.rs", server + "tests/source_package.rs",
    prefixes=(".github/workflows/macos", server + "tests/support/"))
windows = shared or archive or matches(
    server + "src/windows_archive.rs",
    prefixes=(".github/workflows/windows", ".github/scripts/windows-", "release/windows-"))
repository = commands or matches(cache,
    "release/package-repository.sh", "release/macos-archive.sh", "packaging/linux-source-test.rs",
    "release/publish-package-repository.sh", "release/package-publication-fixtures.sh",
    "release/test-package-publication.sh", "release/test-package-repository.sh",
    "release/check-installed.sh", "crates/cli/tests/release_installation.rs",
    prefixes=(".github/workflows/package-repository", "packaging/fedora/", server, "packaging/conda-forge/"))
browser = commands or bool(paths & (website | {".github/workflows/ci.yml", ".github/workflows/docs.yml"})) or any(
    p.startswith(("docs/", "site/", "scripts/demo/")) for p in paths)

for path in inputs:
    if path in {"Cargo.lock", "deny.toml"} or path in website or path.startswith((
        "docs/", "site/", "scripts/demo/", ".github/ISSUE_TEMPLATE/", "tools/icu-exemplars/",
        "packaging/homebrew/", "packaging/conda-forge/", "packaging/fedora/",
    )) or path in {".github/workflows/homebrew.yml", ".github/FUNDING.yml", "packaging/linux-source-test.rs"}:
        continue
    if path.startswith((".github/workflows/", ".github/scripts/", "release/")) or path in {
        "release-plz.toml", "renovate.json", ".github/dependency-pins.json", "scripts/check.rs", "scripts/check.sh",
    }:
        configuration = True
    elif path.startswith("data/locales/"):
        affected.add("fastmash-locale-tools")
    elif not any(path.startswith(str(pathlib.PurePosixPath(m).parent) + "/") for m in after):
        application = True

print(f"application={str(bool(application)).lower()}")
print(f"configuration={str(configuration).lower()}")
print("packages=" + " ".join(sorted(affected - {""})))
if sys.argv[2] in {"--github", "--local"}:
    for key, selected in {
        "linux_inputs": linux, "macos_inputs": macos, "windows_inputs": windows,
        "browser": browser, "packages_repository": repository, "license_inputs": "deny.toml" in paths,
        "install_docs": commands or "docs/src/install.md" in paths,
        "homebrew": matches(".github/workflows/homebrew.yml", prefixes=("packaging/homebrew/",)),
        "locale": commands or matches(".github/workflows/locale-reference.yml", "data/locales/collation-candidates.json",
                          "deny.toml", cache, prefixes=("tools/icu-exemplars/",)),
        "binstall": commands or installed or matches(cache, ".github/workflows/cargo-binstall.yml"),
    }.items():
        print(f"{key}={str(selected).lower()}")
PY

if [[ ${2:-} == --github || ${2:-} == --local ]]; then
    # Keep feature checks on application changes. Run the profilers themselves
    # when their entry points, build settings or workflow change.
    inputs=(crates/cli/{src,tests}/profiling.rs crates/cli/examples/profile-jobs.rs)
    capture=true
    if [[ -n ${1:-} ]]; then
        changed=$(git diff --no-renames --name-only "$1" -- "${inputs[@]}")
        changed+=$(git diff --no-renames --name-only -G 'hotpath|profiling|profile-jobs' "$1" -- crates/cli/src crates/cli/Cargo.toml)
        # Ignore unrelated action pins and package versions in shared files.
        compare_settings() {
            local before after
            if [[ ! -f $2 ]] || ! git cat-file -e "$1:$2"; then
                changed+=$2
                return
            fi
            before=$(git show "$1:$2" | sed -nE "$3")
            after=$(sed -nE "$3" "$2")
            if [[ $before != "$after" ]]; then changed+=$2; fi
        }
        compare_settings "$1" .github/workflows/ci.yml '/^  profiling:$/,/^  [^ ]/p'
        compare_settings "$1" Cargo.toml '/^\[profile\.release\]/,/^\[/p'
        compare_settings "$1" Cargo.toml '/^\[profile\.profiling\]/,/^\[/p'
        if [[ $2 == --local ]]; then
            changed+=$(git ls-files --others --exclude-standard -- "${inputs[@]}")
            changed+=$(git ls-files --others --exclude-standard -z -- crates/cli/src |
                while IFS= read -r -d '' path; do
                    grep -lE 'hotpath|profiling' -- "$path" || [[ $? == 1 ]]
                done)
        fi
        if [[ -z $changed ]]; then capture=false; fi
    fi
    printf 'capture=%s\n' "$capture"
fi

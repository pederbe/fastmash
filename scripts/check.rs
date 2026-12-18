#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::process::Command;

fn main() {
    let reference = std::env::var("CHECK_BASE").unwrap_or_else(|_| "origin/main".into());
    let base = Command::new("git")
        .args(["merge-base", "HEAD", &reference])
        .output()
        .unwrap();
    let sha = if base.status.success() {
        String::from_utf8(base.stdout).unwrap()
    } else {
        eprintln!("No merge base with {reference}, selecting all checks");
        String::new()
    };
    let scope = Command::new("bash")
        .args([".github/scripts/ci-scope.sh", sha.trim(), "--local"])
        .output()
        .unwrap();
    assert!(
        scope.status.success(),
        "{}",
        String::from_utf8_lossy(&scope.stderr)
    );
    for check in plan(&String::from_utf8(scope.stdout).unwrap(), sha.is_empty()) {
        println!("{check}");
    }
}

// Paths and dependency ownership belong to ci-scope.sh. Translate its outputs
// into Linux commands, and identify the remaining work for hosted runners.
fn plan(scope: &str, all: bool) -> Vec<String> {
    let mut fields: BTreeMap<_, _> = scope
        .lines()
        .map(|line| line.split_once('=').unwrap())
        .collect();
    let packages: Vec<_> = fields
        .remove("packages")
        .unwrap()
        .split_whitespace()
        .collect();
    let mut flag = |name| match fields.remove(name) {
        Some("true") => true,
        Some("false") => all,
        value => panic!("Invalid CI flag {name}: {value:?}"),
    };
    let app = flag("application");
    let config = flag("configuration");
    let repository = flag("packages_repository");
    let cli = packages.contains(&"fastmash");
    let driver = packages.contains(&"fastmash-corpus-driver");
    let notices = packages.contains(&"fastmash-license-notices");
    let native = app || cli || driver || notices;
    let mut checks = Vec::new();
    let mut select = |enabled, name: &str| {
        if enabled {
            checks.push(name.to_owned());
        }
    };
    select(config, "workflow");
    select((app || config) && !repository, "tooling");
    select(repository, "packages-repository");
    select(app, "application");
    if !app && !packages.is_empty() {
        select(true, &format!("packages {}", packages.join(" ")));
    }
    select(app || driver, "corpus");
    select(
        flag("license_inputs") || app || !packages.is_empty(),
        "licenses",
    );
    let locale = flag("locale");
    select(locale, "locale");
    select(true, "website");
    select(flag("install_docs"), "install-docs");
    select(flag("browser"), "browser");

    select(flag("linux_inputs") || notices, "CI release-linux");
    select(flag("macos_inputs") || native, "CI macOS");
    select(flag("windows_inputs") || native, "CI Windows");
    select(app || driver, "CI static-linux");
    select(app, "CI profiling");
    select(repository, "CI package-publication");
    select(locale, "CI ICU versions");
    select(flag("homebrew"), "CI homebrew");
    select(flag("binstall"), "CI binstall");
    assert!(fields.is_empty(), "Unknown CI selectors: {fields:?}");
    checks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(packages: &str, flags: &[&str]) -> String {
        // Start from the actual workflow output to catch new or renamed keys.
        let result = Command::new("bash")
            .args([".github/scripts/ci-scope.sh", "", "--github"])
            .output()
            .unwrap();
        assert!(result.status.success());
        String::from_utf8(result.stdout)
            .unwrap()
            .lines()
            .map(|line| {
                let (key, _) = line.split_once('=').unwrap();
                if key == "packages" {
                    format!("packages={packages}\n")
                } else {
                    format!("{key}={}\n", flags.contains(&key))
                }
            })
            .collect()
    }

    #[test]
    fn package_changes_keep_their_own_scope() {
        assert_eq!(
            plan(&scope("fastmash-locale-tools", &[]), false),
            ["packages fastmash-locale-tools", "licenses", "website"]
        );
        assert_eq!(
            plan(&scope("fastmash-corpus-driver", &[]), false),
            [
                "packages fastmash-corpus-driver",
                "corpus",
                "licenses",
                "website",
                "CI macOS",
                "CI Windows",
                "CI static-linux"
            ]
        );
        assert_eq!(
            plan(&scope("fastmash-license-notices", &[]), false),
            [
                "packages fastmash-license-notices",
                "licenses",
                "website",
                "CI release-linux",
                "CI macOS",
                "CI Windows"
            ]
        );
    }

    #[test]
    fn independent_checks_combine_without_a_workspace_fallback() {
        assert_eq!(
            plan(&scope("", &["homebrew"]), false),
            ["website", "CI homebrew"]
        );
        assert_eq!(
            plan(&scope("", &["license_inputs", "locale"]), false),
            ["licenses", "locale", "website", "CI ICU versions"]
        );
        assert_eq!(
            plan(
                &scope(
                    "",
                    &[
                        "configuration",
                        "packages_repository",
                        "browser",
                        "install_docs"
                    ]
                ),
                false
            ),
            [
                "workflow",
                "packages-repository",
                "website",
                "install-docs",
                "browser",
                "CI package-publication"
            ]
        );
        assert_eq!(
            plan(&scope("fastmash", &["application"]), false),
            [
                "tooling",
                "application",
                "corpus",
                "licenses",
                "website",
                "CI macOS",
                "CI Windows",
                "CI static-linux",
                "CI profiling"
            ]
        );
    }

    #[test]
    fn no_base_selects_all_local_suites() {
        let checks = plan(&scope("", &[]), true);
        for name in [
            "workflow",
            "packages-repository",
            "application",
            "corpus",
            "licenses",
            "locale",
            "website",
            "install-docs",
            "browser",
        ] {
            assert!(checks.iter().any(|check| check == name), "{name}");
        }
    }
}

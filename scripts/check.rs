#![forbid(unsafe_code)]

#[cfg(test)]
#[path = "../.github/scripts/check_parity.rs"]
mod check_parity;
#[path = "../.github/scripts/check_plan.rs"]
mod check_plan;
use std::process::Command;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--github") {
        let scope = std::io::read_to_string(std::io::stdin()).unwrap();
        let manual = std::env::var("GITHUB_EVENT_NAME").unwrap() == "workflow_dispatch";
        let private = std::env::var("PRIVATE").unwrap().parse().unwrap();
        println!(
            "plan={}",
            check_plan::select(&scope, manual, private).json()
        );
        return;
    }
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
    let check_plan::Plan {
        jobs,
        steps,
        packages,
    } = check_plan::select(scope, all, false);
    let mut checks = Vec::new();
    let mut select = |enabled, name: &str| {
        if enabled {
            checks.push(name.to_owned());
        }
    };
    // The full repository suite includes the focused tooling tests.
    select(steps["tooling"] && !jobs["packages-repository"], "tooling");
    select(jobs["packages-repository"], "packages-repository");
    select(steps["verification"], "verification");
    select(steps["launchers"], "launchers");
    select(steps["application"], "application");
    if jobs["test"] && !steps["application"] {
        select(true, &format!("packages {packages}"));
    }
    select(steps["corpus"], "corpus");
    select(jobs["licenses"], "licenses");
    select(jobs["locale"], "locale");
    select(jobs["documentation"], "website");
    select(steps["install_docs"], "install-docs");
    select(steps["browser"], "browser");
    select(jobs["release-linux"], "CI release-linux");
    select(jobs["native"], "CI macOS");
    select(jobs["windows-backend"], "CI Windows");
    select(steps["corpus"], "CI static-linux");
    select(jobs["profiling"], "CI profiling");
    select(steps["capture"], "CI profiling captures");
    select(jobs["packages-repository"], "CI package-publication");
    select(jobs["locale"], "CI ICU versions");
    select(jobs["homebrew"], "CI homebrew");
    select(jobs["binstall"], "CI binstall");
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
                "verification",
                "launchers",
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
            plan(&scope("", &["capture"]), false),
            ["website", "CI profiling", "CI profiling captures"]
        );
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
                "verification",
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
            "packages-repository",
            "application",
            "corpus",
            "licenses",
            "locale",
            "website",
            "install-docs",
            "browser",
            "CI profiling captures",
        ] {
            assert!(checks.iter().any(|check| check == name), "{name}");
        }
    }
}

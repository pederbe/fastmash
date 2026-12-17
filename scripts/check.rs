#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::process::Command;

fn output(command: &mut Command) -> String {
    let result = command.output().expect("start check selector");
    assert!(
        result.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).expect("UTF-8 paths")
}

fn main() {
    let reference = std::env::var("CHECK_BASE").unwrap_or_else(|_| "origin/main".into());
    let base = Command::new("git")
        .args(["merge-base", "HEAD", &reference])
        .output()
        .unwrap();
    let mut checks = BTreeSet::new();
    if base.status.success() {
        let sha = String::from_utf8(base.stdout).unwrap();
        let base = sha.trim();
        let tracked = output(Command::new("git").args([
            "diff",
            "--no-renames",
            "--name-only",
            "-z",
            base,
            "--",
        ]));
        let new =
            output(Command::new("git").args(["ls-files", "--others", "--exclude-standard", "-z"]));
        let scope = output(Command::new("bash").args([".github/scripts/ci-scope.sh", base]));
        for line in scope.lines() {
            match line {
                "configuration=true" => {
                    checks.insert("tooling");
                }
                "application=true" => {
                    checks.insert("application");
                }
                "application=false" | "configuration=false" | "packages=" => {}
                _ if line.starts_with("packages=") => {
                    checks.insert("application");
                }
                _ => panic!("Unknown CI scope: {line}"),
            }
        }
        for path in tracked.split_terminator('\0') {
            select(path, false, &mut checks);
        }
        for path in new.split_terminator('\0') {
            select(path, true, &mut checks);
        }
    } else {
        eprintln!("No merge base with {reference}, selecting all checks");
    }
    if checks.is_empty() {
        checks.extend(ALL);
    }
    for check in ALL.into_iter().filter(|check| checks.contains(check)) {
        println!("{check}");
    }
}

const ALL: [&str; 4] = ["application", "tooling", "website", "browser"];

fn select(path: &str, untracked: bool, checks: &mut BTreeSet<&'static str>) {
    if path.starts_with(".github/") {
        checks.insert("tooling");
    }
    if path.starts_with("docs/")
        || matches!(
            path,
            "ARCHITECTURE.md"
                | "GLOSSARY.md"
                | "TESTING.md"
                | ".github/workflows/ci.yml"
                | ".github/workflows/docs.yml"
        )
        || path.starts_with("site/")
        || path.starts_with("scripts/demo/")
        || matches!(
            path,
            "scripts/build_site.sh"
                | "scripts/build_site.py"
                | "scripts/test_build_site.py"
                | "scripts/check_public_references.py"
                | "scripts/test_check_public_references.py"
                | "scripts/benchmark_chart.py"
                | "scripts/test_landing_page.mjs"
                | "scripts/test_docs.mjs"
                | "package.json"
                | "package-lock.json"
                | "wrangler.jsonc"
        )
    {
        checks.extend(["browser", "website"]);
    } else if path.ends_with(".md") {
        checks.insert("website");
    } else if path.starts_with("release/")
        || path.starts_with("packaging/")
        || path.starts_with("scripts/check.")
    {
        checks.insert("tooling");
    } else if untracked && !path.starts_with(".github/") {
        checks.insert("application");
    }
}

#[test]
fn new_files_extend_the_tracked_scope() {
    let mut checks = BTreeSet::new();
    select("README.md", false, &mut checks);
    assert_eq!(checks, BTreeSet::from(["website"]));
    select("crates/cli/src/new.rs", true, &mut checks);
    select(".github/workflows/release.yml", false, &mut checks);
    assert_eq!(
        checks,
        BTreeSet::from(["application", "tooling", "website"])
    );
    select("docs/src/guide.md", true, &mut checks);
    assert!(checks.contains("browser"));
}

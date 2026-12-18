//! Keep every automatic PR check behind the required CI result.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

#[cfg(unix)]
#[path = "../../../.github/scripts/check_plan.rs"]
mod check_plan;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn workflow() -> String {
    fs::read_to_string(root().join(".github/workflows/ci.yml")).unwrap()
}

#[cfg(unix)]
#[test]
fn package_only_cli_tests_prepare_the_corpus_launchers() {
    let workflow = workflow();
    let steps = workflow
        .split_once("      - name: Build test launchers\n")
        .unwrap()
        .1
        .split_once("      - name: Test static Linux target")
        .unwrap()
        .0;
    let mut script = String::from("cargo() { printf '%s\\n' \"$*\"; }\nexport -f cargo\n");
    for command in steps
        .lines()
        .filter_map(|line| line.strip_prefix("        run: "))
    {
        assert!(command.starts_with("bash scripts/check-commands.sh "));
        script.push_str(command);
        script.push('\n');
    }
    let output = std::process::Command::new("bash")
        .current_dir(root())
        .args(["-e", "-o", "pipefail", "-c", &script])
        .env("APPLICATION", "false")
        .env("PACKAGES", "fastmash fastmash-corpus-driver")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let commands = String::from_utf8(output.stdout).unwrap();
    let (builds, _) = commands
        .split_once("test --locked --release -p fastmash\n")
        .expect("the package-only job must run the CLI tests");
    assert!(
        builds.lines().any(|line| {
            line.starts_with("build ") && line.contains("-p fastmash-corpus-driver")
        }),
        "the CLI tests need the corpus driver binaries before running: {commands}"
    );
    assert_eq!(commands.lines().count(), 3);
    assert!(commands.ends_with("test --locked --release -p fastmash-corpus-driver\n"));
}

#[test]
fn platform_workflows_use_the_shared_commands() {
    for (file, commands) in [
        (
            "macos",
            "format lint package-lint package-test workspace-test workspace-build corpus",
        ),
        ("macos-install", "verification corpus"),
        ("linux-release", "verification workspace-test corpus"),
        ("cargo-binstall", "verification"),
    ] {
        let source =
            fs::read_to_string(root().join(format!(".github/workflows/{file}.yml"))).unwrap();
        let calls: BTreeSet<_> = source
            .lines()
            .filter_map(|line| {
                line.split_once("bash scripts/check-commands.sh ")?
                    .1
                    .split([' ', ')'])
                    .next()
            })
            .collect();
        for command in commands.split_whitespace() {
            assert!(
                calls.contains(command),
                "{file} omitted shared command {command}"
            );
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn changelog_includes_installation_changes_without_expanding_commit_bodies() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let directory = std::env::temp_dir().join(format!(
        "fastmash-changelog-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(directory.join("release")).unwrap();
    for path in ["release-plz.toml", "release/changelog.sh"] {
        fs::copy(root().join(path), directory.join(path)).unwrap();
    }
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args(args)
            .current_dir(&directory)
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    git(&["init", "--quiet"]);
    fs::write(directory.join("installation"), "original").unwrap();
    git(&["add", "."]);
    git(&["commit", "--quiet", "-m", "fix: previous release (#1001)"]);
    git(&["tag", "v0.5.0"]);
    for (index, message) in [
        "fix: restore package installation (#1002)",
        "feat!: remove old switch (#1003)\n\nMigration instructions stay in the PR Solution.",
        "ci: tidy automation (#1004)",
    ]
    .into_iter()
    .enumerate()
    {
        fs::write(directory.join("installation"), index.to_string()).unwrap();
        git(&["add", "installation"]);
        git(&["commit", "--quiet", "-m", message]);
        if index == 0 {
            git(&["tag", "v0.5.1"]);
        }
    }
    let mut child = Command::new("bash")
        .arg("release/changelog.sh")
        .current_dir(&directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"# Changelog\n\nFASTMASH_REPOSITORY_CHANGELOG 0.6.0 2026-11-12 0.5.0\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let notes = String::from_utf8(output.stdout).unwrap();
    assert!(notes.contains("## [0.6.0] - 2026-11-12"), "{notes}");
    assert!(
        notes.contains(
            "Restore package installation ([#1002](https://github.com/pederbe/fastmash/pull/1002))"
        ),
        "{notes}"
    );
    assert!(
        notes.contains(
            "**Breaking:** Remove old switch ([#1003](https://github.com/pederbe/fastmash/pull/1003))"
        ),
        "{notes}"
    );
    for omitted in [
        "previous release",
        "Migration instructions",
        "Tidy automation",
        "[0.5.1]",
    ] {
        assert!(!notes.contains(omitted), "{omitted}: {notes}");
    }
    fs::remove_dir_all(directory).unwrap();
}

#[cfg(unix)]
#[test]
fn package_repository_backfills_legacy_and_static_linux_releases() {
    let workflow =
        fs::read_to_string(root().join(".github/workflows/package-repository.yml")).unwrap();
    let step = workflow
        .split_once("      - name: Check the release\n")
        .unwrap()
        .1
        .split_once("      - name:")
        .unwrap()
        .0;
    let script = step
        .split_once("        run: |\n")
        .unwrap()
        .1
        .lines()
        .map(|line| line.strip_prefix("          ").unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    let script = format!("gh() {{ printf '%s' \"$RELEASE_FIXTURE\"; }}\ngit() {{ :; }}\n{script}");
    let directory =
        std::env::temp_dir().join(format!("fastmash-release-target-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    for (assets, expected) in [
        ("\"fastmash-v0.5.0-x86_64-unknown-linux-gnu.tar.gz\"", "gnu"),
        (
            "\"fastmash-v0.5.0-x86_64-unknown-linux-musl.tar.gz\"",
            "musl",
        ),
        (
            "\"fastmash-v0.5.0-x86_64-unknown-linux-gnu.tar.gz\",\"fastmash-v0.5.0-x86_64-unknown-linux-musl.tar.gz\"",
            "musl",
        ),
    ] {
        let assets = assets
            .split(',')
            .map(|name| format!("{{\"name\":{name}}}"))
            .collect::<Vec<_>>()
            .join(",");
        let env_file = directory.join("environment");
        fs::write(&env_file, "").unwrap();
        let output = std::process::Command::new("bash")
            .args(["-e", "-o", "pipefail", "-c", &script])
            .current_dir(root())
            .env("TAG", "v0.5.0")
            .env("GITHUB_REPOSITORY", "pederbe/fastmash")
            .env("RUNNER_TEMP", &directory)
            .env("GITHUB_ENV", &env_file)
            .env(
                "RELEASE_FIXTURE",
                format!("{{\"draft\":false,\"prerelease\":false,\"assets\":[{assets}]}}"),
            )
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            fs::read_to_string(&env_file).unwrap(),
            format!("LINUX_TARGET=x86_64-unknown-linux-{expected}\n")
        );
    }
    fs::remove_dir_all(directory).unwrap();
}

#[cfg(unix)]
#[test]
fn weekly_release_only_refreshes_open_pull_requests_between_schedules() {
    let workflow = fs::read_to_string(root().join(".github/workflows/release-plz.yml")).unwrap();
    let script = workflow.split_once("        run: |\n").unwrap().1;
    let script = script.split_once("      - uses:").unwrap().0;
    let script = script
        .lines()
        .map(|line| line.strip_prefix("          ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n");
    let script = format!("gh() {{ printf '%s\\n' \"$OPEN_RELEASE_PRS\"; }}\n{script}");
    for (event, open, expected) in [
        ("push", "0", "run=false\n"),
        ("push", "1", "run=true\n"),
        ("schedule", "0", "run=true\n"),
        ("workflow_dispatch", "0", "run=true\n"),
    ] {
        let file =
            std::env::temp_dir().join(format!("fastmash-release-env-{}", std::process::id()));
        let output = std::process::Command::new("bash")
            .args(["-ec", &script])
            .env("EVENT", event)
            .env("OPEN_RELEASE_PRS", open)
            .env("GITHUB_REPOSITORY", "pederbe/fastmash")
            .env("GITHUB_OUTPUT", &file)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(fs::read_to_string(&file).unwrap(), expected);
        fs::remove_file(file).unwrap();
    }
}

#[test]
fn release_dispatch_can_find_the_repository_without_a_checkout() {
    let workflow = fs::read_to_string(root().join(".github/workflows/release.yml")).unwrap();
    let publish = workflow.split_once("\n  publish:\n").unwrap().1;
    let step = publish
        .split_once("      - name: Publish verified release and start package repository update\n")
        .unwrap()
        .1
        .split_once("        run: |\n")
        .unwrap()
        .0;
    // gh run/workflow commands otherwise infer the repository from .git.
    assert!(step.contains("          GH_REPO: ${{ github.repository }}\n"));
}

#[cfg(unix)]
#[test]
fn release_dispatches_the_website_after_advancing_the_published_source() {
    let workflow = fs::read_to_string(root().join(".github/workflows/release.yml")).unwrap();
    let finish = workflow.split_once("\n  finish:\n").unwrap().1;
    let script = finish.split_once("        run: |\n").unwrap().1;
    let script = script
        .lines()
        .map(|line| line.strip_prefix("          ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n");
    let script = format!(
        r#"gh() {{
  case "$*" in
    'api repos/pederbe/fastmash/releases/latest --jq .tag_name') printf '%s\n' "$PUBLISHED_TAG" ;;
    'workflow run website-deploy.yml --repo pederbe/fastmash --ref main -f release_sha=published-source')
      printf 'dispatch\n'
      test "$DISPATCH_RESULT" = success ;;
    *) return 99 ;;
  esac
}}
git() {{
  case "$*" in
    'ls-remote --heads origin refs/heads/release') printf 'previous-source\trefs/heads/release\n' ;;
    'push --force-with-lease=refs/heads/release:previous-source origin published-source:refs/heads/release') printf 'advance\n' ;;
    *) return 99 ;;
  esac
}}
{script}"#
    );
    for (latest, dispatch, success, expected) in [
        ("v0.6.0", "success", true, "advance\ndispatch\n"),
        ("v0.7.0", "success", true, ""),
        ("v0.6.0", "failure", false, "advance\ndispatch\n"),
    ] {
        let output = std::process::Command::new("bash")
            .args(["-ec", &script])
            .env("PUBLISHED_TAG", latest)
            .env("DISPATCH_RESULT", dispatch)
            .env("GITHUB_REPOSITORY", "pederbe/fastmash")
            .env("GITHUB_REF_NAME", "v0.6.0")
            .env("GITHUB_SHA", "published-source")
            .output()
            .unwrap();
        assert_eq!(output.status.success(), success, "{output:?}");
        assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    }
    assert!(finish.contains("    needs: [publish, crates-publish, binstall]\n"));
    assert!(finish.contains("      actions: write\n"));
}

#[cfg(unix)]
#[test]
fn website_reads_published_versions_before_and_after_workspace_inheritance() {
    let script = fs::read_to_string(root().join("scripts/build_site.sh")).unwrap();
    let script = script
        .split_once("        FASTMASH_SITE_RELEASE_VERSION=")
        .unwrap()
        .1
        .split_once("        export FASTMASH_SITE_RELEASE_VERSION")
        .unwrap()
        .0;
    let script = format!(
        "git() {{ case \"$*\" in\n\
         *:Cargo.toml) printf '%s\\n' \"$WORKSPACE_MANIFEST\" ;;\n\
         *:crates/cli/Cargo.toml) printf 'version = \\\"0.4.0\\\"\\n' ;;\n\
         *) return 99 ;; esac; }}\n\
         FASTMASH_SITE_RELEASE_VERSION={script}\nprintf '%s' \"$FASTMASH_SITE_RELEASE_VERSION\""
    );
    for (manifest, expected) in [
        ("[workspace]\nmembers = []\n", "0.4.0"),
        ("[workspace.package]\nversion = \"0.5.0\"\n", "0.5.0"),
    ] {
        let output = std::process::Command::new("bash")
            .args(["-e", "-o", "pipefail", "-c", &script])
            .env("WORKSPACE_MANIFEST", manifest)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    }
}

#[cfg(unix)]
#[test]
fn installer_selects_the_latest_available_registry_version() {
    let workflow = fs::read_to_string(root().join(".github/workflows/cargo-binstall.yml")).unwrap();
    let step = workflow
        .split_once("      - name: Select the published stable version\n")
        .unwrap()
        .1
        .split_once("      - name:")
        .unwrap()
        .0;
    let script = step.split_once("        run: |\n").unwrap().1;
    let script = script
        .lines()
        .map(|line| line.strip_prefix("          ").unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    // GitHub can publish an archive before the matching crate reaches crates.io.
    let script = format!(
        "curl() {{ printf '%s\\n' \"$REGISTRY_FIXTURE\"; return \"$REGISTRY_STATUS\"; }}\n\
         gh() {{ printf 'v0.4.0\\n'; }}\n{script}"
    );
    let available = concat!(
        "{\"vers\":\"0.3.0\",\"yanked\":false}\n",
        "{\"vers\":\"0.10.0\",\"yanked\":false}\n",
        "{\"vers\":\"0.9.0\",\"yanked\":false}\n",
        "{\"vers\":\"1.0.0\",\"yanked\":true}\n",
        "{\"vers\":\"2.0.0-rc.1\",\"yanked\":false}\n"
    );
    for (requested, registry, status, expected) in [
        (
            "",
            "{\"vers\":\"0.3.0\",\"yanked\":false}",
            "0",
            Some("0.3.0"),
        ),
        ("", available, "0", Some("0.10.0")),
        ("v0.4.0", "unavailable", "22", Some("0.4.0")),
        ("0.3.0", "unavailable", "22", Some("0.3.0")),
        ("", "{\"vers\":\"1.0.0\",\"yanked\":true}", "0", None),
        ("", "invalid response", "0", None),
        ("", available, "22", None),
        ("0.4.0-rc.1", available, "0", None),
    ] {
        let file =
            std::env::temp_dir().join(format!("fastmash-installer-env-{}", std::process::id()));
        let output = std::process::Command::new("bash")
            .args(["-e", "-o", "pipefail", "-c", &script])
            .env("REQUESTED_VERSION", requested)
            .env("REGISTRY_FIXTURE", registry)
            .env("REGISTRY_STATUS", status)
            .env("GITHUB_REPOSITORY", "pederbe/fastmash")
            .env("GITHUB_ENV", &file)
            .output()
            .unwrap();
        let selected = fs::read_to_string(&file).ok();
        if selected.is_some() {
            fs::remove_file(&file).unwrap();
        }
        assert_eq!(output.status.success(), expected.is_some(), "{output:?}");
        assert_eq!(
            selected,
            expected.map(|version| format!("VERSION={version}\n"))
        );
    }
}

#[test]
fn installed_evidence_upload_recovers_once_without_hiding_failure() {
    let workflow = fs::read_to_string(root().join(".github/workflows/macos-install.yml")).unwrap();
    let (_, uploads) = workflow
        .split_once("      - name: Retain installation and hosted comparison evidence\n")
        .unwrap();
    let (first, retry) = uploads
        .split_once("      - name: Retry installation evidence upload\n")
        .expect("an artifact service failure must get one retry");
    assert!(first.contains("        id: installation-evidence\n"));
    assert!(first.contains("        if: always()\n"));
    assert!(first.contains("        continue-on-error: true\n"));
    assert!(retry.contains(
        "        if: ${{ !cancelled() && steps.installation-evidence.outcome == 'failure' }}\n"
    ));
    assert!(
        !retry.contains("continue-on-error:"),
        "a second failure must fail CI"
    );
    assert!(retry.contains("          overwrite: true\n"));
    // Both attempts must retain the same evidence with the same pinned action.
    let action = first.lines().find(|line| line.contains("uses:")).unwrap();
    assert!(retry.lines().any(|line| line == action));
    for line in first
        .split_once("        with:\n")
        .unwrap()
        .1
        .lines()
        .take_while(|line| line.starts_with("          "))
    {
        assert!(
            retry.lines().any(|other| other == line),
            "missing retry input: {line}"
        );
    }
    assert_eq!(retry.matches("uses: actions/upload-artifact@").count(), 1);
}

#[test]
fn required_ci_waits_for_every_job_and_every_pr_workflow() {
    let workflow = workflow();
    let jobs = workflow.split_once("\njobs:\n").unwrap().1;
    let job_names: BTreeSet<_> = jobs
        .lines()
        .filter_map(|line| line.strip_prefix("  "))
        .filter(|line| !line.starts_with(' ') && line.ends_with(':'))
        .map(|line| line.trim_end_matches(':'))
        .filter(|name| *name != "ci")
        .collect();
    let gate = jobs.split_once("  ci:\n").unwrap().1;
    let dependencies: BTreeSet<_> = gate
        .lines()
        .find_map(|line| line.strip_prefix("    needs: ["))
        .unwrap()
        .trim_end_matches(']')
        .split(", ")
        .collect();
    assert_eq!(dependencies, job_names, "CI must wait for every job");
    assert!(gate.contains("    if: always()\n"));
    assert!(gate.contains("RESULTS: ${{ toJSON(needs) }}"));

    for entry in fs::read_dir(root().join(".github/workflows")).unwrap() {
        let path = entry.unwrap().path();
        let content = fs::read_to_string(&path).unwrap();
        if content.contains("\n  pull_request:") {
            assert_eq!(path.file_name().unwrap(), "ci.yml");
        }
    }
}

#[cfg(unix)]
#[test]
fn required_ci_enforces_selected_jobs() {
    let workflow = workflow();
    let gate = workflow.split_once("\n  ci:\n").unwrap().1;
    let script = gate.split_once("        run: |\n").unwrap().1;
    let script = script
        .lines()
        .map(|line| line.strip_prefix("          ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n");
    let jobs = gate
        .split_once("    needs: [")
        .unwrap()
        .1
        .split_once(']')
        .unwrap()
        .0;
    let run = |event: &str,
               flags: &str,
               packages: &str,
               success: &str,
               override_result: Option<(&str, &str)>| {
        let flags = flags.split_whitespace().collect::<BTreeSet<_>>();
        let mut scope = "application configuration linux_inputs macos_inputs windows_inputs license_inputs homebrew locale packages_repository binstall browser install_docs".split_whitespace().map(|name| {
            format!("{name}={}\n", flags.contains(name))
        }).collect::<String>();
        scope.push_str(&format!("packages={packages}\n"));
        let plan = check_plan::select(&scope, event == "workflow_dispatch", false);
        let mut json = plan.json();
        if flags.contains("missing") {
            json = json.replace("\"native\"", "\"unknown\"");
        }
        if flags.contains("invalid") {
            json = json.replace("\"native\":false", "\"native\":null");
        }
        if flags.contains("missing_step") {
            json = json.replace("\"browser\"", "\"wrong_key\"");
        }
        if flags.contains("invalid_step") {
            json = json.replace("\"corpus\":false", "\"corpus\":null");
        }
        if flags.contains("missing_packages") {
            json = json.replace("\"packages\"", "\"wrong_key\"");
        }
        if flags.contains("empty_packages") {
            json = json.replace("fastmash-locale-tools", "");
        }
        let outputs = format!(r#""plan":{json:?}"#);
        let success = success.split_whitespace().collect::<BTreeSet<_>>();
        let data = jobs
            .split(", ")
            .map(|job| {
                let result = match override_result {
                    Some((name, result)) if job == name => result,
                    _ if success.contains(job) => "success",
                    _ => "skipped",
                };
                let values = if job == "changes" { &outputs[..] } else { "" };
                format!(r#""{job}":{{"result":"{result}","outputs":{{{values}}}}}"#)
            })
            .collect::<Vec<_>>()
            .join(",");
        let output = std::process::Command::new("bash")
            .args(["-ec", &script])
            .env("RESULTS", format!("{{{data}}}"))
            .output()
            .unwrap();
        output.status.success()
    };
    for (flags, success) in [
        ("", "changes documentation"),
        ("configuration", "changes documentation check"),
        (
            "license_inputs locale",
            "changes documentation licenses locale",
        ),
        (
            "configuration linux_inputs",
            "changes documentation check release-linux",
        ),
        (
            "configuration macos_inputs",
            "changes documentation check native",
        ),
        (
            "configuration windows_inputs",
            "changes documentation check windows-backend windows-archive",
        ),
        (
            "configuration linux_inputs macos_inputs windows_inputs",
            "changes documentation check windows-backend windows-archive native release-linux",
        ),
        (
            "application",
            "changes documentation check test licenses windows-backend windows-archive profiling native",
        ),
        (
            "homebrew locale packages_repository binstall",
            "changes documentation homebrew locale packages-repository binstall",
        ),
    ] {
        assert!(run("pull_request", flags, "", success, None), "{flags}");
        for job in success.split_whitespace() {
            assert!(
                !run("pull_request", flags, "", success, Some((job, "skipped"))),
                "{job}"
            );
        }
    }
    for malformed in [
        "missing",
        "invalid",
        "missing_step",
        "invalid_step",
        "missing_packages",
    ] {
        assert!(
            !run("pull_request", malformed, "", "changes documentation", None),
            "{malformed}"
        );
    }
    for result in ["failure", "cancelled", "timed_out", ""] {
        assert!(!run(
            "pull_request",
            "",
            "",
            "changes documentation",
            Some(("check", result))
        ));
    }
    let packages = "changes documentation check test licenses";
    assert!(!run(
        "pull_request",
        "empty_packages",
        "fastmash-locale-tools",
        packages,
        None
    ));
    assert!(run(
        "pull_request",
        "",
        "fastmash-locale-tools",
        packages,
        None
    ));
    let driver_jobs = format!("{packages} windows-backend windows-archive native");
    for affected in [
        "fastmash",
        "fastmash-corpus-driver",
        "fastmash fastmash-corpus-driver",
    ] {
        assert!(run("pull_request", "", affected, &driver_jobs, None));
        assert!(!run(
            "pull_request",
            "",
            affected,
            &driver_jobs,
            Some(("native", "skipped"))
        ));
    }
    let archives = format!("{driver_jobs} release-linux");
    for job in [
        "release-linux",
        "native",
        "windows-backend",
        "windows-archive",
    ] {
        assert!(!run(
            "pull_request",
            "",
            "fastmash-license-notices",
            &archives,
            Some((job, "skipped"))
        ));
    }
    assert!(run(
        "pull_request",
        "",
        "fastmash-license-notices",
        &archives,
        None
    ));
    let manual = jobs.replace(", ", " ");
    assert!(run("workflow_dispatch", "application", "", &manual, None));
}

#[test]
fn every_job_consumes_its_own_plan_entry() {
    let workflow = workflow();
    let dependencies = workflow
        .split_once("  ci:\n")
        .unwrap()
        .1
        .split_once("    needs: [")
        .unwrap()
        .1
        .split_once(']')
        .unwrap()
        .0;
    for job in dependencies.split(", ").filter(|name| *name != "changes") {
        let condition = workflow
            .split_once(&format!("\n  {job}:\n"))
            .unwrap()
            .1
            .lines()
            .find(|line| line.starts_with("    if:"))
            .unwrap();
        assert_eq!(
            condition,
            format!("    if: fromJSON(needs.changes.outputs.plan).jobs['{job}']")
        );
    }
    for input in ["browser", "install_docs"] {
        assert!(workflow.contains(&format!(
            "      {input}: ${{{{ fromJSON(needs.changes.outputs.plan).steps.{input} }}}}"
        )));
    }
}

#[test]
fn shared_commands_receive_their_plan_conditions_and_arguments() {
    // Match each invocation inside its own job and step. A command in another
    // job or a condition on an adjacent step must not satisfy this contract.
    let ci = workflow();
    let read = |file: &str| {
        fs::read_to_string(root().join(format!(".github/workflows/{file}.yml"))).unwrap()
    };
    let docs = read("docs");
    let locale = read("locale-reference");
    let repository = read("package-repository-checks");
    let job = |name: &str| {
        let start = ci.split_once(&format!("\n  {name}:\n")).unwrap().1;
        start.split("\n\n  ").next().unwrap()
    };
    let calls = |source: &str| {
        let mut calls = Vec::new();
        for step in source.split("\n      - ").skip(1) {
            let condition = step
                .lines()
                .find_map(|line| line.trim().strip_prefix("if: "))
                .unwrap_or("");
            for line in step.lines() {
                let line = line.trim().trim_start_matches("run: ");
                let Some(command) = line.strip_prefix("bash scripts/check-commands.sh ") else {
                    continue;
                };
                if command.starts_with("lint ") || command.starts_with("test ") {
                    for binding in [
                        "APPLICATION: ${{ fromJSON(needs.changes.outputs.plan).steps.application }}",
                        "PACKAGES: ${{ fromJSON(needs.changes.outputs.plan).packages }}",
                    ] {
                        assert!(step.lines().any(|line| line.trim() == binding), "{step}");
                    }
                }
                let key = if condition.is_empty() || condition.starts_with("inputs.") {
                    condition
                } else {
                    condition
                        .strip_prefix("fromJSON(needs.changes.outputs.plan).")
                        .expect("expected a plan condition")
                };
                calls.push(format!("{key}: {command}"));
            }
        }
        calls
    };
    assert_eq!(
        calls(job("check")),
        [
            "steps.workflow: workflow",
            ": selector",
            "steps.tooling: tooling",
            "jobs.test: format",
            r#"jobs.test: lint "$APPLICATION" "$PACKAGES""#,
        ]
    );
    assert_eq!(
        calls(job("test")),
        [
            "steps.verification: verification",
            "steps.launchers: launchers",
            r#": test "$APPLICATION" "$PACKAGES""#,
            "steps.corpus: workspace-test --target x86_64-unknown-linux-musl",
            "steps.corpus: workspace-build --target x86_64-unknown-linux-musl",
            r#"steps.corpus: corpus target/x86_64-unknown-linux-musl/release/fastmash --evidence-prefix "$RUNNER_TEMP/corpus/""#,
        ]
    );
    assert_eq!(calls(job("licenses")), [": licenses --github"]);
    assert_eq!(calls(&locale), [": locale --github"]);
    assert_eq!(calls(&repository), [": packages-repository"]);
    assert_eq!(
        calls(&docs),
        [
            ": website --cloudflare",
            "inputs.install_docs || github.event_name == 'workflow_dispatch': install-docs",
            "inputs.browser || github.event_name == 'workflow_dispatch': browser",
        ]
    );
    fn step<'a>(source: &'a str, marker: &str) -> &'a str {
        source
            .split("\n      - ")
            .skip(1)
            .find(|step| step.contains(marker))
            .unwrap_or_else(|| panic!("missing step with {marker}"))
    }
    let changes = job("changes");
    assert!(changes.contains("plan: ${{ steps.scope.outputs.plan }}"));
    assert!(step(changes, "id: scope\n").contains(r#"bash scripts/check-commands.sh plan --github < "$RUNNER_TEMP/scope" | tee -a "$GITHUB_OUTPUT""#));
    let links = step(&docs, "id: links\n");
    assert!(links.contains("args=$(bash scripts/check-commands.sh link-args)"));
    assert!(links.contains(r#"echo "args=$args" >> "$GITHUB_OUTPUT""#));
    assert!(
        step(&docs, "uses: lycheeverse/lychee-action@")
            .contains("args: ${{ steps.links.outputs.args }}")
    );
    for (source, command) in [(job("licenses"), "licenses"), (&locale[..], "locale")] {
        assert!(step(source, "id: deny\n").contains(&format!(
            "run: bash scripts/check-commands.sh {command} --github"
        )));
        let action = step(source, "uses: EmbarkStudios/cargo-deny-action@");
        for binding in [
            "manifest-path: ${{ steps.deny.outputs.manifest }}",
            "arguments: ${{ steps.deny.outputs.arguments }}",
            "command: ${{ steps.deny.outputs.command }}",
        ] {
            assert!(
                action.lines().any(|line| line.trim() == binding),
                "{binding}"
            );
        }
    }
}

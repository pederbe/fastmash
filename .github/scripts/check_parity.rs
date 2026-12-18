//! Drift checks run with the selector, independently of its decisions.
use std::collections::BTreeSet;
use std::fs;

fn local_dispatch_matches_pull_request_plans() {
    let status = std::process::Command::new("bash")
        .arg(".github/scripts/test-ci-scope.sh")
        .status()
        .unwrap();
    assert!(status.success(), "CI scope fixture failed: {status}");
}

fn workflow() -> String {
    fs::read_to_string(".github/workflows/ci.yml").unwrap()
}

#[cfg(unix)]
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
        let source = fs::read_to_string(format!(".github/workflows/{file}.yml")).unwrap();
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

fn shared_commands_receive_their_plan_conditions_and_arguments() {
    // Match each invocation inside its own job and step. A command in another
    // job or a condition on an adjacent step must not satisfy this contract.
    let ci = workflow();
    let read = |file: &str| fs::read_to_string(format!(".github/workflows/{file}.yml")).unwrap();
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
    let selector = step(changes, "id: selector\n");
    assert!(
        selector
            .lines()
            .any(|line| line.trim() == "run: bash scripts/check-commands.sh selector")
    );
    assert!(!selector.lines().any(|line| line.trim().starts_with("if:")));
    assert!(changes.contains("selector: ${{ steps.selector.outputs.parity }}"));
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

// The gate needs evidence from inside the test binary. Running the selector
// command successfully would also be possible if it only compiled the tests.
#[test]
fn local_and_hosted_checks_stay_aligned() {
    every_job_consumes_its_own_plan_entry();
    shared_commands_receive_their_plan_conditions_and_arguments();
    platform_workflows_use_the_shared_commands();
    #[cfg(unix)]
    package_only_cli_tests_prepare_the_corpus_launchers();
    local_dispatch_matches_pull_request_plans();

    if let Some(path) = std::env::var_os("GITHUB_OUTPUT") {
        use std::io::Write;
        let mut output = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        writeln!(output, "parity=success").unwrap();
    }
}

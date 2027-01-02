//! Drift checks run with the selector, independently of its decisions.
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
    let profiling = job("profiling");
    for (marker, prefix) in [
        ("Capture static Representative jobs", ""),
        ("Prepare CPU sampling", "runner.os == 'Linux' && "),
        ("Capture attributed CPU samples", "runner.os == 'Linux' && "),
        ("Capture instruction counts", "runner.os == 'Linux' && "),
        ("Retain diagnostic reports", "always() && "),
    ] {
        assert!(step(profiling, marker).contains(&format!(
            "if: {prefix}fromJSON(needs.changes.outputs.plan).steps.capture\n"
        )));
    }
    for marker in [
        "cargo clippy",
        "cargo test --profile profiling",
        "cargo build --profile profiling -p fastmash --features hotpath-alloc",
        "cargo check -p fastmash --all-targets --all-features",
    ] {
        assert!(!step(profiling, marker).contains("if:"));
    }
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

// Compare the effective command sequence within each platform job. Ignore
// presentation details such as step labels, indentation and log filenames.
fn platform_job(source: &str, name: &str) -> String {
    let mut lines = source
        .lines()
        .skip_while(|line| line.trim() != format!("{name}:"));
    let header = lines.next().expect("missing platform job");
    let indent = header.len() - header.trim_start().len();
    let body = lines
        .clone()
        .take_while(|line| line.trim().is_empty() || line.len() - line.trim_start().len() > indent);
    let conditions = body
        .filter(|line| line.len() - line.trim_start().len() == indent + 2)
        .filter_map(|line| line.trim().strip_prefix("if:"))
        .map(str::trim)
        .collect::<Vec<_>>();
    match name {
        "native-contract" | "archive" if source.contains("\n  native-contract:\n") => assert_eq!(
            conditions,
            [
                "github.event_name == 'workflow_dispatch' || inputs.release-archive || !github.event.repository.private"
            ]
        ),
        "installed" | "archive" | "build" => {
            assert!(conditions.is_empty(), "{name} unexpectedly conditional")
        }
        "install" => assert_eq!(
            conditions,
            ["github.event_name != 'pull_request' || !github.event.repository.private"]
        ),
        _ => {}
    }
    lines
        .take_while(|line| line.trim().is_empty() || line.len() - line.trim_start().len() > indent)
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn platform_workflows_use_the_shared_commands() {
    let read = |file: &str| fs::read_to_string(format!(".github/workflows/{file}.yml")).unwrap();
    let mac = read("macos");
    let ci = workflow();
    for (job, os) in [("native", "macos"), ("windows-archive", "windows")] {
        let caller = platform_job(&ci, job);
        assert!(caller.contains(&format!("uses: ./.github/workflows/{os}.yml")));
        assert!(!caller.contains("check-installation: false"));
        let source = read(os);
        let build = platform_job(&source, "archive");
        assert!(!build.lines().any(|line| line.starts_with("needs:")));
        let inputs = platform_job(&source, "workflow_call");
        assert!(inputs.contains("check-installation:\ntype: boolean\ndefault: true"));
        let archive = platform_job(&source, "installed-contract");
        assert!(archive.lines().any(|line| line == "needs: archive"));
        assert!(
            archive
                .lines()
                .any(|line| line == "if: inputs.check-installation")
        );
        assert!(archive.contains(&format!("uses: ./.github/workflows/{os}-install.yml")));
    }
    for job in [
        platform_job(&ci, "windows-backend"),
        platform_job(&read("windows"), "archive"),
        platform_job(&read("windows-install"), "installed"),
    ] {
        assert!(job.lines().any(|line| line == "runs-on: windows-2025"));
    }
    let native = platform_job(&mac, "native-contract");
    assert!(!native.lines().any(|line| line.starts_with("needs:")));
    let installed = platform_job(&read("macos-install"), "installed");
    for job in [&native, &installed, &platform_job(&mac, "archive")] {
        assert!(
            job.lines().any(|line| line == "runs-on: macos-26"),
            "expected the native macOS runner"
        );
    }
    assert_eq!(
        platform_calls(&native),
        [
            "|format",
            "|lint true",
            "|package-lint",
            "|package-test --test source_package --test archive --test package_bytes",
            "|workspace-test -- --list",
            "|workspace-test --no-fail-fast",
            "|workspace-build",
            r#"github.event_name != 'pull_request' || !inputs.check-installation|corpus "$binary" --evidence-prefix "$EVIDENCE/corpus-" --logs"#,
        ]
    );
    assert_eq!(
        platform_calls(&installed),
        [
            "|verification",
            r#"|corpus "$FASTMASH_TEST_BINARY" --evidence-prefix "$EVIDENCE/corpus-" --logs"#
        ]
    );
    assert_eq!(
        platform_calls(&platform_job(&read("linux-release"), "build")),
        [
            r#"|corpus out/target/release/fastmash --version "$version""#,
            "|verification",
            r#"|FASTMASH_TEST_BINARY="$PWD/out/target/release/fastmash" workspace-test"#
        ]
    );
    assert_eq!(
        platform_calls(&platform_job(&read("cargo-binstall"), "install")),
        ["|verification"]
    );
}

fn platform_calls(job: &str) -> Vec<String> {
    let mut calls = Vec::new();
    for step in job.split("\n- ").skip(1) {
        let condition = step
            .lines()
            .find_map(|line| line.strip_prefix("if: "))
            .unwrap_or("");
        for line in step.lines() {
            let line = line.trim_start_matches("run: ");
            if let Some((prefix, command)) = line.split_once("bash scripts/check-commands.sh ") {
                let command = command.split(" 2>&1 | tee ").next().unwrap();
                calls.push(format!("{condition}|{prefix}{command}"));
            }
        }
    }
    calls
}

#[test]
fn condition_after_run_still_applies_to_the_step() {
    assert_eq!(
        platform_calls("steps:\n- run: bash scripts/check-commands.sh verification\nif: false"),
        ["false|verification"]
    );
}

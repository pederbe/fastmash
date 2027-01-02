//! Shared selection rules for scripts/check.sh and the CI workflow.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

type Flags = BTreeMap<&'static str, bool>;

pub struct Plan<'a> {
    pub jobs: Flags,
    pub steps: Flags,
    pub packages: &'a str,
}

pub fn select(scope: &str, all: bool, private: bool) -> Plan<'_> {
    let mut fields = BTreeMap::new();
    for line in scope.lines() {
        let (key, value) = line.split_once('=').expect("invalid classifier output");
        assert!(
            fields.insert(key, value).is_none(),
            "duplicate selector {key}"
        );
    }
    let packages = fields.remove("packages").expect("missing packages");
    // Cargo names are passed as words in the runners and as a JSON string.
    assert!(
        packages
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
    );
    let affected = |name| packages.split_whitespace().any(|package| package == name);
    let mut flag = |name| match fields.remove(name) {
        Some("true") => true,
        Some("false") => all,
        value => panic!("Invalid CI flag {name}: {value:?}"),
    };
    let application = flag("application");
    let capture = flag("capture");
    let configuration = flag("configuration");
    let driver = affected("fastmash-corpus-driver");
    let notices = affected("fastmash-license-notices");
    let launchers = affected("fastmash") || driver;
    let native = application || launchers || notices;
    let windows = flag("windows_inputs") || native;
    let test = application || !packages.is_empty();
    let jobs = Flags::from([
        ("changes", true),
        ("documentation", true),
        ("check", test || configuration),
        ("test", test),
        ("licenses", flag("license_inputs") || test),
        ("profiling", application || capture),
        ("windows-backend", windows),
        ("windows-archive", windows),
        ("native", flag("macos_inputs") || native),
        (
            "release-linux",
            (flag("linux_inputs") || notices) && !private,
        ),
        ("packages-repository", flag("packages_repository")),
        ("locale", flag("locale")),
        ("homebrew", flag("homebrew")),
        ("binstall", flag("binstall")),
    ]);
    let steps = Flags::from([
        ("application", application),
        ("tooling", application || configuration),
        ("verification", application || launchers),
        ("launchers", !application && launchers),
        ("corpus", application || driver),
        ("browser", flag("browser")),
        ("capture", capture),
        ("install_docs", flag("install_docs")),
    ]);
    assert!(fields.is_empty(), "Unknown CI selectors: {fields:?}");
    Plan {
        jobs,
        steps,
        packages,
    }
}

impl Plan<'_> {
    // Bootstrap with rustc alone. Keys are fixed identifiers, values are
    // booleans and the only input string was validated above.
    pub fn json(&self) -> String {
        fn object(flags: &Flags) -> String {
            flags
                .iter()
                .map(|(key, value)| format!(r#""{key}":{value}"#))
                .collect::<Vec<_>>()
                .join(",")
        }
        format!(
            r#"{{"jobs":{{{}}},"steps":{{{}}},"packages":"{}"}}"#,
            object(&self.jobs),
            object(&self.steps),
            self.packages
        )
    }
}

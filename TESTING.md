# Testing

Fastmash's job is to give the same answers as GNU datamash, faster, and to give
them identically on every supported machine. Testing is organized around those
three claims: **correctness**, **compatibility** and **performance**.

```mermaid
flowchart LR
    U[Unit tests<br/>inside each crate] --> I[Integration tests<br/>run the built program]
    I --> R[Regression corpus<br/>expected output for<br/>thousands of commands]
    R --> N[Numerical checks<br/>against independent<br/>high-precision results]
    N --> P[Benchmarks<br/>against GNU datamash<br/>and the previous build]
```
<!-- description: Testing layers, from narrowest to broadest: unit tests inside each crate, integration tests that run the built program, the regression corpus of expected output for thousands of commands, numerical checks against independent high-precision results, and benchmarks against GNU datamash and the previous build. -->

## Quick start

Run `bash scripts/check.sh` for local checks or add `--plan` to see the
selection. It compares the working tree with the merge base of HEAD and
`origin/main` (override with `CHECK_BASE`), including untracked files.
The local command and CI use the same check plan. Every plan includes the website
checks. A package-only change selects lint and tests for the affected packages.
Application and corpus driver changes also run both corpus input modes.
Without a merge base the command selects all local suites.

Lines starting with `CI` identify checks left to hosted runners, including
the static Linux target, native archives and platform-specific installations.
Local corpus checks use the native Linux executable. The local website build
uses the checkout's version. CI builds the published download links.

Install jq for selector tests, lychee for local links, git-cliff for tooling tests, ShellCheck
for package repository checks and cargo-deny for dependency checks. The locale
suite needs ICU development files, libclang and pkg-config. See the browser
setup below.

These checks cover application changes. Documentation-only changes use the
[website checks](#website-checks). Run from the repository root on Linux
or WSL2. The native macOS development gate below runs on macOS 15 and 26.

```sh
cargo fmt --all --check                  # formatting
cargo clippy --workspace --all-targets -- -D warnings   # lints
cargo build --locked --manifest-path release/publication-test-server/Cargo.toml --target-dir target --bins
cargo test --release --workspace         # unit and integration tests
cargo build --release --workspace        # the binaries the corpus runs
```

Then run both corpus input modes with the version from the current package:

```bash
bash -c '
set -eu
version=$(cargo pkgid -p fastmash)
version=${version##*@}
target/release/fastmash-corpus --binary target/release/fastmash --expected-version "$version"
target/release/fastmash-corpus --binary target/release/fastmash --expected-version "$version" --stdin-file
'
```

Run the full suite with `--release`: memory-limit tests exercise the optimized
CLI. Debug builds can exceed those limits before reaching the behavior under test.
The frozen corpus sets `NO_COLOR=1` to compare the plain data contract, including
raw-terminal buffering. The color integration tests cover styled presentation.
Installer tests exercise both Linux and macOS archive layouts, so Linux test
environments also need `shasum` on `PATH`. On Arch-based systems, it is supplied
at `/usr/bin/core_perl/shasum`. Add that directory to the test environment's
`PATH` if needed.

The shared command-test helper creates private fixture directories under
`/var/tmp`, including large inputs, copied executables and spill files. Before
large local runs, check that this location is disk-backed, for example with
`findmnt -T /var/tmp` on Linux. It avoids a RAM-backed `/tmp` while retaining
private permissions and automatic cleanup. Tests with an explicit temporary
directory or fault destination keep that setting. Other maintenance tools that
use the system temporary directory can use a disk-backed `TMPDIR`.

Build the unpublished release-check helpers before the workspace tests. Installed-release
tests invoke the prepared checker without starting another Cargo build. If the
tools are built elsewhere, set `FASTMASH_INSTALLED_CHECKER` and
`FASTMASH_INSTALLED_PLATFORM_FIXTURE` to their executable paths.

Use focused local checks during development to verify affected behavior and
investigate failures. Reuse valid results, and repeat or broaden checks when a
change or finding warrants it.

Submit a settled change to hosted CI for final validation. A complete local
replay of CI is not required. Use CI for platform coverage unavailable locally.
After review or CI finds a problem, repair it with focused checks where feasible
before resubmitting. Applicable CI checks must pass before merging. Performance
measurements retain their separate requirements.

## Layers

### Unit tests

Each crate carries unit tests next to the code they test. Together with the
integration tests there are more than 400 test functions, many of them
table-driven over hundreds of inputs. They cover option and grammar parsing, record splitting, every
operation's edge cases (empty groups, NaN, signed zero, infinities, overflow),
number parsing and formatting, and the arithmetic primitives.

```sh
cargo test --release -p fastmash --bin fastmash portable_numerics   # arithmetic module
cargo test -p fastmash grammar             # tests whose names match "grammar"
```

For changes to the installation and publication tools, also run the
following checks. On Linux, install the `git-cliff` version pinned in the
[release workflow](https://github.com/pederbe/fastmash/blob/main/.github/workflows/release-plz.yml)
first. The workflow tests use it to check release notes from a local Git fixture
without contacting GitHub.

```sh
cargo fmt --manifest-path release/publication-test-server/Cargo.toml --check
cargo clippy --manifest-path release/publication-test-server/Cargo.toml --target-dir target --all-targets --locked -- -D warnings
cargo test --manifest-path release/publication-test-server/Cargo.toml --target-dir target --locked
```

These tests also cover native archive byte and deployment checks. The macOS
archive builder prepares its checker in temporary storage and runs it against
the built executable and actual `xcrun vtool` metadata. Release mode also
compares the two clean executable builds with this checker.

### Integration tests

`crates/cli/tests/` runs the compiled `fastmash` binary as a user would:
arguments, standard input, standard output, standard error and exit status.
Each file covers one area, such as grouping, selectors, quantiles, record
separators or pipeline failures (closed pipes, unreadable input, full disks).

For a focused `native_streams` or `grouping` run, or
`text_summaries`, `quantiles`, `dispersion`, `extrema`, `sum_mean`,
`presentation`, `selectors` or `invocation` on macOS, first build the child-only launcher with
`cargo build --release --locked -p fastmash-corpus-driver --bin fastmash-test-process`.
The `weighted_mean`, `csv_input` and `selection` resource fixtures also need this launcher on
both platforms.
Workspace tests build it automatically. Set `FASTMASH_TEST_PROCESS` to use a
prepared launcher elsewhere. It sets alarms and selected signal masks in a fresh
process, creates broken pipes without shared readers, then replaces itself with
the tested executable. The tests retain its PID and actual signal status.

For focused `record_separators` tests, prepare both launchers with
`cargo build --release --locked -p fastmash-corpus-driver --bins`.
Set `FASTMASH_TEST_CORPUS` to use a prepared copy elsewhere.
Native qualification sets `FASTMASH_RECORD_FAULT_EVIDENCE` to a prepared private
directory to retain combined read-error/full-output observations and cleanup
receipts. The [corpus-driver guide](crates/corpus-driver/README.md) describes
the owned child processes, signal controls and native fault mechanisms.

Native tests use the same command boundary. `native_descriptors.rs` covers closed
and incorrectly opened standard streams. `native_streams.rs` covers inherited
signals, terminal buffering and output faults. `native_sort.rs`
covers stable sorting, quoted CSV, complete records, selection, weighted
calculations, hash restart, piped replay, supported locales and forced spill.
Its interruption checks wait until a private run has been opened and unlinked
before sending a signal, then check temporary-storage cleanup. The ordinary CLI
suites still cover all operation families and the table-health, CSV, selection,
comparison and presentation extensions.

When you fix a bug, add an integration test that reproduces it.

### Regression corpus

The regression corpus is a set of more than 3,000 commands, each with its
exact expected standard output, standard error and exit status. Expected
results for compatible behavior were observed from GNU datamash 1.9, running
each case twice, on the reference hosts. Cases where Fastmash intentionally
differs record Fastmash's documented behavior instead. The
[differences page](https://fastmash.io/guide/differences.html) gives the
reasons.

```sh
cargo build --release --workspace   # candidate and corpus driver
target/release/fastmash-corpus --help
```

To continue after mismatches, add `--keep-going` to either corpus command in
the [quick start](#quick-start).

A run stops at the first mismatch and prints the case, the expected bytes and
the actual bytes. The cases give their input through a pipe. `--stdin-file` runs
those with ordinary input again with standard input as a regular file, against the same
expectations. Both modes need coverage: hash grouping applies to eligible files
and to eligible piped input in language locales, with different replay paths.
The frozen fixture and its provenance record stay byte-identical across platforms.
The unpublished Rust driver in `crates/corpus-driver/` executes the 2,857 ordinary
cases in both modes. Its default run also executes 22 directory-input and 51
closed-output-pipe cases, 72 full-output cases and 65 early commands with stdin
held open, plus 67 held-output observations and three acknowledged late-input
errors. Regular-file mode records why each other case belongs to the default
Rust run. Its `--keep-going` and `--evidence-dir` options retain every case's
disposition and outcome. CI runs this same driver on Linux, native macOS 15 and
26, and the executable installed from the native archive.
Pass the current package version with `--expected-version`, as shown above.
On macOS, the corpus driver uses a private full
filesystem for output faults and controlling-terminal job control for input
faults. The separate Rust command tests retain the native fault helpers below. `--evidence-dir` retains the executable and fixture hashes, per-case
dispositions, native observations and mismatches. Regular-file mode records the
transport cases it leaves to the piped run, instead of silently excluding them.

### Compatibility cases

A change that affects observable behavior (output, a diagnostic, an exit
status) needs a matching expectation. For behavior that should match GNU
datamash, compare against a real `datamash` 1.9 and record what it does. For
an intended difference, update
[Differences from GNU datamash](https://fastmash.io/guide/differences.html)
in the same pull request.

### Numerical checks

Fastmash promises identical numerical results across machines, so
arithmetic changes get extra scrutiny:

- Arithmetic primitives are tested against independently computed,
  high-precision reference values.
- `log` and `exp` results are checked against an independent
  arbitrary-precision library (MPFR), with emphasis on inputs whose results lie
  close to a rounding boundary.
- Numerical rules are versioned together. A change to any numerical output
  is deliberate, reviewed and listed in the changelog, never silent.

The native release workspace run includes every retained `v3` primitive and
exact-helper row in `crates/cli/src/portable_numerics/testdata/`, the exact conversion
tests, and the independent MPFR logarithm/exponential challenge and range-boundary
fixtures in the CLI. `record_separators::reproducibility` executes representative
portable expectations through the command itself, including extreme exponents,
ordered numerical calculations and fixed random vectors. The installed command
run repeats those CLI expectations. No host GNU result replaces a fixture or
changes the `portable-binary80-v4` profile. V4 retains these v3 arithmetic
fixtures unchanged and advances locale collation to ICU4X 2.4. The seeded
Group-order regression separately checks the resulting numerical selection.
Generating new MPFR reference data and
running optional reference-host measurements are separate from consuming these
already retained independent fixtures.

The binary's conversion tests also compile the locale generator's exact Rust
fixture against the real profile type. Locale-tool tests compare emitted source
with that same fixture without depending on the application.

### Benchmarks

Performance claims come from **representative jobs**: real and synthetic
datasets with the commands people run on them, grouped into **job families**
such as decimal sums, quantiles and grouped text. Each job is timed for GNU
datamash 1.9, the previous Fastmash build and the candidate, on the same host,
alternating runs to reduce noise.

A performance change is accepted when it is faster on its target jobs and no
existing job becomes materially slower (the **predecessor guards**). See the
[benchmark method](https://fastmash.io/benchmarks/method.html) for datasets,
margins and hardware.

## Locale tools

Dependency updates must preserve the independent Unicode 15 reference behavior
unless that reference is deliberately migrated. The exact pins live in the
[locale-tool manifest](crates/locale-tools/Cargo.toml). New casing changes mixed
strings containing U+019B or U+0264, and newer properties assign previously
unassigned characters such as U+1C89.

Production `icu_collator` and data updates need locale-order verification. They
determine sort keys, while the ordinary corpus covers only part of the supported
alphabets. Use the production-upgrade comparison described below.

For locale tooling checks, run:

```sh
cargo test --release -p fastmash-locale-tools
```

Portable fixtures cover numeric generation, comparison plans, stderr byte
normalization, collation-table projection, fixed digit and punctuation word lists,
output-order comparison and collation reports. Retained report bytes and partial
verification history are preserved, including all historical differences. Collation
verification updates accept the original producer's format and refuse unsupported
prior fields or record order. Unix tests exercise comparison
execution and both command interfaces with fixed local fixtures. Linux/glibc
also exercises the numeric generator with the installed POSIX locale and an
invalid locale. Numeric generation and comparison use the Rust tools. The
collation generation and comparison commands below use independent native
references and pinned Unicode data.

Build the compiled locale tree with the reference's `localedef --no-archive`, using its
`SUPPORTED` list. Include each UTF-8 entry without a modifier under its listed
name, keeping names without a codeset suffix bare. Include every modifier entry,
even if it lists another character set, compiled with UTF-8 under
`NAME.UTF-8@MODIFIER`. Its generated table key remains `NAME@MODIFIER`. Keep the
modifier after the codeset suffix and do not replace it with its base locale,
since their numeric rules can differ.

For example, compile a modifier with:

```sh
localedef --no-archive -i nan_TW@latin -f UTF-8 /path/to/compiled-locales/nan_TW.UTF-8@latin
```

To generate numeric JSON and Rust source from the compiled locale tree, run:

```sh
cargo run --release -p fastmash-locale-tools --bin fastmash-generate-numeric-locales -- \
  --ldd /path/to/reference/bin/ldd --locale /path/to/reference/bin/locale \
  --uname /path/to/reference/bin/uname -- /path/to/compiled-locales \
  /tmp/fastmash-numeric.json /tmp/fastmash-numeric.rs
```

Run in the identified reference environment with its matching glibc tools and
compiled locale data. The generator queries native tools rather than the
product's built-in tables, so the host's default locale data is not a substitute
for that reference.
Use fresh output paths and keep the generated files separate from the committed
tables until their data and behavior have been checked.

The numeric comparator accepts explicit candidate and reference executables,
compiled locale data and the numeric JSON. By default it checks one locale for
each distinct combination of decimal separator, thousands separator and grouping
rules. Each run retains raw evidence in a new directory.

```sh
cargo run --release -p fastmash-locale-tools --bin fastmash-compare-numeric-locales -- \
  --evidence /tmp/fastmash-numeric-comparison -- /path/to/fastmash \
  /path/to/reference /path/to/compiled-locales data/locales/glibc-lc-numeric.json
```

Run the comparison in the same reference environment. Check its options with:

```sh
cargo run --release -p fastmash-locale-tools --bin fastmash-compare-numeric-locales -- --help
```

To regenerate collation candidates, first query the independently installed
ICU 78 reference with the [separate development tool](https://github.com/pederbe/fastmash/blob/main/tools/icu-exemplars/README.md).
Then probe an identified GNU sort with the matching compiled glibc locale tree:

```sh
cargo run --locked --manifest-path tools/icu-exemplars/Cargo.toml --target-dir target -- \
  data/locales/glibc-lc-numeric.json /tmp/fastmash-icu-exemplars.json
cargo run --release -p fastmash-locale-tools --bin fastmash-generate-collation-candidates -- \
  --evidence /tmp/fastmash-candidate-evidence -- \
  data/locales/glibc-lc-numeric.json /tmp/fastmash-icu-exemplars.json \
  /path/to/gnu-sort /path/to/compiled-locales /tmp/fastmash-candidates.json
```

The files and evidence directory must be new. The exemplar snapshot must identify
ICU 78 and contain exactly the numeric reference's locale names. GNU sort receives
`a` then `A` through a pipe, the literal locale name followed by `.UTF-8`, and
only `PATH=/usr/bin:/bin`, `LC_ALL`, `LOCPATH` and `TZ=UTC` in its environment.
Each probe has the retained 300-second budget. Arguments, input, output and
wait receipts remain in the private evidence directory. Failed probes,
diagnostics and unexpected output stop generation rather than guessing case
order. Successful output preserves the retained candidate JSON layout.

To generate glibc's treatment of characters apart from letters, use the
identified reference's GNU sort, glibc locale command, compiled locale tree and
`iso14651_t1_common` source:

```sh
cargo run --release -p fastmash-locale-tools --bin fastmash-generate-glibc-collation -- \
  --evidence /tmp/fastmash-glibc-captures -- /path/to/gnu-sort \
  /path/to/reference/bin/locale /path/to/compiled-locales \
  /path/to/reference/iso14651_t1_common /tmp/fastmash-glibc.json /tmp/fastmash-glibc.rs
```

Both output files and the capture directory must be new. The command probes the
sorting locales compiled from `crates/cli/src/collation_locales.rs`. Use repeated
`--locale NAME` options for a qualification subset. A subset's common character
ranges describe only those selected locales, so keep its output separate from
the complete table. Each locale must load as UTF-8 without diagnostics. Only
`LC_COLLATE` changes, with all other locale categories set to `C`.

The command reads the source's ignorable character order and named contractions.
Pinned independent Unicode 16.0.0 data supplies canonical decompositions, names,
and letter and number categories. Stable GNU sort comparisons in both input
orders distinguish ties from unequal strings. NUL records preserve tabs and
newlines in probe strings. Every native batch retains its arguments, input,
output and wait receipt, with a 300-second execution budget. Missing locales,
failed comparisons, inconsistent observations and values that cannot fit the
Rust table's types stop generation. The JSON preserves source hashes and the
retained layout. The Rust header names the new generator. Review generated
candidates before changing any committed table.

To project the retained collation verification data into a new Rust file, run:

```sh
cargo run --release -p fastmash-locale-tools --bin fastmash-generate-collation-table -- \
  data/locales/collation-verification.json /tmp/fastmash-collation.rs
```

The output must not already exist. `--variant N` selects each locale's candidate
at the signed index `N` from `data/locales/collation-candidates.json` instead. Negative
indices count from the end of each locale's list. This command projects supplied
data without probing a native collator or updating a product table.

To verify a candidate's alphabet, digits and script blocks, first project the
selected variant with `fastmash-generate-collation-table --variant N` and build a
separate measurement executable using that table. Then run:

```sh
cargo run --release -p fastmash-locale-tools --bin fastmash-verify-collation-locales -- \
  --variant 0 --evidence /tmp/fastmash-verification-captures \
  --prior data/locales/collation-verification.json --locale en_US -- \
  data/locales/collation-candidates.json /path/to/measurement-fastmash \
  /path/to/reference /path/to/gnu-sort /path/to/compiled-locales \
  /tmp/fastmash-verification.json
```

Use the same variant for projection, the measurement build and verification.
The verifier records the supplied variant without changing the executable's
compiled table. Omit `--locale` to check every candidate locale. The verifier
also checks `en_US` as the baseline, preserves prior variant history, and selects
each locale's first verified candidate in the completed report. Word planning
uses the retained independent Unicode 15.0.0 data, distinct from the glibc
generator's Unicode 16.0.0 decomposition data. Native ordering differences remain
report observations. Capture or input failures leave partial evidence and no
completed report. The report and capture paths must be new.

For a production ICU upgrade, select the currently advertised final tags from
the retained verification data and compare both the baseline and updated
executables against the same native reference. The
[ICU4X 2.4 qualification](https://github.com/pederbe/fastmash/blob/main/data/locales/icu4x-2.4-qualification.json)
records identical streams and exit statuses across 6,014 cases in all 194
advertised locales. Select GNU sort explicitly and record its version. Ubuntu
26.04's default `sort` is uutils, while `gnusort` is GNU sort. This is bounded
upgrade evidence, not a claim that every Unicode string has unchanged ordering.

To compare the fixed punctuation workload against an identified native reference,
use explicit executables, GNU sort and matching compiled locale data:

```sh
cargo run --release -p fastmash-locale-tools --bin fastmash-compare-collation-punctuation -- \
  --evidence /tmp/fastmash-punctuation-evidence --locale en_US --locale tk_TM -- \
  data/locales/collation-verification.json /path/to/fastmash /path/to/reference \
  /path/to/gnu-sort /path/to/compiled-locales /tmp/fastmash-punctuation.json
```

Both the report file and evidence directory must be new. Without `--locale`, the
command selects every verification entry with a nonempty final tag. Repeated
selections form a subset in the source's sorted name order. Names are kept
literally and receive the original `.UTF-8` suffix. Each candidate and reference
invocation receives all 1,983 punctuation words through a pipe, with a 300-second
execution budget and the existing cleanup reserve. Raw arguments, environment,
input, output, delivery and wait receipts remain in the private evidence directory.

The command prints the existing punctuation summary and writes its report format.
Order differences and native nonzero statuses remain report observations and do
not make a completed report a command failure. Spawn, transport and strict
first-field UTF-8 decoding errors stop the run with partial evidence and no
completed report. Successful stderr is retained without rejecting the result.
This command covers fixed punctuation only. Use the verifier above for letters,
digits and script blocks.

## Supported test environment

| | |
| --- | --- |
| OS | Linux with glibc, or WSL2 |
| Kernel | A supported Linux kernel with native signals and temporary-file support |
| Tools | Latest stable Rust, Python 3.10 or later for website checks |
| Temporary storage | A writable disk-backed `TMPDIR`, such as ext4 |

Under WSL, keep the checkout and `TMPDIR` on the Linux filesystem rather than a
Windows drive: tests are much faster there.

<a id="native-apple-silicon-development-gate"></a>

## Native macOS development gate

`macos.yml` requires actual `Darwin`, `arm64`, the expected macOS major version
and the `aarch64-apple-darwin` compiler host. Both `macos-15` and `macos-26` run
formatting, warnings-denied Clippy and the complete applicable release workspace
tests. Pull requests run all 3,137 frozen cases with piped input plus the
ordinary-input cases with regular-file input against the installed archive on
both systems. Manual and release qualification also run both corpus modes
against the source-built executable, as do calls with installation checks
disabled. Successful version actions use the explicit development version. Their error and transport expectations stay frozen.

The workspace builds the Rust test tools used by these gates. To run the same
gate locally on a supported native Mac, use this Bash block:

```bash
bash -c '
set -euo pipefail
export MACOSX_DEPLOYMENT_TARGET=15.0
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --locked --manifest-path release/publication-test-server/Cargo.toml --target-dir target --bins
cargo test --release --workspace --locked
cargo build --release --workspace --locked
version=$(cargo pkgid -p fastmash)
version=${version##*@}
target/release/fastmash-corpus --binary target/release/fastmash --expected-version "$version"
target/release/fastmash-corpus --binary target/release/fastmash --expected-version "$version" --stdin-file
'
```

The fixture's stdout and exit-status expectations apply unchanged on macOS.
These named dispositions adapt observation or diagnostics only:

| Mechanism or frozen case | Native disposition |
| --- | --- |
| Rust full-stream tests and all 72 `io=full` corpus cases | Shared Rust test support uses a private 8 MiB HFS+ image filled to real `ENOSPC`. Actual executable controls calibrate selected and unselected streams, with empty-sink checks before and after each case. Tests verify destination facts and owned-image cleanup. Corpus evidence retains these receipts. Linux uses `/dev/full`. |
| `grouping-next:read-error`, `grouping-next:read-error-header`, `paired-private:grouped-read-error-after-result` | The corpus driver observes the frozen visible completed-group acknowledgement, stops the candidate, reclaims the controlling terminal foreground and resumes it. The next read produces real `EIO` without wake bytes on both platforms. Final stdout, stderr and status 1 stay frozen. |
| `sorting/header-empty`, `sorting/header-only-comments`. Command cases in `record_separators::record_intake` and `weighted_mean` | Native sorting on Linux and macOS reports exactly `fastmash: missing input header for named grouping key`, with empty stdout and status 1. It emits no full warning because the data phase has not begun. The fixture remains frozen. Only these two named corpus diagnostics are adapted. |
| Paired-operation composition in `weighted_mean` | Both platforms check the native Sort route and identical report bytes. |
| `grouping-reference-r2:held-flush-pipe`, `grouping-reference-r2:held-flush-pipe-header`, `output-header-lifecycle:held-8192`, `header-writer-reference:pipe-large` | The held prefix follows the actual destination's `fstat` block size, capped at 8,192 bytes, with a zero size using 8,192. Prefix bytes are derived from the frozen output and the known pre-EOF output, rather than candidate output. The destination facts are retained. Final stdout, status, live held process and terminal line buffering remain checked. |
| `/usr/bin/timeout` in shared direct-command helpers | A fresh Rust launcher arms a native alarm before executing the command, without a GNU utility dependency. Linux keeps its existing timeout wrapper. |
| Linux temporary-root and PTY metadata assumptions | Native helpers use private temporary directories and native descriptor metadata. Raw terminal flags and actual terminal behavior remain checked. |
| Spill unit tests `exhausted_merge_inputs_are_released_before_the_merge_ends`, `streaming_merge_and_truncated_runs_report_failures`, `full_fan_in_initialization_and_partial_consumer_failures_propagate` | Native `fstat` identity checks verify early descriptor release. Linux retains `/dev/full`; Darwin uses a read-only `/dev/null` descriptor and its native `EBADF` to check immediate spill-write and buffered final-flush error propagation. Native CLI tests separately check calibrated `ENOSPC`. |

The following exclusions are specific to Linux mechanisms. They remain in the
Linux gate. Generic suites are not disabled wholesale on macOS:

| Test or component | Reason and native coverage |
| --- | --- |
| `grouping::native_variable_allocation_refusal_is_explicit`; `text_summaries::text_allocation_failure_is_explicit`; `record_separators::transpose::transpose_allocation_failure_is_explicit_and_has_no_output`; `record_separators::crosstab::crosstab_allocation_failure_is_explicit` | These faults depend on Linux address-space enforcement and calibrated small glibc process limits. Darwin address-space limits do not provide that fault. Checked-allocation unit fixtures, growable command tests and native spill refusal/error paths still run. These particular real allocation-failure thresholds remain Linux evidence. |
| `grouping::language_sort_completes_under_an_address_space_limit` | The workload verifies correct completion under Linux `RLIMIT_AS`. macOS uses its documented conservative initial chunk target when Linux memory facts are unavailable. Explicit small targets, language sorting and spill remain tested natively. |
| `text_summaries::text_final_output_is_written_without_a_second_copy` | Its calibrated 32 MiB address-space allowance is a Linux observation. The native test still checks the full large output. It does not claim that Linux allocation threshold on Darwin. |
| Ignored `quantiles` tests `growth_and_sort_scratch_exhaustion_are_reported`, `percentile_and_trim_allocation_failures`, `robust_allocation_failures`, `dedup_allocation_failure_and_duplicate_heavy_stream` | These opt-in Linux installed-binary tests require the calibrated address-space fault. Ordinary quantiles, robust operations, sample growth and output faults remain in the native run. |
| Other existing ignored named-reference, retained-dataset, locale-generation and timing tests | Their explicit reference, dataset or measurement prerequisites remain unchanged on both platforms. The retained workspace inventory and result log name them and their reasons. Native GNU comparisons are recorded separately, and cannot redefine portable expectations. |

Native command tests cover sorted calculations and duplicate removal, bad
`TMPDIR`, interrupted anonymous Spill, long headers, separator bytes, closed
pipes and inherited cancellation signals. `diagnostic_color` checks native
failure styling. Archive and installed-command checks verify the single
executable, including upgrades from earlier two-executable installations.
`native_rmdup` covers C-locale aliases, file and piped input, retained record
bytes, case-folded ordering with exact duplicate equality, named and positional
keys, second-header handling, comments, annotated input, whitespace and NUL
records. Its commands run with only `fastmash` installed. `native_sort` retains
actual Spill, read-failure and cancellation coverage.

After both source gates pass, one macOS 15 job builds the checksummed development
archive with a macOS 15 deployment target. Both installation jobs download those
same bytes, execute the documented method outside the source checkout, and check
checksum/download failure preservation. They run both corpus modes and the
ordinary CLI suites through the installed executable, with explicit executable
overrides. The existing opt-in prepared quantile headers, wide sorted headers
and migration-example tests also run because their installed-binary prerequisite
is then available. The hosted comparison example records exact candidate and GNU
identities, output eligibility, seven alternating samples and observed variation.
Its GNU installation serves this comparison only. Installation itself requires
neither Rust nor GNU coreutils.

Evidence lives under the runner's temporary directory and is retained as CI
artifacts: source revision, actual OS, compiler and flags, manifests, frozen
fixture hashes, native helper hashes, binary/archive hashes, test inventories,
logs, per-case dispositions and hosted comparison data. The checkout stays clean
for archive provenance. A prepared workflow or an Apple-target compile check is
not native runtime evidence, release qualification or a performance claim.

## Native Windows command validation

Native development checks use Windows 11 x64, stable Rust's
`x86_64-pc-windows-msvc` target, the Visual Studio C++ build tools and PowerShell
7.4 or later. Native release archive qualification follows [ADR 0022](docs/src/adr/0022-windows-release-delivery.md) and the [Windows release workflow](RELEASING.md#windows-archives).
Windows users should continue using WSL2 until that work is complete.

Run the product and driver checks from native PowerShell:

```powershell
cargo clippy -p fastmash --bin fastmash --test windows_backend --test windows_console -p fastmash-corpus-driver --bins --test windows_driver --test windows_powershell --locked -- -D warnings
cargo build --release -p fastmash -p fastmash-corpus-driver --bins --locked
cargo test --release -p fastmash --bin fastmash --test windows_backend --test windows_console --locked
cargo test --release -p fastmash-corpus-driver --lib --test windows_driver --locked
```

The command corpus runs through the same `fastmash-corpus.exe` interface as on
Linux and macOS. Its default Windows run checks 3,088 cases and regular-file
input checks 2,843. Both account for all 3,137 frozen IDs. Fourteen raw Unix-byte
argument cases, 32 Unix PTY cases and three POSIX job-control input failures have
explicit exclusions. They do not count as passing Windows tests. The native
console tests exercise actual ConPTY Unicode output across application-buffer
boundaries, header delivery before input EOF and automatic color, including
`NO_COLOR`. Shared unit tests cover
synthetic read, write, flush and close failures using native error meanings.
The [driver guide](crates/corpus-driver/README.md#windows-transports) lists
transport differences and evidence.

The full-output corpus needs a private mounted test volume through
`FASTMASH_TEST_FULL_VOLUME`. The setup and cleanup in
[Windows CI](.github/workflows/ci.yml) use
[windows-volume.ps1](.github/scripts/windows-volume.ps1) to create a disposable
64 MiB NTFS image. Creating and removing it requires administrator rights.
Candidate validation on Windows 11 runs as an ordinary user. Never point a
full-output run at a volume containing useful data.

The ignored `windows_powershell` integration test requires `FASTMASH_TEST_BINARY`,
`FASTMASH_PWSH_74` and `FASTMASH_PWSH_CURRENT`, each naming an executable.
[windows-powershell.ps1](.github/scripts/windows-powershell.ps1) prepares the two
checksum-verified portable shells used in CI. Run the workflow checks with
`cargo test --release -p fastmash-corpus-driver --test windows_powershell --locked -- --ignored`.
They check raw file input and native pipelines separately from text pipelines,
quoting, literal special characters in paths, inherited delayed expansion,
explicit numeric locale and exit propagation. Use PowerShell 7.4 or later for
byte-preserving native stdout redirection. A PowerShell string pipeline supplies
encoded text and can change line endings.

For exact-archive qualification, set `FASTMASH_TEST_BINARY` to the admitted
installed `fastmash.exe` before running `windows_backend`, `windows_console`,
`windows_powershell` and both corpus modes. The corpus driver and console helper
remain development tools built from that source. They are not placed in the
archive. The Windows installation workflow retains the independent build files,
installed hashes, corpus dispositions and shell/console receipts.

The focused backend tests also cover binary streams, Unicode paths, file/pipe
grouping, wrong-access and broken-pipe errors, unpaired UTF-16 refusal, forced
spill and temporary-storage cleanup. Inherited original standard handles remain
open until process cleanup. See
[ADR 0021](docs/src/adr/0021-windows-development-backend.md) for that ownership
boundary. Unix descriptor, signal, resource-limit and terminal-job-control
fixtures stay on Unix. Hosted Windows checks do not replace Windows 11
validation for changes to this backend.

## Website checks

Changes confined to `docs/` and Markdown files need the website build, local
link check, public-reference check and release-number check:

```sh
python3 -B scripts/check_public_references.py
cargo test --locked -p fastmash --test documentation
bash scripts/build_site.sh
lychee --offline --no-progress --fallback-extensions html --index-files index.html --root-dir docs/book docs/book
```

Set `MDBOOK` to an installed mdBook 0.5.4 to reuse it.

User documentation describes the current release, so the release-number check
fails when the README, a user page of the book or `install.sh` names a
Fastmash release. Reword the sentence so it stays true after the next release.

The landing-page browser tests cover initial loading with a delayed script,
installation tabs, clipboard fallback, scroll entrances, the motion pause
control, reduced motion and access to every installation command without
JavaScript. They use Puppeteer from the existing
diagram tooling and its installed Chrome browser. For setup, see
[the demo tooling](https://github.com/pederbe/fastmash/blob/main/scripts/demo/README.md).

For changes to website code, also run the browser checks:

```sh
npm run test:landing
npm run test:docs
```

Use mdBook 0.5.4, as pinned by `scripts/build_site.sh`. Rebuild the book before
running the site builder again, since the builder transforms the generated HTML.

The KaTeX and lodash-es overrides in `package.json` select patched releases
excluded by the diagram tool's dependency ranges. Keep compatible ranges and
remove overrides when the upstream tree resolves patched versions without them.

Website-only changes use the website build, link checks, browser checks and
preview rendering instead of the application, profiling or native installation
suites. This includes `docs/**`, `site/**`, demo sources, maintained website
scripts, npm manifests and `wrangler.jsonc`. Root Markdown files included in the
book also select browser checks. These cover both the landing
page and generated documentation. Rendering checks exercise the benchmark chart,
the six demo milestones and link preview, while a Wrangler dry run validates the
static-site configuration without uploading it. Checks do not replace assets.

Mixed application changes, installation scripts and unrelated scripts retain
application checks. Manual CI runs retain full coverage.

## Continuous integration

The [classifier](.github/scripts/ci-scope.sh) identifies changed files and
affected packages. The [shared planner](.github/scripts/check_plan.rs) selects
jobs and steps for both local checks and the [CI workflow](.github/workflows/ci.yml).
Edit [the shared commands](scripts/check-commands.sh) to change how a check runs
in both places. The workflows supply runner setup, platform targets and evidence
locations. GitHub uses pinned actions for cargo-deny and lychee.
Every PR runs the selector tests before classifying changes. They compare local
commands with the PR plan and check how workflows use the shared commands.
Run them separately with `bash scripts/check-commands.sh selector`.
The required CI check verifies that these tests passed and compares job
results with the plan.
Use its manual dispatch when a workflow change needs application or platform
execution beyond the automatically selected tooling checks. Current triggers,
schedules and job dependencies live in [the workflows](.github/workflows).

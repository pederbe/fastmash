# Changelog

All notable changes to Fastmash are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Fastmash uses
[Semantic Versioning](https://semver.org/). Before 1.0, a minor version (0.x)
may include incompatible changes. New entries mark these **Breaking** and link
to the pull request for details.

A change to any numerical output is always listed, together with the
numerical profile version that introduced it.

## [Unreleased]

## [0.7.4] - 2026-12-08

### Dependencies

- Update dependency hotpath to v0.33.2 ([#291](https://github.com/pederbe/fastmash/pull/291))
- Update icu_collator, release-plz/action, taiki-e/install-action, wrangler ([#294](https://github.com/pederbe/fastmash/pull/294))
- Update rust crate memchr to 2.8.4 ([#297](https://github.com/pederbe/fastmash/pull/297))
- Update hotpath, serde_json, taiki-e/install-action ([#298](https://github.com/pederbe/fastmash/pull/298))
- Update getrandom, serde_json, wrangler ([#299](https://github.com/pederbe/fastmash/pull/299))


## [0.7.3] - 2026-12-02

### Dependencies

- Update daily dependencies ([#282](https://github.com/pederbe/fastmash/pull/282))
- Update dependency hotpath to v0.33.1 ([#286](https://github.com/pederbe/fastmash/pull/286))

### Documentation

- Make landing page speed copy direct ([#284](https://github.com/pederbe/fastmash/pull/284))


## [0.7.2] - 2026-11-24

### Dependencies

- Update daily dependencies ([#272](https://github.com/pederbe/fastmash/pull/272))
- Update dependency hotpath to v0.33.0 ([#279](https://github.com/pederbe/fastmash/pull/279))


## [0.7.1] - 2026-11-17

### Dependencies

- Update daily dependencies ([#270](https://github.com/pederbe/fastmash/pull/270))

### Documentation

- Keep platform lists out of page descriptions ([#264](https://github.com/pederbe/fastmash/pull/264))
- Refresh benchmarks and remove old-release guidance ([#265](https://github.com/pederbe/fastmash/pull/265))
- Simplify manual archive installation ([#266](https://github.com/pederbe/fastmash/pull/266))
- Simplify standalone package downloads ([#267](https://github.com/pederbe/fastmash/pull/267))


## [0.7.0] - 2026-11-15

### Added

- Run natively on Windows 11 x64, with PowerShell 7.4+ file and pipeline
  workflows ([#259](https://github.com/pederbe/fastmash/pull/259),
  [#260](https://github.com/pederbe/fastmash/pull/260)).
- Install prebuilt Windows archives without a Rust compiler or a separate
  Visual C++ runtime installation ([#261](https://github.com/pederbe/fastmash/pull/261)).

### Dependencies

- Update Unix I/O and optional profiling dependencies
  ([#258](https://github.com/pederbe/fastmash/pull/258)).

### Documentation

- Add Windows installation, file input, pipelines and exit-status examples to
  the shared quick start ([#262](https://github.com/pederbe/fastmash/pull/262)).

## [0.6.0] - 2026-11-14

### Removed

- **Breaking:** The quick installer always installs the latest release and
  ignores `FASTMASH_VERSION`. To install an earlier version, download its archive
  or package from the releases page ([#232](https://github.com/pederbe/fastmash/pull/232)).
- **Breaking:** cargo-binstall stops when a published binary is unavailable.
  Use `cargo install fastmash --locked` for an intentional source build
  ([#236](https://github.com/pederbe/fastmash/pull/236)).

### Added

- Deliver static Linux binaries that run on glibc and musl distributions,
  including Alpine ([#228](https://github.com/pederbe/fastmash/pull/228)).

### Changed

- Publish only the `fastmash` Cargo package, with the former helper crates
  included as private modules. Cargo installation, command behavior and the
  Numerical profile are unchanged. Previously published helper versions remain
  available ([#254](https://github.com/pederbe/fastmash/pull/254)).

### Fixed

- Clarify CLI diagnostics and recovery hints ([#220](https://github.com/pederbe/fastmash/pull/220))
- Avoid unnecessary native startup refusals ([#225](https://github.com/pederbe/fastmash/pull/225))
- Restore local Arch binary package installation ([#237](https://github.com/pederbe/fastmash/pull/237))
- Clarify CLI recovery hints and help examples ([#239](https://github.com/pederbe/fastmash/pull/239))
- Clarify reports, recovery messages and usage examples ([#241](https://github.com/pederbe/fastmash/pull/241))

### Performance

- Cache repeated long language keys within sort memory budgets ([#240](https://github.com/pederbe/fastmash/pull/240))
- Optimize Linux releases with checked profile training ([#243](https://github.com/pederbe/fastmash/pull/243))

### Dependencies

- Update daily dependencies ([#222](https://github.com/pederbe/fastmash/pull/222))

### Documentation

- Make guides and decision records easier to use ([#218](https://github.com/pederbe/fastmash/pull/218))
- Clarify CLI help and current command support ([#219](https://github.com/pederbe/fastmash/pull/219))
- Finish latest-release installation guidance ([#233](https://github.com/pederbe/fastmash/pull/233))
- Restore punctuation before profiling commands ([#245](https://github.com/pederbe/fastmash/pull/245))
- Keep design decisions in the repository ([#249](https://github.com/pederbe/fastmash/pull/249))
- Focus contribution templates and release notes ([#248](https://github.com/pederbe/fastmash/pull/248))
- Focus contributor guides on actionable tasks ([#251](https://github.com/pederbe/fastmash/pull/251))

[Full comparison](https://github.com/pederbe/fastmash/compare/v0.5.0...v0.6.0)

## [0.5.0] - 2026-11-09

### Added

- Style terminal results and health reports ([#211](https://github.com/pederbe/fastmash/pull/211))

### Performance

- Speed up large grouped moment and paired calculations ([#209](https://github.com/pederbe/fastmash/pull/209))

### Development

- Isolate executable and script creation in native, locale, installation,
  publication and corpus tests to prevent intermittent "Text file busy"
  failures during parallel launches.

- Duplicate-removal test failures retain the input-write error, child status,
  output and active case details when the child closes its input early.

### Changed

- Style terminal calculations, Top-N selection and readable health reports with
  colored headings, aligned results and status symbols. Files and pipes retain
  their existing plain output, including when color is forced. Numerical values
  and their formatting are unchanged.

- Use plain Linux and macOS names throughout the README, website and
  documentation. Supported build targets are unchanged.

- cargo-binstall no longer falls back to third-party QuickInstall builds, and
  each release checks that it installs the published executables on Linux and macOS.

- Homebrew installs the tested release downloads on Linux and macOS instead of
  rebuilding Fastmash into separate packages. Existing users receive the change
  through `brew upgrade`. The installation guide leads with apt, dnf and Homebrew.

[Full comparison](https://github.com/pederbe/fastmash/compare/v0.4.0...v0.5.0)

## [0.4.0] - 2026-11-02

### Development

- Development and release builds follow stable Rust. Release archives record
  the actual build tools instead of requiring an old compiler and manually
  synchronized downloads.

### Fixed

- The installation guide's cargo-binstall command for macOS names the crate
  before `--bin fastmash`, which cargo-binstall otherwise rejects.

- Keep repository RPM signatures compatible with AlmaLinux 8.

### Changed

- Reduce record copying in ungrouped ordinary-text calculations without
  `--full` or per-row operations.

- Source builds use the latest stable Rust. The Rust 1.88 minimum compiler
  promise and its dedicated compatibility checks have been removed.

- Use built-in stable sorting for sorted `rmdup` in every supported locale.
  Fastmash now builds and installs as one executable on Linux and macOS,
  without the system `sort` or a Sort supervisor. Complete retained records,
  duplicate-key equality and the Numerical profile are preserved. Input and
  storage failures use Fastmash's own diagnostics. Records that repeat an
  earlier record's key are skipped as they are read, so inputs with many
  duplicates sort fewer records and spill less.

- Use built-in sorting for every sorted calculation in the C locales, including
  mixed calculations, other means, higher moments, normality tests, paired
  statistics and `rand`, without requiring the system `sort` or Sort supervisor.
  Stable contribution order and the Numerical profile are preserved. Other
  means, higher moments, normality tests and paired statistics grouped by one
  key prepare records on several threads. On Linux, large numerical sorts can
  merge spilled records and calculate in parallel within the configured thread
  limits, and under a cgroup memory limit write their runs back to storage as
  they go. Sorted `rmdup` now reports its route under `FASTMASH_SORT_TRACE`.

- cargo-binstall no longer falls back to third-party QuickInstall builds, and
  each release checks that it installs the published executables on Linux
  x86-64 and Apple Silicon macOS.

- Homebrew installs prebuilt bottles that follow each release within a day, and
  the installation guide now leads with apt, dnf and Homebrew.

[Full comparison](https://github.com/pederbe/fastmash/compare/v0.3.0...v0.4.0)

## [0.3.0] - 2026-10-26

### Added

- Optional local timing, allocation and CPU profiling with reproducible Command
  jobs and separate static reports, plus Callgrind instruction counts on Linux.
  Ordinary builds keep profiling disabled.

- Signed apt and dnf repositories at `packages.fastmash.io`, with package-manager
  updates on Linux. Installation, upgrade from 0.1.0 to 0.2.0 and removal
  are verified on Debian 12, Ubuntu 24.04 and AlmaLinux 8.

### Fixed

- Refuse safely when the operating system denies the runtime signal-mask query.

- Prepare apt and dnf repository updates without replacing metadata that
  clients are still reading, using retained apt By-Hash indexes and signed
  dnf snapshots.

### Changed

- Animate the website's landing page with scroll entrances, a breathing hero
  glow and a pulsing terminal halo. Decorative motion runs only in view, a
  button pauses it, and reduced-motion settings keep the page static.

- Under a cgroup memory limit, let each built-in sort and hash grouping grow
  to half of what is free there, with growth shared among running Fastmash
  processes instead of one share per processor. Sorts and hash grouping now
  start at 16 MiB and check the limit before taking 64 MiB. A lone sort in a
  container or service with a memory limit of about 200 MiB or more spills
  less often, and sorts started beside it spill instead of running out of
  memory. Under smaller limits a sort may spill from 16 MiB chunks. Output is
  unchanged.

- Reduce decoding work for long quoted CSV fields while preserving strict
  validation and original error locations.

- Speed up plain-number conversion in CSV calculations and reduce sorting work
  and memory for already ordered numerical samples, preserving numerical results.

- Advance the Numerical profile to `portable-binary80-v4` with ICU4X 2.4's
  Unicode 18 and CLDR 49 collation. Updated Group ordering can change seeded
  `rand` selections. Arithmetic, conversion and the random sequence retain
  their v3 rules.

- Use checked Rust storage for numerical workspaces, sorted records and spill
  buffers, with safe decimal division and x86-64 cache hints. The v3 arithmetic
  rules inherited by v4 are preserved.

### Development

- Move regression, locale-reference, installation and publication tools to Rust,
  and improve native fault fixtures and cleanup.

[Full comparison](https://github.com/pederbe/fastmash/compare/v0.2.0...v0.3.0)

## [0.2.0] - 2026-10-12

### Added

- Homebrew installation on Linux through `pederbe/tap/fastmash`,
  with both executables, license notices and installed system-sort checks.
  Source recipes for Nix and Fedora are also prepared; their repository
  admission remains pending.
- Native macOS 15 and later, with built-in sorting and disk spill.
  Release archives include license notices, checksums and build provenance.
  Installation and command checks run against the same archive on macOS 15
  and 26 before and after release upload.

### Fixed

- Keep the website's installation panel stable during loading and defer its
  script, while retaining every installation command without JavaScript.
- Keep documentation code examples readable in light mode without JavaScript.

### Changed

- Native sorted calculations and sorted `rmdup` on Linux and macOS report
  missing named-key input headers and read failures themselves, without
  starting the system `sort` or Sort supervisor. Missing headers now use the
  native diagnostic on Linux; read errors take precedence, while a command
  containing `wmean` still succeeds without output at clean empty input.
- Give the documentation clearer headings and navigation, distinct example,
  table and diagram panels, and a card layout for the existing starting links.

## [0.1.0] - 2026-10-06

### Added

- The GNU datamash 1.9 command language on Linux and WSL2: aggregate
  statistics, grouping (`-g`, `groupby`) with optional sorting (`-s`),
  `crosstab`, field modes (`reverse`, `noop`), table modes (`check`,
  `transpose`, `rmdup`) and per-row operations (`cut`, rounding, binning,
  `getnum`, `base64`, checksums, path names).
- Named fields with input headers, generated output headers, custom field and
  output separators, whitespace splitting, NUL-terminated records, comment
  skipping, `--vnlog` input, missing-value removal (`--narm`), `--format` and
  `--round`.
- Strict quoted CSV input and output, selected independently with `--csv-in`
  and `--csv-out`, or together with `--csv`. Aggregate and per-row reports,
  grouping, headers and full copied fields retain decoded field boundaries;
  sorted CSV uses checked in-process storage with disk spill.
- Custom output labels with `--result-name=INDEX:NAME` for calculated columns,
  including dataset comparison's before, after and change columns.
- Table health inspection with bounded examples and readable or versioned TSV
  reports. Supplied type, presence and width rules can fail validation while
  inferred findings remain advisory. Health accepts ordinary delimited text.
- `top:N FIELD` and `bottom:N FIELD`: highest or lowest complete records,
  globally or per group, with stable original-input ties, explicit headers,
  text/CSV input and output, and sorted spill support.
- `wmean VALUE:WEIGHT` with finite nonnegative contribution weights, complete-pair
  missing-value removal, headers, grouping and checked binary80 range limits.
- `compare BEFORE AFTER`: numerical summaries aligned by complete keys, signed
  differences and percentage changes, optional change ranking, independent
  header binding and text/CSV formats. Both inputs finish before report output.
- Structured help and stream-specific terminal color for help, failure prefixes
  and readable health reports, with `--color=auto|always|never` and `--no-color`.
  Calculation data, CSV, health TSV and version output remain plain.
- Portable results: software 80-bit arithmetic, independent of the CPU and
  the C math library, with identical results on every supported machine.
- Built-in locale rules from glibc 2.43, needing no installed locale data:
  numbers in every UTF-8 locale with a one-byte decimal separator, and
  sorting in 194 language locales checked against glibc.
- In-process sorting with disk spill; supervised use of the system `sort` for
  the remaining routes.
  Spill works on any writable `TMPDIR`, using anonymous files where the
  filesystem supports them and private unlinked files elsewhere (NFS, a
  container's `/tmp` before Linux 6.10).

### Differences from GNU datamash 1.9

See [Differences from GNU datamash](https://fastmash.io/guide/differences.html).

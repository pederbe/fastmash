# Project rules in brief

A compact summary of how to work on Fastmash, for contributors and the coding
tools they use. [CONTRIBUTING.md](CONTRIBUTING.md) is the full guide.

## Orientation

- Fastmash implements the GNU datamash command language in Rust for Linux,
  macOS 15 or later and Windows 11.
- Read [GLOSSARY.md](GLOSSARY.md) before naming anything. Use its terms in code,
  tests, comments and issues, and avoid the synonyms it lists under _Avoid_.
- Read [ARCHITECTURE.md](ARCHITECTURE.md) for the crates, the request pipeline
  and the design principles. Decisions are recorded in `docs/src/adr/`. If a
  proposal conflicts with a decision, name the decision and explain the conflict.
- The user guide in `docs/src/` describes promised behavior. Treat a mismatch
  between the guide and the code as a bug in one of them, and say which.

## Commands

For performance diagnosis or profiling setup, read [PROFILING.md](PROFILING.md)
before building or capturing a report. It defines the shared profiling workflow
and keeps diagnostic captures separate from acceptance measurements.

For documentation-only changes (`docs/**` and Markdown files), run the
[website checks](TESTING.md#website-checks). Application changes run the
[application checks](TESTING.md#quick-start). Changes to build or CI tooling
need checks of the affected tooling and workflow filters. Report any check
you could not run. On Windows, use WSL2 with the checkout on the Linux filesystem.

## Rules

1. **Do not change numerical output silently.** A change that can alter any
   printed number requires a new numerical profile version, independent
   verification and a changelog entry. If you are unsure whether a change
   affects numbers, assume it does and say so.
2. **Match GNU datamash by default.** For a compatibility question, check what
   GNU datamash 1.9 actually does. Intentional differences go in
   `docs/src/guide/differences.md` in the same change.
3. **Refuse rather than guess.** Unsupported conditions exit with status 77
   and a clear diagnostic. Errors in the command or input exit with status 1.
   Never replace a refusal with a best-effort result.
4. **Keep storage growable and checked.** Do not add new fixed caps on records,
   fields, groups or samples. Handle allocation failure as a refusal.
5. **Measure performance claims.** Do not claim a speedup without
   before-and-after measurements on the same host and build settings.
6. **Limit unsafe Rust** to audited startup and the two existing GNU Linux
   allocator calls documented in [CONTRIBUTING.md](CONTRIBUTING.md). Any
   extension requires a new maintainer decision. Explain soundness in a
   `// SAFETY:` comment and justify the change in the pull request.
7. **No new dependencies without justification**, and only with licenses
   compatible with `MIT OR Apache-2.0`.
8. **No GNU code.** Fastmash reimplements behavior. Do not copy, translate or
   paraphrase code from GNU datamash or other GPL sources. Describing
   observable behavior is fine.
9. **Never write "datamash" in identifiers, crate names or program messages.**
   Documentation may compare the two programs.
10. **Tests accompany changes.** A bug fix adds a test that fails without it.

## Pull requests

All changes enter `main` through a pull request. The maintainer uses a
`contrib/` branch in this repository; contributors use a branch in their fork.
Follow the development workflow in [CONTRIBUTING.md](CONTRIBUTING.md).

External contributors leave review and merging to the maintainer once CI passes.
Before closing a ticket, update its acceptance checklist and check whether its
parent can close.

Describe what changed, why, how it was tested, and any effect on output,
exit statuses, performance or documentation. Keep each pull request to one concern.

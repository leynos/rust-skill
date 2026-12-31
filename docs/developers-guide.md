# Developers' guide

This guide covers working on this repository: the Markdown skill catalogue, its
manifest gates, the Python test suite, and the Polonius compiler controls. It
does not cover using the skills; see [Users' guide](users-guide.md) for that.

## Prerequisites

- `uv`, for resolving and running the pinned `dev` dependency group.
- `mdtablefix` 0.6.1 or later on `PATH`, for `make fmt` and `make check-fmt`.
  Install it with `cargo binstall --no-confirm mdtablefix@0.6.1` or
  `cargo install --locked mdtablefix@0.6.1`.
- `markdownlint-cli2` and `nixie` on `PATH`. These are external tools, not
  Python dependencies, and the lint gates call them directly.
- `rustup` with `rustc` on `PATH` and `nightly-2026-08-27` installed. The
  `make test` target compiles Polonius controls with that pinned toolchain.

`pyproject.toml` sets `requires-python = ">=3.12"` and
`[tool.uv] package = false`: the repository is not an installable package, only
a source of validation tooling for the catalogue.

## Getting started

`uv.lock` is committed, so `uv run --group dev <tool>` resolves the pinned
versions of every `dev` dependency with no separate installation step. The
`dev` group supplies these packages:

- `pytest` — the test runner.
- `pyyaml` — parses `SKILL.md` frontmatter in the manifest tests, so the
  assertions inspect YAML values rather than raw text.
- `skills-ref` — validates a skill directory against the Agent Skills
  schema. It is pinned to a commit of the `agentskills` repository rather than
  to a release.
- `yamllint` — lints the YAML frontmatter of each `SKILL.md`.
- `ruff` — checks formatting for `tests` and `tools`.
- `mypy` — checks the two Polonius protocol modules with strict typing.

## The gates

The `Makefile` sets no `.DEFAULT_GOAL` and has no combined `check` target. Run
all four commit gates in order, sequentially rather than in parallel: the
`uv`-managed tools share a cache, and `make test` runs the compiler controls
before pytest.

```bash
make check-fmt
make lint
make typecheck
make test
```

| Target                         | What it does                                                   |
| ------------------------------ | -------------------------------------------------------------- |
| `make fmt`                     | Format Python and Markdown, then run `markdownlint-cli2 --fix` |
| `make check-fmt`               | Check Python with `ruff` and Markdown with `mdtablefix`        |
| `make typecheck`               | Run strict mypy on both Polonius Python modules via `uv`       |
| `make markdownlint`            | Lint every Markdown file                                       |
| `make nixie`                   | Validate every Mermaid diagram                                 |
| `make lint`                    | Run markdownlint, nixie, and manifests                         |
| `make skill-frontmatter-lint`  | Lint each manifest's YAML frontmatter                          |
| `make skill-metadata-lint`     | Reject non-string metadata keys and values                     |
| `make skill-manifest-validate` | Run `skills-ref validate` per skill                            |
| `make skill-manifest-check`    | Aggregate the three manifest targets                           |
| `make test-polonius`           | Compile the fixture matrix with `nightly-2026-08-27`           |
| `make test`                    | Run `test-polonius`, then `pytest` via `uv`                    |

`make check-fmt` and `make typecheck` use the `ruff` and `mypy` packages from
the pinned `dev` dependency group. The mypy target covers
`tests/test_polonius_protocol.py` and `tests/polonius_compile_matrix.py`. The
Polonius target invokes `python3 tests/polonius_compile_matrix.py`, which
requires the pinned nightly through the `rustup` `rustc` proxy on `PATH`.

`make lint` also runs `yamllint --strict` over every tracked YAML file and
`actionlint` over the workflows; put actionlint and ShellCheck on `PATH`.

`make lint` is the whole lint gate: it runs `markdownlint`, `nixie`, and
`skill-manifest-check`. `make skill-manifest-check` in turn aggregates
`skill-frontmatter-lint`, `skill-metadata-lint`, and `skill-manifest-validate`.

## The skill manifest contract

Every `skills/<name>/SKILL.md` carries YAML frontmatter as its Agent Skills
manifest, and the manifest `name` must equal the skill directory name: a strict
loader discovers a skill by its directory and identifies it by its manifest.

The frontmatter may only use the keys the Agent Skills schema admits: `name`,
`description`, `license`, `allowed-tools`, `metadata`, and `compatibility`. Put
anything else under `metadata`.

`make skill-frontmatter-lint` extracts each manifest's frontmatter block with
`awk` and pipes it through `yamllint`, so a parse error fails the gate rather
than reaching a strict loader. `make skill-manifest-validate` runs
`skills-ref validate` over each skill directory, checking the fields against
the schema.

`metadata` must be a mapping of strings to strings. `skills-ref` coerces every
value with `str(v)` rather than rejecting other shapes, so a list or mapping
value would pass schema validation but reach consumers as a Python repr.
`make skill-metadata-lint` runs `tools/check_metadata.py` ahead of validation
to reject non-string keys and values. Encode multi-valued entries — such as the
`globs` pattern hints — as a single comma-separated string;
`tests/test_skill_manifests.py` guards those values.

The manifest targets iterate `SKILL_DIRS`, which defaults to every directory
under `skills/` that contains a `SKILL.md`. Override it to check one skill or a
test fixture:

```bash
make skill-manifest-check SKILL_DIRS=skills/kani/
```

## Markdown formatting

`make fmt` runs
`mdtablefix --in-place --git --include-untracked --wrap
--renumber --breaks --ellipsis --fences`,
then `markdownlint-cli2 --fix "**/*.md"`. `make check-fmt` runs the same
`mdtablefix` command with `--check`. `--git` selects the Markdown files Git
tracks and `--include-untracked` adds the untracked files Git does not ignore,
so a new document is formatted before it is staged and an ignored one is left
alone. `.markdownlint-cli2.jsonc` carries the canonical markdownlint
configuration; keep its entries and add repository-specific ones beside them.
CI lints `**/*.md` with the pinned `markdownlint-cli2-action` in
`.github/workflows/markdownlint.yml`.

`tests/test_markdown_wiring.py` holds this wiring. It runs the real `make fmt`
and `make check-fmt` against recording stubs, so the arguments, their order and
the propagation of a failing tool's exit status are observed. It parses the
workflows as YAML, and checks the canonical rule settings. It also runs the real
`mdtablefix` against a scratch Git repository holding an unformatted file that
is tracked, one that is untracked and one that is ignored, showing that
`make check-fmt` refuses the first two and not the third and that `make fmt`
wraps the first two and leaves the third alone. Those tests skip locally when
`mdtablefix` is not installed and fail when `CI` is set, so CI cannot stop
running them. `.github/workflows/tests.yml` runs this file with
`uv run --group dev pytest tests/test_markdown_wiring.py` after installing
mdtablefix 0.6.1, the first release that supports `--git` selection, which the
end-to-end tests use. The rest of the suite is not run in CI yet: it calls
`make lint`, which needs `markdownlint-cli2` and `nixie`. The Polonius compiler
controls keep their own workflow.

## What the tests cover

The test suite lives in `tests/`. `tests/test_skill_manifests.py` runs the real
`Makefile` in the checkout through `uv`, so it needs the real `pyproject.toml`
and `uv.lock` rather than a scratch repository. It writes its fixtures into a
temporary directory rather than committing them, and passes `SKILL_DIRS` to pin
a run to one fixture.

The manifest tests assert that every shipped skill satisfies the contract, and
that `make lint` still enforces it: removing the `skill-manifest-check`
prerequisite would otherwise disable validation silently. Fixtures cover an
absent or empty `name`, a `name` that disagrees with its directory, and
`metadata` entries that are sequences, mappings, scalars, or non-string keys.
One test also pins the relocated `metadata.globs` strings, so a dropped,
reordered, or truncated pattern fails the suite.

The suite also guards the specialist invocation policy. Every skill but the
router ships an `agents/openai.yaml` setting
`policy.allow_implicit_invocation: false`, which keeps routing with
`rust-router`; one test asserts that over every other shipped skill, failing on
a missing file as well as on a `true` value, and a second asserts the router
has not opted out itself, which would leave the catalogue reachable only by an
explicit invocation. Fixtures pin the policy reader's failure modes: an absent
file reads as no policy, whereas a malformed document, a non-mapping document,
and a non-mapping `policy` value each fail distinctly rather than reading as
absent. That file is not part of the Agent Skills manifest, so `skills-ref`
does not see it and the `make lint` targets cannot cover it.

## Polonius comparison command tests

`tests/test_polonius_protocol.py` extracts the marked Bash examples directly
from `skills/nll-to-polonius/references/verification.md`. Fake `rustc` and
`cargo` executables record arguments and encoded flags and return controlled
statuses. The tests cover explicit checker/solver selection, all matrix cells,
contaminated inherited flags, arguments containing spaces, separate output
directories, complete diagnostics, unexpected failures, and aborting when
compiler identity cannot be obtained. They skip when Bash is unavailable.

These are command-level regression tests; they do not test Rust acceptance,
real Cargo configuration precedence, or stable/MSRV support. The separate
`tests/polonius_compile_matrix.py` harness compiles the three checked-in
fixtures under the pinned checker/solver matrix and is run by both `make test`
and the Polonius compiler-controls workflow. That fixture result does not
establish real Cargo configuration precedence, stable/MSRV support, runtime
behaviour, or acceptance of a whole project. Both test layers run as part of
`make test`. A focused development run is:

```bash
uv run --group dev pytest tests/test_polonius_protocol.py
```

The focused run does not replace `make lint` and the full `make test` gate.

## Verification skill examples

The Kani and Proptest references include locked Cargo examples with committed
tests. `make test` runs them through `make test-examples`, and they can be run
directly from the repository root with the same pinned nightly used for the
compiler controls:

```bash
cargo +nightly-2026-08-27 test --locked \
  --manifest-path skills/kani/references/kani-harness-example/Cargo.toml
cargo +nightly-2026-08-27 test --locked \
  --manifest-path skills/proptest/references/proptest-example/Cargo.toml
```

The Kani fixture compiles `kani-harness-example.rs` as an ordinary library with
a stand-in graph and a minimal `kani::assert` shim. Its three controls cover
the valid graph, a retained stale edge and a missing source node for
`assert_no_link`. They check the helper's branch semantics; they are not Kani
proofs and do not replace the pinned prover run.

The Proptest example's six tests cover round-trips, the independently stated
byte contract, a known-answer vector, a mutually wrong codec that survives
round-trips, that codec's rejection by the byte contract, and an ordinary
property-body panic that fails and shrinks. Intentional failures run inside
isolated `TestRunner` instances and assert their diagnostic and reduced input;
they do not count an unrelated failure as successful detection or write
deliberate failures into regression files. Normal properties retain failure
persistence. The control tests exercise Proptest's runner and shrinking
semantics; the round-trip, byte-contract and known-answer tests guard the codec.

These examples are separate from the four top-level gate commands but are
included in `make test`. The Kani and Verus references still mark their
domain-specific harnesses as schematic: they need the surrounding production
types, predicates and pinned prover toolchains. Passing Markdown, manifest or
example checks does not establish that those schematic proofs verify.

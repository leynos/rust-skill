# Verus project on-ramp

Verus is the least-adopted of the three tools in the estate, and the review
history of the repositories that did adopt it is mostly about tooling rather
than proofs. This page lists the shape that avoids those findings; the survey
behind it is `docs/verification-review-failure-modes.md`.

## 1. Decide whether Verus is due yet

Verus arrives last. The repositories that adopted it well did so only after
Kani harnesses and property tests existed and a pure kernel had been extracted:
"Verus should arrive only after there is something small and stable enough to
prove". Good first targets are local algebraic invariants close to pure
predicates (a config constructor's canonicalization, an ordering relation, a
pair-normalization). Poor first targets are anything whose proof depends on
collection internals or bit-level mixing.

## 2. Pin and install

```text
tools/
├── verus/
│   ├── VERSION          # e.g. 0.2026.05.24.ecee80a
│   ├── SHA256SUMS       # <sha256>  verus-<version>-x86-linux.zip
│   └── README.md        # what is pinned and how to bump it
└── rust-prover-tools/
    └── REF              # prover-tools commit pin (shared with Kani)
```

```bash
prover-tools verus install --repo-root .
prover-tools verus run --repo-root . --proof-file verus/my_proofs.rs
```

`install` downloads the pinned release, verifies it against `SHA256SUMS`, and
unpacks to `.verus/<version>/verus`. `run` resolves the binary, reads the Rust
toolchain Verus reports from `verus --version`, installs it through `rustup`
only if the probe fails, and streams the proof output with Verus's exit code
preserved. Forward flags such as `--rlimit` with repeatable `--extra-arg`.

Where the pin supports it, use `--no-cheating` for acceptance and audit
explicit trusted boundaries. Check the pinned binary's help and source before
choosing flags or annotations; do not copy newer interfaces into an older pin.
Include the full intended proof set, and record actual results. A partial
development run or `FORMAL-SKIP` does not satisfy an acceptance claim.

Do not reintroduce a shell wrapper. The retired scripts drew findings for every
one of: no checksum, `$?` captured after a negated `!` compound (always 0, so
the gate never failed), only the last proof file's status propagated, `trap`
handlers overwriting each other, flags confused with positional file arguments,
sibling scripts resolved from the caller's working directory, `rustup install`
versus `rustup toolchain install`, and Bash 3.2 incompatibilities on macOS.

## 3. Makefile

<!-- markdownlint-disable MD010 -->
```makefile
override PROVER_TOOLS_REF_FILE := tools/rust-prover-tools/REF
override PROVER_TOOLS_REF := $(shell awk '/^ref:/ { print $$2 }' $(PROVER_TOOLS_REF_FILE))
ifeq ($(shell printf '%s' '$(PROVER_TOOLS_REF)' | grep -Ec '^[0-9a-f]{40}$$'),0)
$(error PROVER_TOOLS_REF missing or malformed; expected "ref: <40-hex>" in $(PROVER_TOOLS_REF_FILE))
endif
override PROVER_TOOLS_SOURCE := git+https://github.com/leynos/rust-prover-tools.git@$(PROVER_TOOLS_REF)
# Contract tests substitute a recording fake only when both variables are
# supplied on the make command line; environment values never unlock it.
PROVER_TOOLS_ORIGINS := $(origin PROVER_TOOLS_CONTRACT_TEST),$(origin PROVER_TOOLS)
ifeq ($(PROVER_TOOLS_ORIGINS),command line,command line)
else
override PROVER_TOOLS := uv tool run --from "$(PROVER_TOOLS_SOURCE)" prover-tools
endif
VERUS_PROOF_FILE ?= verus/my_proofs.rs
VERUS_FLAGS ?=

install-verus: ## Install the pinned Verus release
	$(PROVER_TOOLS) verus install --repo-root .

verus: ## Run the Verus proof entry point
	$(PROVER_TOOLS) verus run --repo-root . --proof-file "$(VERUS_PROOF_FILE)" $(VERUS_FLAGS)
```
<!-- markdownlint-enable MD010 -->

`tools/rust-prover-tools/REF` carries one `ref: <40-hex commit>` line (see the
Kani on-ramp for the full file). The REF path is fixed with `override :=`
because it is interpolated into a `$(shell ...)` call: Make expands variables
before the shell runs, so quoting cannot make an environment-supplied path
safe. The guard rejects a missing or malformed ref before `PROVER_TOOLS_SOURCE`
can be left unpinned, and `PROVER_TOOLS` is locked to the pin-derived source
unless both `PROVER_TOOLS_CONTRACT_TEST` and `PROVER_TOOLS` are supplied on the
`make` command line, which is the seam contract tests use to substitute a
recording fake; production runs cannot repoint it from the environment.

Keep `verus` out of `make test`, `make lint`, `make all`, and the pull-request
formal gate until the proofs have been stable for a while; run it from a
scheduled job or on demand. Redact `VERUS_FLAGS` before echoing a command.
Where a proof set is not yet written, ship the target as an explicit
`FORMAL-SKIP` stub rather than a target that succeeds silently.

## 4. Layout

```text
project/
├── Cargo.toml
├── src/
│   └── ordering.rs               # production code
└── verus/
    ├── my_proofs.rs              # root: spec types, top-level lemmas, mod decls
    ├── my_proofs_ordering.rs     # one file per property family
    └── my_proofs_extract.rs
```

This is the standalone-proof convention, not a universal Verus limitation.
Current [Cargo integration][cargo] supports opted-in executable crates. Prefer
direct verification of supported production logic where the pinned toolchain
and repository runner support it; retaining standalone files does not require a
migration.

For a separate model, document which runtime types and operations it describes,
state the abstraction relation, and establish refinement of the actual
transition. A proof over `Seq<nat>` does not establish a `BTreeMap`
implementation without that argument. A `#[path]` import, source witness, or
existence/hash check helps identify the artefact and detect drift, but supplies
no semantic equivalence proof. Run focused bridge tests through the public
wrapper, conversions, and production build where needed; report their sampled
scope separately from the model proof.

Unverified callers must establish API preconditions through runtime checks or
encapsulation. Use the pinned API-safety check where available, after checking
that version's spelling; current guide and source spellings can differ.

[cargo]: https://verus-lang.github.io/verus/guide/cargo_verus.html

## 5. Lint and documentation policy

- `#[allow]` is forbidden in `verus/` exactly as in production. Use
  `#[expect(dead_code, reason = "...")]` on the specific spec-only item; never
  a module-level blanket.
- Every file starts with a `//!` comment; every `pub(super) proof fn`
  carries `///` rustdoc stating the property in words.
- Keep ExecPlan `Status:` fields, ADR text, and the developers' guide
  proof inventory in agreement with the files; document what each proof does
  not cover.
- Follow en-GB-oxendict spelling in `tools/verus/README.md` too.

## 6. Contract tests

Repositories gate the shape with tests: non-empty `VERSION` and `SHA256SUMS`, a
checksum row naming the configured archive, a REF file with a 40-character
commit, Makefile recipes that delegate through `$(PROVER_TOOLS)` and contain no
`curl`, `unzip`, `sha256sum`, or `rustup toolchain install`, and a dry-run
asserting the exact `prover-tools verus run --proof-file ...` invocation with a
recording fake executable rather than `echo`. Tests exercise the seam by passing
`PROVER_TOOLS_CONTRACT_TEST=1 PROVER_TOOLS=<fake>` as `make` command-line
arguments; exported environment values do not unlock it.

Invocation tests do not establish proof adequacy. For important claims, run a
small semantic control: reject an untrusted admission, establish an admissible
precondition witness without assuming it, and challenge a production/model
bridge with a relevant divergence. A deliberately wrong result must fail the
intended obligation, not merely cause a setup error or timeout. Keep required
targets and trusted dependencies visible in the existing proof inventory.

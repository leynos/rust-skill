# Verus review failure modes

Findings on Verus proofs are few (28 across the estate, from four repositories)
because few repositories have shipped proofs. Almost half concern install
scripts that `prover-tools` now replaces. The rest are below, with the rule
each teaches.

## Proof structure

- **Unclear proof composition.** `assert` is a checked obligation, not an
  admission. One assertion can be sufficient. Decompose into sublemmas when
  useful for explanation or performance, and export their facts with `ensures`;
  assertions private to a helper do not become caller postconditions.
- **A lemma that restates a definition.**
  `spec_p(x) <==> definition_of(spec_p)` proves nothing; a lemma must assert
  something beyond the spec function's own body.
- **Hidden trust.** Discharge or propagate callee preconditions, and record
  transitive trusted dependencies. Copying an axiom into every wrapper's
  `requires` does not remove trust.
- **Speculative generics.** Specialize spec functions, axiom blocks, and
  lemmas to the concrete type verified; generic scaffolding is maintenance
  surface with no proof value.
- **Trigger warnings.** "Do not ignore Verus trigger warnings." Treat
  the auto-trigger note as a review item, and fix matching loops before raising
  `--rlimit`.

## Spec-mirror drift and refinement

- **Idealized structures.** "A Verus proof over an idealised data
  structure (e.g. `Seq<nat>`) does not, by itself, prove anything about a
  differently-shaped runtime structure (e.g. a sparse `BTreeMap`) unless an
  explicit abstraction/refinement lemma bridges the two." The reviewer's
  verdict on the offending PR: "the lemmas here do not justify the shipped
  implementation". Deferred to an issue.
- **Source checks mistaken for refinement.** Imports, paths, hashes, and
  source witnesses identify artefacts or detect drift; they do not establish
  semantic correspondence. Prefer direct executable verification where the
  pinned toolchain supports it, including Cargo integration. For a model,
  establish the abstraction relation for the actual transition. Test public
  wrappers, conversions, and production configurations as necessary, describing
  bridge tests as sampled evidence.
- **Undocumented spec items.** Spec functions are public API; document
  each one's relationship to the runtime model it describes, not only its
  logical statement.

## Gating and claims

- Verus stays out of `make test`, `make lint`, `make all`, and the
  pull-request formal gate until proofs are stable; it "should arrive only
  after there is something small and stable enough to prove".
- An ADR that rejects Verus (or proptest, or Kani) is read critically:
  `lille` #285 had its rejection overruled because `i64` weights and path
  strings are not finite domains, and then had to stop claiming that the
  amendment "closes" the gap.
- ExecPlan `Status:` fields and gating language must agree with each
  other and with the code.
- A proof file's coverage claim must match its lemmas; a caption that
  overstates what is proved is a review defect.
- Use supported pinned-version `--no-cheating` for acceptance of the complete
  intended proof set. Check actual selected targets and results; skipped,
  interrupted, unsupported, or stale runs are not proofs. A targeted
  development run is not full acceptance.

## Trust, assumptions, and non-vacuity

Inventory `assume`, `admit`, external bodies and specifications, termination
assumptions, external implementations, and trusted annotations. Current
[no-cheating mode][trust] rejects untrusted escape hatches while permitting
explicit trusted boundaries; it does not prove that those assumptions are true.
Keep trust narrow and audit its dependency closure. Check the pinned
help/source before relying on a particular annotation or flag: support and
restrictions on partial or weakened checks vary with the tool version.

Review changes to `requires`, `ensures`, executable semantics, and trusted
scope as changes to the claim. If verification fails, distinguish a code,
proof, model, or requirement defect. Do not strengthen assumptions or weaken
guarantees merely to obtain success. The [upstream LLM guide][llm] describes
these failure patterns.

Establish material preconditions and claimed outcomes with concrete or
constructed admissible witnesses, without assuming the predicate being
witnessed. A contradictory precondition must fail its witness obligation.
Nonemptiness is not domain completeness; also inspect real caller inputs.
Failure to prove false is not evidence of satisfiability. Negative controls
must reach and reject the intended semantic obligation; setup errors, unrelated
assertion failures, and timeouts are inconclusive.

For APIs called by unverified Rust, establish preconditions with runtime checks
or encapsulated state. Use the pinned version's API-safety check where
available; confirm its spelling from that version, rather than guessing from
newer docs. The [unverified-caller guide][callers] explains the obligation.

## Mathematical and runtime arithmetic

State how model values relate to production widths, overflow policies, casts,
and representable intermediates. Ghost `int`/`nat` operations do not overflow;
ordinary ghost arithmetic widens, while executable machine arithmetic requires
overflow reasoning. Signed division/remainder in ghost code uses Euclidean
semantics, unlike Rust's truncation. Division by zero is unspecified in ghost
code and invalid in executable code. Consult the [integer guide][integers] for
the precise operation used. Exercise zero, extrema, thresholds, and negative
operands where admitted. A proof over `nat` does not establish wrapping Rust.

## Failure reports that motivate these checks

The [HACL* account][hacl] describes corrected high-level specifications and
testing around verified components. The [Raft investigation][raft] shows why a
protocol model's atomic transitions do not automatically describe concurrent
implementation behaviour; it does not establish that the affected Go code had
itself been proved. Keep specification adequacy and production correspondence
separate from checker correctness. Toolchain pinning helps reproducibility;
maintain pins in response to relevant soundness fixes too.

## Lint policy in `verus/`

- `#[allow]` forbidden; `#[expect(dead_code, reason = "...")]` on the
  specific spec-only item, never `#![allow(dead_code)]` on the module.
- Rustdoc `///` required on every `pub(super) proof fn`.
- Module-level `//!` comment required.
- Oxford spelling everywhere, including tool READMEs.

## Toolchain and install (now handled by `prover-tools`)

Recorded so the reasons for the mandatory route are not lost:

- release archives fetched without checksum verification;
- exit status captured after a negated `!` compound, so the gate could
  never fail;
- runner iterating several proof files and propagating only the last
  exit status;
- multiple `trap` handlers on one signal silently overwriting each
  other;
- flags mistaken for positional file arguments, breaking `--version`
  passthrough;
- sibling scripts resolved from the caller's cwd instead of
  `${BASH_SOURCE[0]}`;
- `rustup install` instead of `rustup toolchain install`; toolchain
  identifiers with channel and date suffixes parsed as plain semver;
- Bash 3.2 (macOS) incompatibilities: unquoted command-substitution
  arrays, `mapfile`, process substitution;
- inside `prover-tools` itself: the install fallback dropped the
  caller's `--target`; `rustup` was demanded before the version probe had
  failed; relative `--repo-root` overrides were not resolved against the root.

[trust]: https://verus-lang.github.io/verus/guide/tcb.html
[llm]: https://verus-lang.github.io/verus/guide/llmforverusproof.html
[callers]: https://verus-lang.github.io/verus/guide/calling-verified-from-unverified.html
[integers]: https://verus-lang.github.io/verus/guide/integers.html
[hacl]: https://pereq.eu/blog/strengths-and-limitations/
[raft]: https://antithesis.com/blog/2026/finding-bugs-in-raft-implementations/

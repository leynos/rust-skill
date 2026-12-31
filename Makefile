# `make fmt` and `make check-fmt` call mdtablefix directly. `--git` selects the
# Markdown files Git tracks and `--include-untracked` adds the untracked files
# Git does not ignore, so a new document is formatted before it is staged.
# Both modes need mdtablefix 0.6.1 or later.
MDLINT ?= markdownlint-cli2
MDTABLEFIX ?= mdtablefix
MDTABLEFIX_SELECT = --git --include-untracked
MDTABLEFIX_RULES = --wrap --renumber --breaks --ellipsis --fences

.PHONY: fmt check-fmt typecheck markdownlint nixie lint skill-frontmatter-lint skill-metadata-lint skill-manifest-validate skill-manifest-check test test-polonius test-examples yamllint actionlint

# The skill manifest contract. SKILL_DIRS defaults to every shipped skill and
# can be overridden to check one skill or a test fixture, for example
# `make skill-manifest-check SKILL_DIRS=skills/kani/`.
SKILL_DIRS ?= $(sort $(dir $(wildcard skills/*/SKILL.md)))
SKILLS_REF := uv run --group dev skills-ref
YAMLLINT := uv run --group dev yamllint
METADATA_CHECK := uv run --group dev python tools/check_metadata.py
SKILL_YAMLLINT_CONFIG := {extends: default, rules: {line-length: disable}}
UV_DEV := uv run --group dev

fmt: ## Format Python and Markdown sources
	$(UV_DEV) ruff format tests tools
	$(MDTABLEFIX) --in-place $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)
	$(MDLINT) --fix "**/*.md"

check-fmt: ## Verify formatting
	$(UV_DEV) ruff format --check tests tools
	$(MDTABLEFIX) --check $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)

typecheck:
	$(UV_DEV) mypy --strict tests/test_polonius_protocol.py tests/polonius_compile_matrix.py

markdownlint:
	$(MDLINT) '**/*.md'

nixie:
	nixie .

# The repository's Python is the Polonius test suite under tests/ and the
# metadata checker under tools/. Interrogate scans each target recursively,
# subject to its default exclusions.
INTERROGATE_VERSION ?= 1.7.0
INTERROGATE_TARGETS ?= tests tools
# Level 2 prints a MISSED row per undocumented definition, which the
# `interrogate` recipe below looks for: the rounded percentage alone can pass a
# lone gap.
INTERROGATE_FLAGS ?= -vv --fail-under 100
INTERROGATE ?= uv tool run --python 3.13 --from 'interrogate==$(INTERROGATE_VERSION)' interrogate

# Interrogate rounds its percentage to one decimal, so `--fail-under 100` alone
# can pass a lone gap in a large repository. This recipe also fails when `grep`
# finds a MISSED row in the report on standard output, which `-vv` or higher
# prints for each undocumented definition.
.PHONY: interrogate
interrogate: ## Enforce complete Python docstring coverage
	@report="$$($(INTERROGATE) $(INTERROGATE_FLAGS) $(INTERROGATE_TARGETS))"; \
	  status=$$?; \
	  printf '%s\n' "$$report"; \
	  test "$$status" -eq 0 || exit "$$status"; \
	  if printf '%s\n' "$$report" | grep -q '| *MISSED *|'; then \
	    printf '%s\n' 'interrogate: undocumented definitions remain; see the MISSED rows above' >&2; \
	    exit 1; \
	  fi

lint: markdownlint nixie skill-manifest-check interrogate yamllint actionlint

# `set -e` matters: without it the shell loop exits with the status of its final
# iteration, so a conformant trailing skill masks a malformed earlier one.
skill-frontmatter-lint:
	@set -euo pipefail; for skill_dir in $(SKILL_DIRS); do \
		skill_file="$${skill_dir%/}/SKILL.md"; \
		echo "yamllint $$skill_file frontmatter"; \
		awk 'NR == 1 { if ($$0 != "---") exit 1; print; next } $$0 == "---" { found = 1; print; exit } { print } END { if (!found) exit 1 }' "$$skill_file" \
		  | $(YAMLLINT) -d '$(SKILL_YAMLLINT_CONFIG)' -; \
	done

# `skills-ref` rewrites metadata entries with `str(v)` rather than rejecting the
# shapes the Agent Skills schema forbids, so a list or mapping value would pass
# validation and reach consumers as a Python repr. Check the shape first.
skill-metadata-lint:
	@set -eu; for skill_dir in $(SKILL_DIRS); do \
		$(METADATA_CHECK) "$${skill_dir%/}"; \
	done

skill-manifest-validate:
	@set -eu; for skill_dir in $(SKILL_DIRS); do \
		echo "skills-ref validate $$skill_dir"; \
		$(SKILLS_REF) validate "$$skill_dir"; \
	done

skill-manifest-check: skill-frontmatter-lint skill-metadata-lint skill-manifest-validate

# The reference examples are locked Cargo projects with committed controls.
# `make test` runs them so those controls guard the reference code.
EXAMPLE_MANIFESTS = \
	skills/kani/references/kani-harness-example/Cargo.toml \
	skills/proptest/references/proptest-example/Cargo.toml

test: test-polonius test-examples
	$(UV_DEV) pytest

test-polonius:
	python3 tests/polonius_compile_matrix.py

test-examples:
	@set -e; for manifest in $(EXAMPLE_MANIFESTS); do \
		echo "cargo test $$manifest"; \
		cargo +nightly-2026-08-27 test --locked --manifest-path "$$manifest"; \
	done

ACTIONLINT ?= actionlint

# yamllint reads `.yamllint.yml`, which extends `.yamllint-estate.yml`, and
# resolves that path against the working directory, so it runs from the root.
yamllint: ## Lint every tracked YAML file strictly
	git ls-files --cached -- '*.yml' '*.yaml' >/dev/null
	git ls-files -z '*.yml' '*.yaml' | xargs -0 -r $(YAMLLINT) --strict --

actionlint: ## Lint the GitHub Actions workflows, including their shell scripts
	$(ACTIONLINT)

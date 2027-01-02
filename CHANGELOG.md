# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.27.0](https://github.com/GodSpeedAI/DomainForge/compare/v0.26.0...v0.27.0) (2027-01-02)


### ⚠ BREAKING CHANGES

* **projection:** decide from the model whether work can be given out ([#221](https://github.com/GodSpeedAI/DomainForge/issues/221))

### Features

* **projection:** decide from the model whether work can be given out ([#221](https://github.com/GodSpeedAI/DomainForge/issues/221)) ([7f3f494](https://github.com/GodSpeedAI/DomainForge/commit/7f3f494cac467794a6b9cf753ce76221c7a56c6c))


### Bug Fixes

* **projection:** refuse a prohibition instead of enforcing its opposite ([#220](https://github.com/GodSpeedAI/DomainForge/issues/220)) ([d86d156](https://github.com/GodSpeedAI/DomainForge/commit/d86d156b11ab5d2a6eb1f635279cee8055f104eb))

## [0.26.0](https://github.com/GodSpeedAI/DomainForge/compare/v0.25.1...v0.26.0) (2027-01-01)


### ⚠ BREAKING CHANGES

* **projection:** guard methods take the quantity, and models with policies the emitter cannot enforce no longer project.
* **projection:** guard methods take the quantity, and models with policies the emitter cannot enforce no longer project.
* **semantic-pack:** require_signed_pack and --require-signature fail unless trusted_public_keys / --trusted-key verify the pack signature.

### Features

* **projection:** add domain-cognate projection ([#216](https://github.com/GodSpeedAI/DomainForge/issues/216)) ([450178d](https://github.com/GodSpeedAI/DomainForge/commit/450178db2989460affc3c89c0a040bdb89326ae3))


### Bug Fixes

* **cedar:** refuse to project a model with prohibitions instead of dropping them ([#212](https://github.com/GodSpeedAI/DomainForge/issues/212)) ([ab6be57](https://github.com/GodSpeedAI/DomainForge/commit/ab6be57942e4b5a2780bb90fc25844ab52bf5606))
* **projection:** enforce or refuse policies in domain projections ([#215](https://github.com/GodSpeedAI/DomainForge/issues/215)) ([fe66f96](https://github.com/GodSpeedAI/DomainForge/commit/fe66f96b7dac84cd3da2756a6a7713d53a533f5d))
* **semantic-pack:** verify required signatures against host-trusted keys ([#214](https://github.com/GodSpeedAI/DomainForge/issues/214)) ([0409fd0](https://github.com/GodSpeedAI/DomainForge/commit/0409fd0933222b57ff00b94da8693753a6036808))

## [0.25.1](https://github.com/GodSpeedAI/DomainForge/compare/v0.25.0...v0.25.1) (2026-12-31)


### Bug Fixes

* **institution:** validate commitment role and interaction references (VER-1-09) ([#208](https://github.com/GodSpeedAI/DomainForge/issues/208)) ([c7dabdf](https://github.com/GodSpeedAI/DomainForge/commit/c7dabdfe8f2ab90a7b6752351ef23ea4d66e3be3))

## [0.25.0](https://github.com/GodSpeedAI/DomainForge/compare/v0.24.0...v0.25.0) (2026-12-28)


### Features

* **institution:** project all 12 TWIN-1 kinds and CONF-2 relations (GodSpeedAI/SEA-Forge[#322](https://github.com/GodSpeedAI/DomainForge/issues/322), [#328](https://github.com/GodSpeedAI/DomainForge/issues/328)) ([#206](https://github.com/GodSpeedAI/DomainForge/issues/206)) ([e6685bb](https://github.com/GodSpeedAI/DomainForge/commit/e6685bbef930ebe7f2c6100f424fa235473a5c24))

## [0.24.0](https://github.com/GodSpeedAI/DomainForge/compare/v0.23.0...v0.24.0) (2026-12-26)


### Features

* **projection:** project an organization for realization and observation ([#199](https://github.com/GodSpeedAI/DomainForge/issues/199)) ([b7dd2e0](https://github.com/GodSpeedAI/DomainForge/commit/b7dd2e04562d842f8e7e66d09c76f61ecaa548cf))

## [0.23.0](https://github.com/GodSpeedAI/DomainForge/compare/v0.22.2...v0.23.0) (2026-12-01)


### ⚠ BREAKING CHANGES

* **core:** public timestamp types changed from chrono::DateTime<Utc> to time::OffsetDateTime and durations from chrono::Duration to time::Duration (authority types, FactResolver, FactRequirement, AuthorityPolicy::check_fact_requirements, TypedValue::Timestamp, Metric). Stored values that contain a leap second (:60) are now rejected.

### Features

* **core:** replace chrono with time, keeping every serialized byte ([#188](https://github.com/GodSpeedAI/DomainForge/issues/188)) ([00c8740](https://github.com/GodSpeedAI/DomainForge/commit/00c8740c631644b7d6015548a3bf1ef480a6fdc6))


### Bug Fixes

* **core:** order a :60 leap second after second 59, as chrono did ([#190](https://github.com/GodSpeedAI/DomainForge/issues/190)) ([0a868b2](https://github.com/GodSpeedAI/DomainForge/commit/0a868b23d636b9f432e36938488a7891e4c84343))
* **deps:** bump rustix to 1.1.6 and ignore unfixable quick-xml advisories ([#182](https://github.com/GodSpeedAI/DomainForge/issues/182)) ([a303954](https://github.com/GodSpeedAI/DomainForge/commit/a303954e439c3431198c0f4b3e33c02b8d85e8c5))
* **deps:** update ed25519 signing dependencies ([#192](https://github.com/GodSpeedAI/DomainForge/issues/192)) ([750ce02](https://github.com/GodSpeedAI/DomainForge/commit/750ce0255419a1a978a150094b2e441286aedc0d))

## [0.22.2](https://github.com/GodSpeedAI/DomainForge/compare/v0.22.1...v0.22.2) (2026-11-15)


### Bug Fixes

* **release:** publish npm tarballs by local path ([#175](https://github.com/GodSpeedAI/DomainForge/issues/175)) ([f08ad7a](https://github.com/GodSpeedAI/DomainForge/commit/f08ad7a13693c37579efe1436da1b7c2376aada7))

## [0.22.1](https://github.com/GodSpeedAI/DomainForge/compare/v0.22.0...v0.22.1) (2026-11-15)


### Bug Fixes

* **npm:** publish native platform packages for all targets incl. linux-arm64 ([#173](https://github.com/GodSpeedAI/DomainForge/issues/173)) ([ff87978](https://github.com/GodSpeedAI/DomainForge/commit/ff879787d0e9bfbbf7d20c8243d40a600a78115b))

## [0.22.0](https://github.com/GodSpeedAI/DomainForge/compare/v0.21.2...v0.22.0) (2026-11-14)


### Features

* **cli:** evaluate command with per-binding tri-state results ([#171](https://github.com/GodSpeedAI/DomainForge/issues/171)) ([3960326](https://github.com/GodSpeedAI/DomainForge/commit/3960326ade6b38f59ebb8c1b3a52477831908389))
* **release:** standalone native CLI packages ([#164](https://github.com/GodSpeedAI/DomainForge/issues/164)) ([c135076](https://github.com/GodSpeedAI/DomainForge/commit/c135076ac38c430d75a3899d41f4f41dc18b581a))


### Bug Fixes

* **core:** resolve verified observed-debt items D1, D6, D-doc-egm-1..3 ([d0c1d41](https://github.com/GodSpeedAI/DomainForge/commit/d0c1d41c5218c2c49e860a92e310a242e6efe2fd))

## [0.21.2](https://github.com/GodSpeedAI/DomainForge/compare/v0.21.1...v0.21.2) (2026-10-26)


### Bug Fixes

* **projection:** add OpenShell 0.1.3 supervisor baseline read paths ([#162](https://github.com/GodSpeedAI/DomainForge/issues/162)) ([dd505b1](https://github.com/GodSpeedAI/DomainForge/commit/dd505b10826b1b4c1898db145673e7f2f2d6130f))
* **release:** build aarch64 Linux wheels in maturin's manylinux container ([#151](https://github.com/GodSpeedAI/DomainForge/issues/151)) ([d674802](https://github.com/GodSpeedAI/DomainForge/commit/d6748027791d1a879c33df9aaa056a3cb54327bd))
* **release:** restore the missing operand in release-pypi's native-build condition ([#153](https://github.com/GodSpeedAI/DomainForge/issues/153)) ([6e941ff](https://github.com/GodSpeedAI/DomainForge/commit/6e941ff6fa20c6a6fd4e1b88868105f132d59fa1))

## [0.21.1](https://github.com/GodSpeedAI/DomainForge/compare/v0.21.0...v0.21.1) (2026-10-15)


### Bug Fixes

* **ci:** give the release title step a repository and lint for it ([#142](https://github.com/GodSpeedAI/DomainForge/issues/142)) ([20eef98](https://github.com/GodSpeedAI/DomainForge/commit/20eef9843eed670aa9ec4265923d6e967f2b8669))
* **ci:** scope the artifact gate to workflows with create-release and run it in CI ([#144](https://github.com/GodSpeedAI/DomainForge/issues/144)) ([a8ab75f](https://github.com/GodSpeedAI/DomainForge/commit/a8ab75fe85bf91d880192852a41a547aff3c028d))
* **release:** bump domainforge-core in Cargo.lock with each release ([#150](https://github.com/GodSpeedAI/DomainForge/issues/150)) ([42b4ec9](https://github.com/GodSpeedAI/DomainForge/commit/42b4ec92889eed89b3775d9bb5d809a69158aec1))

## [0.21.0](https://github.com/GodSpeedAI/DomainForge/compare/v0.20.0...v0.21.0) (2026-10-14)


### Features

* **projection:** add OPA/Rego and OpenShell projection targets ([#135](https://github.com/GodSpeedAI/DomainForge/issues/135)) ([2299d90](https://github.com/GodSpeedAI/DomainForge/commit/2299d906bc674b1a3aaeaf47461c691c65760f26))

## [0.20.0](https://github.com/GodSpeedAI/DomainForge/compare/v0.19.0...v0.20.0) (2026-10-13)


### Features

* **core:** replace serde_yaml with serde-saphyr and raise MSRV to 1.89 ([#136](https://github.com/GodSpeedAI/DomainForge/issues/136)) ([6d219f8](https://github.com/GodSpeedAI/DomainForge/commit/6d219f813b7f0ed0a5ed7a383e9e9d043bc4c034))

## [0.19.0](https://github.com/GodSpeedAI/DomainForge/compare/v0.18.2...v0.19.0) (2026-10-04)


### Features

* **application:** add world_ref, world_alias and world_label ([#132](https://github.com/GodSpeedAI/DomainForge/issues/132)) ([86aaf6f](https://github.com/GodSpeedAI/DomainForge/commit/86aaf6fe2ed9d1db6872bd51cb10bc6ea07f5b50))
* **envelope:** bind CEP semantic_snapshot to its world ([#133](https://github.com/GodSpeedAI/DomainForge/issues/133)) ([497a199](https://github.com/GodSpeedAI/DomainForge/commit/497a19923c3db489c4a34d0c972de81cd647bd1a))

## [0.18.2](https://github.com/GodSpeedAI/DomainForge/compare/v0.18.1...v0.18.2) (2026-09-28)


### Bug Fixes

* **formatter:** quantifier display, collection decoding, and comment preservation ([#130](https://github.com/GodSpeedAI/DomainForge/issues/130)) ([5feeb93](https://github.com/GodSpeedAI/DomainForge/commit/5feeb93bda04b9f44077d46faf59458aec4f2e4f))

## [0.18.1](https://github.com/GodSpeedAI/DomainForge/compare/v0.18.0...v0.18.1) (2026-09-26)


### Bug Fixes

* **release:** unify releases and automate npm publishing ([#128](https://github.com/GodSpeedAI/DomainForge/issues/128)) ([f87c0b7](https://github.com/GodSpeedAI/DomainForge/commit/f87c0b773bee4022ae4f2b0ca3a468c95604edb7))

## [0.11.0] - 2026-06-09

### Added

- **Semantic Pack System**: Added canonical semantic pack support with schema definitions, builder APIs, validation, diffing, pack-set resolution, canonical JSON, review records, and signing helpers.
- **Authority Evaluation**: Added authority policy compilation and evaluation with environments, fact resolvers, resolver traces, policy transforms, and conformance coverage.
- **CLI Pack Workflows**: Added `domainforge pack` and authority-oriented CLI support for building, validating, reviewing, signing, and checking semantic packs.
- **Cross-Language Semantic Pack Bindings**: Exposed semantic pack and authority APIs through Python, TypeScript napi, and WASM bindings to keep FFI packages in lockstep with `domainforge-core`.
- **Semantic Pack Fixtures And Tests**: Added ACME procurement fixtures and comprehensive Rust, Python, TypeScript, and WASM tests for semantic pack behavior, authority evaluation, aliases, pack sets, signing, and three-valued logic.
- **Security And Diagnostics Documentation**: Added security model, generated-artifact policy, semantic pack, signing, review, diagnostics, and expanded language API documentation.
- **Release And CI Guardrails**: Added release workflow linting, enterprise verification gates, resource guardrails, native export validation, and deterministic napi type patching.

### Changed

- **README And Binding Guides**: Reworked the main README and Python, TypeScript, and WASM package READMEs for clearer domain modeling and binding usage.
- **Protobuf Projection**: Expanded projection handling and validation for generated Protobuf output.
- **CALM And RDF Round Trips**: Improved import/export fidelity for CALM and RDF knowledge graph projections.
- **Parser And AST Robustness**: Tightened namespace semantics, resource limits, AST conversion/schema behavior, and printer output.
- **Release Packaging**: Hardened npm/WASM packaging, release artifact checks, and workflow behavior for published releases.
- **WASM Release Budget**: Aligned the release WASM bundle size gate with CI at 2.5MB for the expanded authority-enabled WASM API surface.
- **Dependency Baseline**: Updated locked dependencies, including `uuid`, `time`, and `bytes`.

### Fixed

- **Path Traversal Protection**: Hardened CLI and semantic pack file handling against unsafe paths.
- **Python Stubs And TypeScript Declarations**: Regenerated and patched binding declarations so exported APIs match native implementations.
- **Decimal Quantity Handling**: Fixed decimal quantity behavior in parser and projection paths.
- **CI Stability**: Stabilized Rust, Python, TypeScript, macOS, and release jobs; removed stale helper tests and committed artifact hygiene issues.
- **Release Security**: Removed a committed private-key fixture and improved encrypted secret handling in release workflows.
- **Release Precheck Version Parsing**: Stripped carriage returns when comparing package versions so CRLF TOML files do not trigger false mismatches.
- **Parser/Protobuf Review Findings**: Addressed review findings around parser behavior, Protobuf validity, and deferred CI-only failures.

## [0.10.0] - 2026-01-13

### Added

- **Manual Release**: Prepared manual release for 0.10.0.

## [0.8.1] - 2026-01-12

### Added

- **Release Artifacts**: Include Python wheel alongside CLI and WASM artifacts in release bundles.

### Changed

- **README**: CI badge now reflects live workflow status instead of a static test count.

### Fixed

- **Python Packaging**: Ensure maturin-based wheel is built and published for releases.

## [0.8.0] - 2026-01-12

### Added

- **CLI Parse Command**: New `domainforge parse` command for SEA file parsing
- **AST JSON Output**: JSON output support for AST generation
- **Custom Flow Annotations**: Grammar + parser support for flow annotations
- **AST JSON Schema Generation**: Added `schemars` dependency for schema output

### Changed

- **Documentation**: Updated specs and guides for AST JSON features
- **Examples**: Added namespace/version directives in AST JSON examples

## [0.7.3] - 2025-12-24

### Added

- **CLI Registry Command**: New `domainforge registry resolve` subcommand for namespace resolution
  - Supports `--fail-on-ambiguity` flag for strict matching
  - Enables CI integration tests for registry ambiguity detection

### Fixed

- **CI/Python Tests**: Fixed pytest invocation to use virtualenv (`ci-test-python` now uses `.venv/bin/pytest`)
- **WASM Bundle Size**: Increased limit from 1MB to 2MB to accommodate actual bundle size (1.83MB)

### Changed

- **Registry Tests**: Added comprehensive unit tests for registry ambiguity and precedence logic

## [0.7.2] - 2025-12-24

### Changed

- **Documentation**: Updated README with comprehensive SEA DSL syntax reference
  - Added Pattern as 6th building block primitive
  - New "SEA DSL Syntax" section with basic and advanced examples
  - All 14 declaration types documented with syntax patterns
  - Updated VS Code extension README with matching grammar examples

## [0.7.1] - 2025-12-24

### Changed

- **CHANGELOG**: Added comprehensive release notes for v0.7.0

## [0.7.0] - 2025-12-24

### Added

- **AST v3 Schema**: New JSON Schema for AST with expanded node definitions and annotations support

  - `schemas/ast-v2.schema.json` and `schemas/ast-v3.schema.json` for validation
  - `ast_schema.rs` module for programmatic schema generation

- **Resource/Flow Annotations**: `@replaces` and `@changes` annotations for evolution tracking

  - Enables declaring replacement relationships between resources
  - Tracks change history in flow declarations

- **Parser Location Tracking**: Line and column information in AST nodes

  - `Spanned<AstNode>` wrapper for precise source locations
  - Enhanced `ParseError` with line/column for better diagnostics

- **Structured Module Errors**: New error types for module resolution

  - Circular dependency path tracking
  - Namespace suggestions for typos
  - Error codes E500, E504, E505 documented

- **Release Automation Scripts**: New scripts in `scripts/` for release management

  - `release.sh`, `build-release.sh`, `bump-version.sh`
  - `create-tag.sh`, `create-github-release.sh`
  - `generate-changelog.sh`, `generate-release-notes.sh`
  - `pre-release-check.sh` for pre-flight validation

- **Release Branch Workflow**: Updated playbook to enforce dedicated release branches

### Changed

- **Parser Grammar**: Extended `sea.pest` for annotation syntax and improved `in domain` parsing
- **Formatter**: Enhanced `printer.rs` with annotation support
- **Release Tooling**: Replaced `npm version` with `jq` in `justfile`, removing npm dependency
- **Documentation**: Improved package READMEs for PyPI, npm, WASM, and crates.io

### Fixed

- **Parser**: Correctly parse Resource `in domain` syntax
- **CI**: Resolved Clippy lints in `printer.rs`
- **CI**: Correct `gh pr checks` parsing in dependabot automerge

## [0.6.2] - 2025-12-18

### Fixed

- **Windows Release**: Fixed `maturin publish` on Windows by executing via `python -m maturin` to avoid PATH issues

## [0.6.1] - 2025-12-18

### Fixed

- **Release Workflows**: Resolved issues preventing PyPI and NPM publishing
  - Removed invalid `--release` flag from maturin publish
  - Updated macOS runner version
  - Fixed npm dependency installation and wasm-pack flags

## [0.6.0] - 2025-12-18

### Added

- **Expression Normalization Engine**: Canonical normalization for policy expressions

  - Transforms expressions to canonical form for equivalence checking
  - Implements boolean algebra simplifications (identity, idempotence, double negation)
  - Commutative operand sorting for deterministic output
  - Stable hashing via xxhash-rust for caching and comparison

- **`domainforge normalize` CLI Command**: New command for expression normalization

  - Normalize policy expressions: `domainforge normalize "a AND b"`
  - Check equivalence: `domainforge normalize "a AND b" --check-equiv "b AND a"`
  - JSON output mode: `--json` for programmatic use

- **Expression Bindings**: Full Expression API across all language bindings

  - **Python**: `Expression`, `NormalizedExpression`, `BinaryOp`, `UnaryOp`, `Quantifier`, `AggregateFunction`, `WindowSpec`
  - **TypeScript**: Same APIs via napi-rs bindings
  - **WASM**: Same APIs for browser environments
  - Factory methods for all expression types (literals, variables, binary, unary, quantifiers, aggregations)
  - `normalize()`, `is_equivalent()`, `stable_hash()` methods

- **ADR-001**: Architectural Decision Record for canonical normalizer design

### Changed

- **License**: Standardized to Apache-2.0 across all package configurations
- **Documentation**: Updated CLI reference and language binding docs with expression APIs

### Fixed

- **Parser Trailing Input Detection**: `parse_expression_from_str` now correctly rejects malformed expressions with unconsumed trailing input (e.g., `"NOT (a"` no longer parses as just `NOT`)
- **SBVR Test Expression**: Fixed invalid quantifier syntax in test data
- **CI Network Failures**: Added `RUSTUP_MAX_RETRIES: 10` to all Rust toolchain installations to handle transient network failures on macOS runners
- **Dependency Review**: Added BSL-1.0 to allowed licenses for xxhash-rust dependency
- **Rust Toolchain Action**: Added explicit `toolchain: stable` input to all `dtolnay/rust-toolchain@stable` action invocations

## [0.5.0] - 2025-12-17

### Changed

- **macOS CI Runners**: Updated from macos-13 to macos-14 (macos-13 retired Dec 2024)
- **Release Workflow**: Enhanced version syncing across pyproject.toml and package.json

### Fixed

- **CHANGELOG Update**: Fixed printf-based YAML generation to avoid comment parsing issues
- **PR Token**: Use dedicated token for creating pull requests

## [0.4.0] - 2025-12-15

### Added

- **ARM Platform Support**: Native binaries for Apple Silicon and ARM Linux

  - `aarch64-apple-darwin` (Apple Silicon Macs)
  - `aarch64-unknown-linux-gnu` (ARM Linux servers)
  - Cross-compilation using `cross` and `zig` for CI builds

- **WASM npm Package**: `@domainforge/domainforge-core-wasm` now published to npm

  - Enables browser-based SEA DSL parsing and formatting
  - Published alongside existing napi bindings

- **Release Automation Workflow**: New `prepare-release.yml` for streamlined releases

  - Automatic version bumping (major/minor/patch)
  - CHANGELOG.md template generation
  - PR creation with checklist

- **VS Code Multi-Root Workspace**: Configuration for monorepo development
  - Unified workspace for domainforge, domainforge-lsp, and domainforge-vsc-extension

### Changed

- **CI/CD Improvements**:

  - Harmonized WASM bundle size threshold to 2MB across CI and release workflows
  - Better error handling in crates.io publishing (explicit "already published" detection)
  - GitHub Release creation explicitly required for publishing workflows

- **Documentation**:
  - Updated workflows README with comprehensive release process guide
  - Added notes about `release: published` trigger requirement

### Fixed

- **Clippy Errors**: Resolved `field_reassign_with_default` and `collapsible_if` warnings
- **Test Expectations**: Updated `test_format_check` to expect success (format now implemented)
- **CodeRabbit Review Issues**: Addressed all 4 issues from automated review
  - Fixed README release instructions
  - Removed unsafe `--allow-dirty` from crates publish
  - Fixed fragile sed patterns in CHANGELOG update
  - Preserved backward-compatible job IDs

## [0.3.0] - 2025-12-14

### Added

- **SEA Formatter (`sea fmt`)**: New CLI command to format SEA source code

  - Supports 14 declaration types (Entity, Resource, Flow, etc.)
  - Indentation and spacing standardization
  - Comment preservation (file headers)
  - Sorting of imports
  - `--check` flag for CI validation

- **Formatter Bindings**: Programmatic access to the formatter

  - **Python**: `domainforge.format_source()`, `domainforge.check_format()`
  - **TypeScript**: `formatSource()`, `checkFormat()` from `domainforge`
  - **WASM**: `formatSource()`, `checkFormat()` for browser environments

- **Documentation**:
  - Comprehensive CLI reference for `fmt`
  - Updated language binding APIs with formatter documentation
  - Usage examples for all platforms

### Changed

- Updated dependencies to align with new features
- Enhanced documentation for all supported bindings

## [0.2.1] - 2025-12-14

### Added

- **Protobuf Projection Engine**: Full Protocol Buffers export support for SEA models

  - Entity and Resource projection to Protobuf messages
  - Type mapping from SEA types to proto scalar types
  - Deterministic field numbering for schema stability
  - CLI command: `domainforge project --format protobuf model.sea output.proto`

- **gRPC Service Generation**: Generate gRPC services from Flow patterns (Phase 2)

  - Flows automatically become RPC methods
  - Streaming support: `@streaming`, `@client_streaming`, `@bidirectional` attributes
  - Service naming convention: `{DestinationEntity}Service`

- **Well-Known Types Support**: Automatic mapping to Google's WKT (Phase 1)

  - `DateTime` → `google.protobuf.Timestamp`
  - `Duration` → `google.protobuf.Duration`
  - `Any` → `google.protobuf.Any`
  - Auto-import generation for used WKT types

- **Custom Proto Options**: Per-file and per-message options (Phase 3)

  - `--option java_package=com.example` CLI flag
  - Support for `java_multiple_files`, `go_package`, `csharp_namespace`, etc.
  - Custom option values in generated output

- **Schema Compatibility Checking**: Prevent breaking changes

  - Three modes: `Additive`, `Backward`, `Breaking`
  - Validates field additions, removals, renames, and type changes
  - `--compatibility` and `--against` CLI flags

- **Buf.build Integration**: Optional CLI integration (Phase 4)

  - `--buf-lint` for proto linting
  - `--buf-breaking` for breaking change detection
  - Graceful degradation when buf CLI not installed
  - Auto-generation of `buf.yaml` and `buf.gen.yaml`

- **Multi-File Output**: Separate `.proto` files per namespace (Phase 5)
  - `--multi-file --output-dir ./proto` CLI flags
  - Fully qualified imports for cross-namespace references
  - Directory structure mirrors package hierarchy

### Documentation

- New how-to guide: `docs/how-tos/export-to-protobuf.md`
- New API reference: `docs/reference/protobuf-api.md`
- Updated CLI reference with protobuf options
- Updated SDS-001 status to Implemented

## [0.2.0] - 2025-12-07

### Added

- **Bun Runtime Support**: Adopted Bun as the primary JavaScript runtime and package manager for TypeScript tooling, with Node.js as fallback
- **FINOS CALM Integration**: Full import/export support for architecture-as-code
  - `export_calm()` and `import_calm()` methods across all bindings
  - Policy (Constraint) export/import with SEA/SBVR expression formats
  - Association mapping for relationship types
- **Namespace Registry Improvements**:
  - `domainforge registry` CLI with `list` and `resolve` subcommands
  - Longest-literal-prefix precedence for overlapping glob patterns
  - Deterministic alphabetical tie-breaker for equal prefixes
  - `--fail-on-ambiguity` flag for strict resolution
  - Python, TypeScript, and WASM FFI bindings for registry operations
- **Instance Primitives**: New `Instance` class for entity type instances with named fields
- **Role and Relation Primitives**: Support for roles and relationships between entities
- **Enhanced Graph Methods**: `add_role()`, `add_relation()`, `add_policy()`, `add_association()`, `evaluate_policy()`, `set_evaluation_mode()`
- **Three-Valued Logic**: Policy evaluation with true/false/null semantics

### Changed

- **API Simplification**: Unified constructor patterns across Python/TypeScript/WASM
  - Standard constructors instead of static factory methods
  - Consistent `id()`, `name()`, `namespace()` method signatures
- **Documentation Updates**: Comprehensive README updates for all bindings
  - Accurate API documentation matching actual implementations
  - Updated test counts (544+ Rust tests across 69 test files)
  - Fixed code examples with correct method signatures

### Fixed

- Module import/export correctness: wildcard imports require aliases, trailing commas allowed
- Parser keyword ambiguity resolved (fixed `Resource ... units` parsing)
- Cross-language binding stability: `ReferenceType` serialization fixes
- Parser entry options handle missing registry gracefully
- CI/CD optimizations with smarter caching strategies

## [0.1.0] - 2024-11-15

### Added

- Initial release with core SEA DSL primitives
- Entity, Resource, Flow, ResourceInstance primitives
- Graph-based domain modeling with validation
- Parser for SEA DSL syntax
- Python bindings via PyO3
- TypeScript bindings via napi-rs
- WASM bindings via wasm-bindgen
- CLI tool for validation and projection
- Knowledge Graph (RDF/Turtle) export

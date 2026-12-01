# Next Steps

## curve25519-dalek advisory (2026-11-30)

1. [ ] Verify hosted security audit and binding checks on the advisory PR, then merge if green.
2. [ ] Refresh the release PR from main and verify its release gates before publishing.

## chrono to time migration (2026-11-28)

1. [ ] Merge the PR; Release Please then proposes the breaking minor (the `feat!:` commit).
2. [ ] After the release, SEA pins the new DomainForge version (RealityTrace and SEA migrate in their own repos).

## EGM documentation bootstrap (2026-10-30)

1. [x] Ran `egm-bootstrap` across the repository with `target_filename=EGM.md`, producing 61 contract files (60 directory contracts + 1 root blueprint). No `README.md` was touched; no source code was modified.
2. [x] Final correctness pass: 1,612 `[file:symbol]` citations all resolve to real files containing the cited symbol (`checked=1612 ok=1612 bad=0`); zero broken relative `EGM.md` links; 0 failed test suites (`cargo test -p domainforge-core --features cli` → 1,294 passed, 0 failed).
3. [ ] Review the 61 generated `EGM.md` files and decide whether to commit them, or to run the `egm-drift-report` skill against them first. Nothing was staged or committed.
4. [ ] Decide the long-term home for these contracts. `EGM.md` was used specifically so human-maintained `README.md` files stay authoritative; if the contracts should become `README.md`, the Correction Policy merge path must be run deliberately, not by overwrite.
5. [ ] `python/sea_dsl/` is empty and `python/domainforge/` holds only gitignored `.so` artifacts, so both got no contract. Either commit real Python sources there or delete the directories.
6. [x] Ran the `egm-drift-report` skill over the 61 contracts; report at `.agents/reports/2026-10-30-egm-drift-report.md`. It found and fixed 4 contract defects (invented `.sea`/`.json` counts and an unqualified target count in the root blueprint, plus 2 mis-citations) and reports 5 residual drifts for triage.
7. [ ] Triage the residual drifts in that report. Highest value first: the `to_graph` doc comment at `domainforge-core/src/kg.rs:1087` points at `.sea/interaction/README.md`, which does not exist — create the file or re-point the comment at `docs/subsystems/graph-store.md`.
8. [ ] Decide whether `docs/` should carry its own contract. It was pruned as non-source, but the projection contracts cite ADR-011 §2 and nothing in the contract tree says where that ADR lives.

## Native CLI distribution (2026-10-28, branch feat/native-cli-distribution)

1. [x] Committed `1180ed1`, pushed `feat/native-cli-distribution`, opened PR #164. `Package Native CLI` run 40687663700 passed linux amd64/arm64, macOS universal, and Windows; PR CI run 40689541396 is fully green including `package-linux`.
2. [ ] Copy `pkg-linux-arm64/domainforge_0.21.2_arm64.deb` (SHA-256 `aaa26ab3827092d5d641d21de28a739f24749e2c5fe2459915e25042a29f0ddc`) to the Jetson, install with `sudo apt-get install ./domainforge_0.21.2_arm64.deb`, and run `packaging/smoke.sh /usr/bin/domainforge ... 0.21.2`. Expected outcome: `smoke: PASS`.
3. [ ] Merge PR #164, then cut the next unified release; `deploy.yml` attaches the native assets only if all four platforms pass and all `built-from` files match the tag commit. Expected outcome: release assets plus `SHA256SUMS`, with provenance attestations on public-repo runs.
4. [ ] Before claiming signed installers, add Apple Developer ID + notarization and an Authenticode certificate (currently intentionally unsigned; see `docs/distribution/native-cli.md`).

## Rego and OpenShell projection follow-up (2026-10-12)

1. `regorus` 0.12.0 was evaluated on 2026-10-12 and cannot evaluate the emitted bundle (0/605 corpus inputs; nested-comprehension and statement-scheduling errors). Re-evaluate on a later `regorus` release before considering embedded evaluation; OPA 1.21.1 stays the reference evaluator.
2. Verify an OpenShell provider mapping for credential-bound flows. Expected outcome: credential-bound flows can project, or the refusal is kept with the verified reason recorded.
3. Decide whether the evaluator's NULL handling becomes consistent (debt D12 in `OBSERVED_DEBT.md`). Expected outcome: one documented three-valued semantics, with `lib.rego` and the differential tests updated in the same change.

## serde-saphyr migration follow-up (2026-10-12)

1. Decide the clippy gate: fix the two pre-existing `unnecessary_map_or` lints (or allow them), then rerun `cargo clippy -p domainforge-core --all-targets --features cli -- -D warnings`. Expected outcome: exit 0.
2. Commit with a conventional message. `feat(core): ...` with a `Compatibility:` body note (MSRV 1.89, AsyncAPI quoting) and NO `BREAKING CHANGE` footer; release-please with default pre-1.0 settings turns `feat` into 0.19.0 -> 0.20.0, but a breaking footer would turn it into 1.0.0. Expected outcome: minor bump. The owner must confirm the bump.
3. Owner decision on pinned bytes: no repo golden or hash covers AsyncAPI output, and `ASYNCAPI_VERSION` is the spec version, not a projection format version, so no bump was made. Confirm that. Run `just prove` to refresh the untracked evidence pack.

The fallible CEP world mint fix is complete: the regression and envelope suites pass (27 tests, serial run), with fmt and CLI Clippy clean. Continue the release follow-up below.

## world_ref follow-up (2026-10-04)

1. `feat/world-ref` is merged (#132, 86aaf6f). Do not cut a release from it alone; wait for #133 (expected release 0.19.0). Expected outcome: `world_ref` is published in `domainforge-core` (crates.io) and `@godspeedai/domainforge` (npm).
2. Merge #133 (world-bound `semantic_snapshot`), then let release-please cut one release carrying both. Expected outcome: `world_ref` and the world-bound snapshot are published together.
3. Bump every consumer (sea-forge, Cognate, RealityTrace and their pinned constants) to that release together. Expected outcome: no version skew, as in Stage 1 of the cross-repo migration.

The 2026-09-26 Turtle IRI delimiter fix has no remaining code or test steps. If this task later enables CodeRabbit review or provides graft, review the current diff and rebuild the index; then continue the repository priorities below.

Current handoff (2026-09-25): `fix/debt-003-domainforge-accessors` merged to `main` and pushed; release-please opens the release PR from the `feat` commit (expect a minor bump from 0.17.0). Watch for the release PR titled `chore: release ...`, merge it to publish `@godspeedai/domainforge` plus the Python/Rust artifacts, then report the new version number for the Cognate pin bump. D8–D10 debt entries carry their fix evidence; fill `[RESOLVED <sha>]` with the merge commit at that point.

## 1. Maintain Documentation Synchronization upon ADR-014 Ratification

When `docs/specs/ADR-014-application-review-and-approval-contract.md` is ratified and Milestone 1 implementation begins, update `docs/subsystems/application-contracts.md` and `docs/reference/cli-reference.md` to reflect the settled inspection, review, and semantic approval commands. Expected outcome: documentation remains 100% synchronized with the implementation without drift.

## 2. Close the RDF completeness gaps: `ResourceInstance` identity and `to_graph()` reconstruction

`ResourceInstance` is the one declared concept still missing from RDF output — its identity is `Uuid::new_v4()`, so projecting it today would break the byte-identical output guarantee. Separately, `KnowledgeGraph::to_graph()` reconstructs `Entity`/`Resource`/`Flow`/`Relation` from Turtle but not the `sea:EntityInstance`/`sea:Policy` triples `to_turtle()` now emits. Expected outcome: a content-derived `ConceptId` for `ResourceInstance`, plus either a `to_graph()` that reconstructs instances/policies or one that errors instead of silently dropping them.

## 3. Decide whether policies should lower into SHACL

Policies currently project as individuals carrying their normalized expression; they are not translated into SHACL constraints, because a partial translation would silently change what a policy means. Expected outcome: either an explicit decision to keep policies stated-only, or a specification of the exact expression subset SHACL can carry faithfully plus the rejection behavior for the rest.
- Rust toolchain: recheck `rustup check` at each stable release and follow "Updating the Rust toolchain" in CONTRIBUTING.md; devbox could not be verified locally (Nix cache timeout), so confirm `devbox run -- rustc --version` prints 1.99.0.

## Devin onboarding (external settlement, 2026-10-13)

1. After .devin/ merges to main, index/regenerate the public DomainForge repository in Devin at Low/free DeepWiki effort; check page coverage of the 30 declared topics. Expected outcome: actual sourced wiki pages and diagrams, not just configuration presence.
2. Devin Settings > Environment > Blueprints: sync the Git-backed .devin/blueprint.yaml and build an environment snapshot; inspect logs. Expected outcome: successful Rust/Bun/Python dependency installation with no paid providers, secrets or heavyweight external proof engines.
3. Run a focused Rust proof and branch CI as appropriate; preserve existing production/release gates. Expected outcome: separate verified proof for the specific change, without overclaiming full binding or OPA/OpenShell settlement.

## GodSpeed glossary consolidation (2026-11-20)

Reconciled `GLOSSARY.md` against its owner contracts and source. Cross-checked glossary targets, source links and the eleven semantic scenarios. Runtime and proof behavior are outside this change.

//! "Signature required" is proven against host-supplied keys, never against the
//! pack's own `trust.signature_state`.

use domainforge_core::semantic_pack::*;

fn input() -> PackBuildInput {
    PackBuildInput {
        org_id: "test-org".to_string(),
        domain_id: "test-domain".to_string(),
        pack_version: "1.0.0".to_string(),
        meaning_version: "1.0.0".to_string(),
        approval: ApprovalState::Candidate,
        concepts: vec![ConceptDef {
            id: "supplier".to_string(),
            canonical_name: "Supplier".to_string(),
            kind: ConceptKind::Entity,
            status: ConceptStatus::Active,
            definition: ConceptDefinition {
                text: "A party that provides goods".to_string(),
                definition_hash: String::new(),
                decision_ref: "dec_supplier".to_string(),
            },
            owner: "owner@test.com".to_string(),
            source_refs: vec![],
            examples: vec![],
            counterexamples: vec![],
            allowed_predicates: vec![],
            valid_contexts: vec![],
        }],
        relations: vec![],
        metrics: vec![],
        dimensions: vec![],
        units: vec![],
        aliases: vec![],
        mapping_rules: vec![],
        review_records: vec![],
        previous_pack: None,
        allow_first_approved_version: false,
        source_graph_hash: "sha256:test".to_string(),
    }
}

fn unsigned_pack() -> SemanticPack {
    build_semantic_pack(input()).unwrap().pack
}

fn options(trusted_public_keys: Vec<String>) -> ValidationOptions {
    ValidationOptions {
        require_signed_pack: true,
        trusted_public_keys,
        ..ValidationOptions::default()
    }
}

fn assert_blocked(pack: &SemanticPack, keys: Vec<String>, code: SemanticDiagnosticCode) {
    let result = validate_graph_with_pack(pack, "test://source", &options(keys));
    assert_eq!(result.status, SemanticValidationStatus::Blocked);
    assert_eq!(result.diagnostics[0].code, code);
}

#[test]
fn self_declared_signed_without_signature_is_blocked() {
    let mut pack = unsigned_pack();
    pack.trust.signature_state = SignatureState::Signed;
    pack.trust.signed_by = Some("anyone".to_string());
    assert_blocked(&pack, vec![], SemanticDiagnosticCode::PackUnsigned);
}

#[cfg(not(feature = "signing"))]
#[test]
fn without_signing_feature_required_signature_is_blocked() {
    let mut pack = unsigned_pack();
    pack.trust.signature_state = SignatureState::Signed;
    pack.trust.signature = Some("AAAA".to_string());
    assert_blocked(
        &pack,
        vec!["key".to_string()],
        SemanticDiagnosticCode::PackSignatureInvalid,
    );
}

#[cfg(feature = "signing")]
mod signed {
    use super::*;
    use ed25519_dalek::pkcs8::{EncodePrivateKey, EncodePublicKey};

    fn keypair(seed: u8) -> (Vec<u8>, String) {
        let key = ed25519_dalek::SigningKey::from_bytes(&[seed; 32]);
        (
            key.to_pkcs8_pem(Default::default())
                .unwrap()
                .as_bytes()
                .to_vec(),
            key.verifying_key()
                .to_public_key_pem(Default::default())
                .unwrap(),
        )
    }

    fn signed_pack(seed: u8) -> SemanticPack {
        let mut pack = unsigned_pack();
        let output = sign_pack(&pack, &keypair(seed).0).unwrap();
        pack.trust.signature_state = SignatureState::Signed;
        pack.trust.signature = Some(output.signature);
        pack.trust.signature_alg = Some(output.signature_alg);
        pack
    }

    fn assert_accepted(pack: &SemanticPack, keys: Vec<String>) {
        let result = validate_graph_with_pack(pack, "test://source", &options(keys));
        assert_ne!(result.status, SemanticValidationStatus::Blocked);
        assert!(!result.unsigned_fixture_bypass_used);
    }

    #[test]
    fn correct_key_passes() {
        assert_accepted(&signed_pack(7), vec![keypair(7).1]);
    }

    #[test]
    fn any_of_several_trusted_keys_passes() {
        assert_accepted(&signed_pack(7), vec![keypair(9).1, keypair(7).1]);
    }

    #[test]
    fn wrong_key_is_blocked() {
        assert_blocked(
            &signed_pack(7),
            vec![keypair(9).1],
            SemanticDiagnosticCode::PackSignatureInvalid,
        );
    }

    #[test]
    fn no_key_is_blocked() {
        assert_blocked(
            &signed_pack(7),
            vec![],
            SemanticDiagnosticCode::PackSignatureInvalid,
        );
    }

    #[test]
    fn unparsable_trusted_key_is_blocked() {
        assert_blocked(
            &signed_pack(7),
            vec![keypair(7).1, "not a pem".to_string()],
            SemanticDiagnosticCode::PackSignatureInvalid,
        );
    }

    #[test]
    fn tampered_content_with_old_signature_is_blocked() {
        let mut pack = signed_pack(7);
        pack.concepts[0].definition.text = "tampered".to_string();
        assert_blocked(
            &pack,
            vec![keypair(7).1],
            SemanticDiagnosticCode::PackSignatureInvalid,
        );
    }

    #[test]
    fn pack_supplied_key_does_not_vouch_for_itself() {
        let mut pack = signed_pack(9);
        pack.trust.signed_by = Some(keypair(9).1);
        assert_blocked(
            &pack,
            vec![keypair(7).1],
            SemanticDiagnosticCode::PackSignatureInvalid,
        );
    }

    #[cfg(feature = "cli")]
    mod cli {
        use super::*;
        use assert_cmd::Command;

        fn run(pack: &SemanticPack, keys: &[u8]) -> i32 {
            let dir = tempfile::tempdir().unwrap();
            let pack_path = dir.path().join("pack.json");
            std::fs::write(&pack_path, serde_json::to_string(pack).unwrap()).unwrap();
            let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("domainforge"));
            cmd.args(["pack", "validate", "--require-signature", "--pack"])
                .arg(&pack_path);
            for seed in keys {
                let key_path = dir.path().join(format!("{seed}.pem"));
                std::fs::write(&key_path, keypair(*seed).1).unwrap();
                cmd.arg("--trusted-key").arg(key_path);
            }
            cmd.output().unwrap().status.code().unwrap()
        }

        #[test]
        fn cli_enforces_trusted_keys_without_inputs() {
            let pack = signed_pack(7);
            assert_eq!(run(&pack, &[7]), 0);
            assert_eq!(run(&pack, &[9, 7]), 0);
            assert_eq!(run(&pack, &[9]), 4);
            assert_eq!(run(&pack, &[]), 4);

            let mut tampered = pack.clone();
            tampered.concepts[0].definition.text = "tampered".to_string();
            assert_eq!(run(&tampered, &[7]), 4);

            let mut claimed = unsigned_pack();
            claimed.trust.signature_state = SignatureState::Signed;
            assert_eq!(run(&claimed, &[7]), 3);
        }
    }
}

//! Runnable property and sensitivity examples for a two-octet wire word.
//!
//! The contract puts the most significant eight bits in the first octet.
//! The byte properties derive from that contract independently of the codec.
//!
//! From this directory, after fetching the locked dependencies, run:
//! cargo test --offline --locked --manifest-path proptest-example/Cargo.toml
//!
//! Pairs with skills/proptest/SKILL.md and strategy-examples.md.

pub fn encode(word: u16) -> [u8; 2] {
    word.to_be_bytes()
}

pub fn decode(bytes: [u8; 2]) -> u16 {
    u16::from_be_bytes(bytes)
}

/// Exercises the wire-word codec and the Proptest runner controls.
///
/// `wire_word_roundtrips` checks the round trip and
/// `wire_bytes_follow_the_contract` checks the most significant byte contract
/// independently of the codec. The sensitivity controls exercise Proptest's
/// failure and shrinking semantics rather than the codec. The module tests the
/// public `encode` and `decode` functions in the parent module and runs with
/// `cargo test --offline --locked --manifest-path proptest-example/Cargo.toml`.
#[cfg(test)]
mod tests {
    use super::{decode, encode};
    use proptest::prelude::*;
    use proptest::test_runner::{
        Config, RngAlgorithm, TestError, TestRng, TestRunner,
    };
    use std::cell::Cell;

    proptest! {
        #[test]
        fn wire_word_roundtrips(word in any::<u16>()) {
            prop_assert_eq!(decode(encode(word)), word);
        }

        #[test]
        fn wire_bytes_follow_the_contract(word in any::<u16>()) {
            let bytes = encode(word);
            prop_assert_eq!(u16::from(bytes[0]), word / 256);
            prop_assert_eq!(u16::from(bytes[1]), word % 256);
        }
    }

    #[test]
    fn wire_word_known_answer() {
        assert_eq!(encode(0x1234), [0x12, 0x34]);
        assert_eq!(decode([0x12, 0x34]), 0x1234);
    }

    // These controls exercise Proptest's failure and shrinking semantics;
    // the codec itself is guarded by `wire_word_roundtrips`,
    // `wire_bytes_follow_the_contract` and `wire_word_known_answer`.
    fn control_runner() -> TestRunner {
        // The deliberate failures below must not pollute regression files.
        // Production properties retain Proptest's failure persistence.
        //
        // Pin the settings an ambient Proptest environment could otherwise
        // supply. These controls assert exact shrink results and must run
        // every case, so they run in process, with a fixed positive case
        // count, without a timeout or a shrink budget that `PROPTEST_FORK`,
        // `PROPTEST_CASES`, `PROPTEST_TIMEOUT`, `PROPTEST_MAX_SHRINK_TIME` or
        // `PROPTEST_MAX_SHRINK_ITERS` could change.
        TestRunner::new_with_rng(
            Config {
                failure_persistence: None,
                cases: 256,
                fork: false,
                timeout: 0,
                max_shrink_time: 0,
                max_shrink_iters: 1_000,
                ..Config::default()
            },
            TestRng::deterministic_rng(RngAlgorithm::ChaCha),
        )
    }

    #[test]
    fn wrong_endian_pair_survives_roundtrips() {
        let result = control_runner().run(&any::<u16>(), |word| {
            let bytes = word.to_le_bytes();
            prop_assert_eq!(u16::from_le_bytes(bytes), word);
            Ok(())
        });
        assert!(result.is_ok(), "the mutually wrong pair still round-trips");
    }

    #[test]
    fn byte_contract_rejects_wrong_endian_pair() {
        let result = control_runner().run(&(1u16..=255), |word| {
            let bytes = word.to_le_bytes();
            prop_assert_eq!(u16::from(bytes[0]), word / 256, "wire byte 0");
            Ok(())
        });
        match result {
            Err(TestError::Fail(reason, word)) => {
                assert!(reason.to_string().contains("wire byte 0"));
                assert_eq!(word, 1, "the intended byte property fails and shrinks");
            }
            other => panic!("expected the intended byte-property failure, got {other:?}"),
        }
    }

    #[test]
    fn property_body_panic_fails_and_shrinks() {
        let first = Cell::new(None);
        let result = control_runner().run(&(5u32..100), |value| {
            if first.get().is_none() {
                first.set(Some(value));
            }
            assert!(value < 5, "deliberate property-body panic");
            Ok(())
        });
        match result {
            Err(TestError::Fail(reason, value)) => {
                assert!(reason.to_string().contains("deliberate property-body panic"));
                assert_eq!(value, 5, "ordinary property-body panics can shrink");
                assert!(first.get().is_some_and(|initial| initial > value));
            }
            other => panic!("expected the intended property-body panic, got {other:?}"),
        }
    }
}

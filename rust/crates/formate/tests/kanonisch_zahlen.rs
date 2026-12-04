//! Seeded round-trip test for RFC 8785 number form in `formate`.
//!
//! This test verifies that numbers serialized with `formate::kette::kanonisch`
//! can be parsed back to the same value and comply with RFC 8785 formatting rules.

use formate::kette::kanonisch;
use serde_json::json;

/// SplitMix64 PRNG (from `rust/crates/rasterauszug/tests/robust.rs`).
///
/// This is a simple, fast PRNG that provides good statistical properties.
/// We use a fixed seed to ensure reproducible test results.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// Creates a new SplitMix64 generator with the given seed.
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Returns the next 64-bit random number.
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
}

#[test]
fn test_kanonisch_zahlen_roundtrip() {
    // Fixed seed for reproducible test results
    const SEED: u64 = 0x123456789abcdef0;
    const NUM_TESTS: usize = 100_000;

    let mut rng = SplitMix64::new(SEED);

    for i in 0..NUM_TESTS {
        // Generate a random 64-bit pattern
        let bits = rng.next();
        let x = f64::from_bits(bits);

        // Skip NaN and infinite values
        if !x.is_finite() {
            continue;
        }

        // Serialize the number
        let serialized = kanonisch(&json!(x));
        let serialized_str = serialized.as_str().expect("serialized JSON should be a string");

        // Parse it back
        let parsed: f64 = serialized_str.parse().expect("serialized number should parse back to f64");

        // Handle -0.0 specially (RFC 8785 requires it to be written as "0")
        let original = if x == 0.0 && x.signum() == -1.0 {
            0.0
        } else {
            x
        };

        // Assert that the round-trip preserves the value
        assert_eq!(original, parsed,
            "Round-trip failed for iteration {} with seed 0x{:016x}: original = {}, serialized = {}",
            i, SEED, original, serialized_str);

        // Verify RFC 8785 shape rules
        verify_rfc8785_shape(&serialized_str, original, i, SEED);
    }
}

/// Verify the shape rules of RFC 8785 section 3.2.2.3.
fn verify_rfc8785_shape(serialized: &str, original: f64, iteration: usize, seed: u64) {
    // Rule 1: No leading '+'
    assert!(!serialized.starts_with('+'),
        "RFC 8785 violation: serialized number '{}' has leading '+' (iteration {}, seed 0x{:016x})",
        serialized, iteration, seed);

    // Rule 2: No capital 'E'
    assert!(!serialized.contains('E'),
        "RFC 8785 violation: serialized number '{}' contains capital 'E' (iteration {}, seed 0x{:016x})",
        serialized, iteration, seed);

    // Rule 3: No exponent with a leading zero (e.g., "e+05" is invalid, "e+5" is valid)
    if let Some(e_pos) = serialized.find('e') {
        let exponent_part = &serialized[e_pos + 1..];
        if exponent_part.starts_with('+') {
            let exponent_num = &exponent_part[1..];
            assert!(!exponent_num.starts_with('0') || exponent_num == "0",
                "RFC 8785 violation: serialized number '{}' has exponent with leading zero (iteration {}, seed 0x{:016x})",
                serialized, iteration, seed);
        }
    }

    // Rule 4: Plain integer form for integers below 1e21
    if original.fract() == 0.0 && original.abs() < 1e21 {
        assert!(!serialized.contains('.') && !serialized.contains('e'),
            "RFC 8785 violation: integer {} below 1e21 should be in plain integer form, got '{}' (iteration {}, seed 0x{:016x})",
            original, serialized, iteration, seed);
    }
}

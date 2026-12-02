use cow::derive::exceptions::{decode, encode};
use cow::derive::nvfp4::{
    e2m1_code, e4m3_to_f32, f32_to_bf16_bytes, pack_codes, predict_codes, unpack_codes,
};
use cow::derive::{derive_child, recipe_id, reconstruct, DerivedPayload, RECIPE_VERSION};

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }
    fn unit(&mut self) -> f32 {
        self.next() as f32 / (1u32 << 31) as f32
    }
}

fn bf16(vals: &[f32]) -> Vec<u8> {
    vals.iter().flat_map(|&v| f32_to_bf16_bytes(v)).collect()
}

#[test]
fn e4m3_golden_values() {
    assert_eq!(e4m3_to_f32(0x00), 0.0);
    assert!(e4m3_to_f32(0x80).is_sign_negative() && e4m3_to_f32(0x80) == 0.0);
    assert_eq!(e4m3_to_f32(0x01), 2f32.powi(-9));
    assert_eq!(e4m3_to_f32(0x07), 7.0 * 2f32.powi(-9));
    assert_eq!(e4m3_to_f32(0x08), 2f32.powi(-6));
    assert_eq!(e4m3_to_f32(0x38), 1.0);
    assert_eq!(e4m3_to_f32(0xb8), -1.0);
    assert_eq!(e4m3_to_f32(0x7e), 448.0);
    assert_eq!(e4m3_to_f32(0xfe), -448.0);
    assert!(e4m3_to_f32(0x7f).is_nan() && e4m3_to_f32(0xff).is_nan());
}

#[test]
fn e2m1_levels_and_midpoints() {
    let levels = [0.0f32, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0];
    for (i, &l) in levels.iter().enumerate() {
        assert_eq!(e2m1_code(l), i as u8);
        assert_eq!(e2m1_code(-l), if l == 0.0 { 0 } else { 8 | i as u8 });
    }
    // Exact midpoints go to the even index; just above goes up one.
    let mids = [0.25f32, 0.75, 1.25, 1.75, 2.5, 3.5, 5.0];
    let even = [0u8, 2, 2, 4, 4, 6, 6];
    for (i, &m) in mids.iter().enumerate() {
        assert_eq!(e2m1_code(m), even[i], "tie at {m}");
        assert_eq!(e2m1_code(-m), 8 | even[i]);
        assert_eq!(e2m1_code(f32::from_bits(m.to_bits() + 1)), i as u8 + 1);
        assert_eq!(e2m1_code(f32::from_bits(m.to_bits() - 1)), i as u8);
    }
    assert_eq!(e2m1_code(100.0), 7);
    assert_eq!(e2m1_code(-100.0), 15);
}

#[test]
fn small_negative_keeps_sign_and_negative_zero_input_does_not() {
    assert_eq!(e2m1_code(-0.1), 8);
    assert_eq!(e2m1_code(-0.0), 0);
    let p = predict_codes(&bf16(&[-0.0, -0.1]), &[0x38], 1.0, 16).unwrap();
    assert_eq!(p, vec![0, 8]);
}

#[test]
fn predict_applies_scale_product_and_subnormal_scale() {
    // s = 3 * 2^-9 (code 0x03), g = 2: w = 6 * 2^-9 * 2 / 2... q = w / (s*g)
    let s = e4m3_to_f32(0x03);
    let g = 2.0f32;
    let w: Vec<f32> = [0.0, 1.0, 3.0, 4.0, 6.0, -2.0]
        .iter()
        .map(|l| l * s * g)
        .collect();
    let p = predict_codes(&bf16(&w), &[0x03], g, 16).unwrap();
    assert_eq!(p.len(), 6);
    assert_eq!(p[0], 0);
    assert_eq!(p[5], 8 | 4);
}

#[test]
fn predict_rejects_bad_shapes() {
    assert!(predict_codes(&[0, 0, 0], &[0x38], 1.0, 16).is_err());
    assert!(predict_codes(&[0; 4], &[], 1.0, 16).is_err());
    assert!(predict_codes(&[0; 4], &[0x38], 1.0, 0).is_err());
}

#[test]
fn recipe_identity_is_stable() {
    assert_eq!(RECIPE_VERSION, 1);
    assert!(recipe_id().ends_with("-v1"));
}

#[test]
fn pack_unpack_handles_odd_counts() {
    let codes = [1u8, 2, 3, 4, 5];
    let packed = pack_codes(&codes);
    assert_eq!(packed, vec![0x21, 0x43, 0x05]);
    assert_eq!(unpack_codes(&packed, 5).unwrap(), codes);
    assert!(unpack_codes(&[0x21, 0x43, 0x15], 5).is_err());
    assert!(unpack_codes(&packed, 7).is_err());
}

fn random_codes(rng: &mut Lcg, n: usize) -> Vec<u8> {
    (0..n).map(|_| (rng.next() & 15) as u8).collect()
}

#[test]
fn exceptions_round_trip_none_many_all_and_odd() {
    let mut rng = Lcg(7);
    for &n in &[0usize, 1, 2, 7, 64, 1001] {
        let pred = random_codes(&mut rng, n);
        let none = encode(&pred, &pred).unwrap();
        assert_eq!(decode(&pred, &none).unwrap(), pred);
        let mut many = pred.clone();
        for c in many.iter_mut() {
            if rng.next().is_multiple_of(3) {
                *c = (*c + 1 + (rng.next() % 15) as u8) & 15;
            }
        }
        let e = encode(&many, &pred).unwrap();
        assert_eq!(decode(&pred, &e).unwrap(), many);
        let all: Vec<u8> = pred
            .iter()
            .map(|&c| (c + 1 + (rng.next() % 15) as u8) & 15)
            .collect();
        let e = encode(&all, &pred).unwrap();
        assert_eq!(decode(&pred, &e).unwrap(), all);
    }
}

#[test]
fn exceptions_single_far_flip_round_trips() {
    let pred = vec![3u8; 100_000];
    let mut actual = pred.clone();
    actual[99_999] = 4;
    let e = encode(&actual, &pred).unwrap();
    assert!(e.len() < 64);
    assert_eq!(decode(&pred, &e).unwrap(), actual);
}

#[test]
fn encode_rejects_mismatched_or_wide_codes() {
    assert!(encode(&[1], &[1, 2]).is_err());
    assert!(encode(&[16], &[0]).is_err());
}

#[test]
fn corrupt_exception_streams_error_without_panic() {
    let mut rng = Lcg(11);
    let pred = random_codes(&mut rng, 300);
    let mut actual = pred.clone();
    for i in (0..300).step_by(7) {
        actual[i] = (actual[i] + 1) & 15;
    }
    let good = encode(&actual, &pred).unwrap();
    assert_eq!(decode(&pred, &good).unwrap(), actual);
    // Every truncation fails.
    for cut in 0..good.len() {
        assert!(decode(&pred, &good[..cut]).is_err(), "cut {cut}");
    }
    // Extra trailing bytes fail.
    let mut longer = good.clone();
    longer.push(0);
    assert!(decode(&pred, &longer).is_err());
    // Arbitrary single-byte corruptions never panic and never exceed length.
    for i in 0..good.len() {
        for v in [0x00u8, 0xff, 0x55, 0x80] {
            let mut bad = good.clone();
            bad[i] = v;
            if let Ok(out) = decode(&pred, &bad) {
                assert_eq!(out.len(), pred.len());
            }
        }
    }
    // Huge declared counts are rejected before allocation.
    let mut huge = good.clone();
    huge[1..9].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(decode(&pred, &huge).is_err());
    let mut huge_gap = good.clone();
    huge_gap[9..17].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(decode(&pred, &huge_gap).is_err());
    let mut bad_k = good.clone();
    bad_k[0] = 200;
    assert!(decode(&pred, &bad_k).is_err());
    // Unterminated unary run.
    let mut ones = vec![
        0u8, 1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0x10,
    ];
    assert!(decode(&pred, &ones).is_err());
    ones.clear();
    assert!(decode(&pred, &ones).is_err());
}

fn encode_scale(target: f32) -> u8 {
    (0u8..0x7f)
        .min_by(|&a, &b| {
            (e4m3_to_f32(a) - target)
                .abs()
                .partial_cmp(&(e4m3_to_f32(b) - target).abs())
                .unwrap()
        })
        .unwrap()
}

struct Synthetic {
    parent: Vec<u8>,
    scales: Vec<u8>,
    g: f32,
    actual: Vec<u8>,
}

fn synthetic(blocks: usize, flip_per_mille: u32, seed: u64) -> Synthetic {
    let mut rng = Lcg(seed);
    let g = 0.01f32;
    let n = blocks * 16;
    let w: Vec<f32> = (0..n)
        .map(|_| (rng.unit() + rng.unit() + rng.unit() - 1.5) * 0.2)
        .collect();
    let mut scales = Vec::new();
    for b in w.chunks(16) {
        let amax = b.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        scales.push(encode_scale(amax / 6.0 / g));
    }
    let parent = bf16(&w);
    let pred = predict_codes(&parent, &scales, g, 16).unwrap();
    let actual: Vec<u8> = pred
        .iter()
        .map(|&c| {
            if rng.next() % 1000 >= flip_per_mille {
                return c;
            }
            let (sign, mag) = (c & 8, c & 7);
            let m = match mag {
                0 => 1,
                7 => 6,
                m if rng.next().is_multiple_of(2) => m - 1,
                m => m + 1,
            };
            sign | m
        })
        .collect();
    Synthetic {
        parent,
        scales,
        g,
        actual: pack_codes(&actual),
    }
}

#[test]
fn derive_and_reconstruct_exactly_with_small_payload() {
    let s = synthetic(2048, 25, 99);
    let payload = derive_child(&s.parent, &s.scales, s.g, &s.actual).unwrap();
    assert!(payload.flip_count > 400, "flips {}", payload.flip_count);
    assert!(
        payload.exceptions.len() * 100 < s.actual.len() * 8,
        "payload {} of {}",
        payload.exceptions.len(),
        s.actual.len()
    );
    assert_eq!(
        reconstruct(&s.parent, &s.scales, s.g, &payload).unwrap(),
        s.actual
    );
}

#[test]
fn derive_with_no_flips_and_odd_element_count() {
    let mut rng = Lcg(5);
    let w: Vec<f32> = (0..21).map(|_| rng.unit() - 0.5).collect();
    let parent = bf16(&w);
    let scales = vec![
        encode_scale(0.5 / 6.0 / 0.01),
        encode_scale(0.5 / 6.0 / 0.01),
    ];
    let pred = predict_codes(&parent, &scales, 0.01, 16).unwrap();
    let packed = pack_codes(&pred);
    let p = derive_child(&parent, &scales, 0.01, &packed).unwrap();
    assert_eq!(p.flip_count, 0);
    assert_eq!(reconstruct(&parent, &scales, 0.01, &p).unwrap(), packed);

    let mut actual = pred.clone();
    actual[20] ^= 1;
    actual[0] ^= 2;
    let packed = pack_codes(&actual);
    let p = derive_child(&parent, &scales, 0.01, &packed).unwrap();
    assert_eq!(p.flip_count, 2);
    assert_eq!(reconstruct(&parent, &scales, 0.01, &p).unwrap(), packed);
}

#[test]
fn derive_with_every_element_flipped() {
    let s = synthetic(8, 0, 3);
    let pred = predict_codes(&s.parent, &s.scales, s.g, 16).unwrap();
    let all: Vec<u8> = pred.iter().map(|&c| c ^ 1).collect();
    let packed = pack_codes(&all);
    let p = derive_child(&s.parent, &s.scales, s.g, &packed).unwrap();
    assert_eq!(p.flip_count, 128);
    assert_eq!(reconstruct(&s.parent, &s.scales, s.g, &p).unwrap(), packed);
}

#[test]
fn derive_rejects_wrong_lengths_and_tampered_payloads() {
    let s = synthetic(4, 50, 8);
    assert!(derive_child(&s.parent, &s.scales, s.g, &s.actual[1..]).is_err());
    assert!(derive_child(&s.parent, &s.scales[1..], s.g, &s.actual).is_err());
    let p = derive_child(&s.parent, &s.scales, s.g, &s.actual).unwrap();
    let wrong = DerivedPayload {
        exceptions: p.exceptions.clone(),
        flip_count: p.flip_count + 1,
    };
    assert!(reconstruct(&s.parent, &s.scales, s.g, &wrong).is_err());
    let cut = DerivedPayload {
        exceptions: p.exceptions[..p.exceptions.len() - 1].to_vec(),
        ..p
    };
    assert!(reconstruct(&s.parent, &s.scales, s.g, &cut).is_err());
}

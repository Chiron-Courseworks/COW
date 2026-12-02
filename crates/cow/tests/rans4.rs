use cow::{ctx, rans};

struct Xs(u64);
impl Xs {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn unit(&mut self) -> f64 {
        ((self.next() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
    fn gauss(&mut self) -> f64 {
        let (a, b) = (self.unit(), self.unit());
        (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    }
}

fn random(seed: u64, n: usize) -> Vec<u8> {
    let mut r = Xs(seed);
    (0..n).map(|_| (r.next() >> 24) as u8).collect()
}

fn skewed(seed: u64, n: usize) -> Vec<u8> {
    let mut r = Xs(seed);
    (0..n)
        .map(|_| (((r.next() >> 20) as u32).leading_zeros() as u8).wrapping_mul(3))
        .collect()
}

fn roundtrip(d: &[u8]) {
    let enc = rans::encode(d);
    assert_eq!(rans::decode(&enc).unwrap(), d, "len {}", d.len());
}

#[test]
fn roundtrips_boundary_lengths() {
    for n in [0usize, 1, 2, 3, 4, 5, 7, 8, 9, 1000, 4099] {
        roundtrip(&skewed(n as u64 + 1, n));
        roundtrip(&random(n as u64 + 7, n));
    }
}

#[test]
fn roundtrips_special_distributions() {
    for n in [1usize, 3, 4, 5, 4099, 70_001] {
        roundtrip(&vec![0x5a; n]);
        let two: Vec<u8> = (0..n).map(|i| if i % 7 < 2 { 3 } else { 250 }).collect();
        roundtrip(&two);
        let all: Vec<u8> = (0..n).map(|i| (i % 256) as u8).collect();
        roundtrip(&all);
    }
    let mut r = Xs(99);
    let rare: Vec<u8> = (0..100_000)
        .map(|_| {
            if r.next().is_multiple_of(5000) {
                (r.next() & 255) as u8
            } else {
                0
            }
        })
        .collect();
    roundtrip(&rare);
    roundtrip(&skewed(5, 300_000));
}

#[test]
fn compresses_skewed_data() {
    let d = skewed(11, 200_000);
    assert!(rans::encode(&d).len() < d.len() / 2);
}

#[test]
fn truncated_streams_error() {
    let d = skewed(3, 50);
    let enc = rans::encode(&d);
    for cut in 0..enc.len().min(601) {
        assert!(rans::decode(&enc[..cut]).is_err(), "cut {cut}");
    }
    let mut extra = enc.clone();
    extra.push(0);
    assert!(rans::decode(&extra).is_err());
}

#[test]
fn flipped_bytes_never_panic() {
    for n in [1usize, 5, 64, 2000] {
        let enc = rans::encode(&skewed(n as u64, n));
        for i in 0..enc.len().min(700) {
            for mask in [0x01u8, 0x80, 0xff] {
                let mut b = enc.clone();
                b[i] ^= mask;
                let _ = rans::decode_bounded(&b, 1 << 20);
            }
        }
    }
}

#[test]
fn context_coder_roundtrips_with_interleaving() {
    let (rows, cols) = (64usize, 257usize);
    let mut r = Xs(2024);
    let mut data = Vec::new();
    for _ in 0..rows {
        let sigma = 2f64.powf(-8.0 + 8.0 * r.unit());
        for _ in 0..cols {
            let bits = ((r.gauss() * sigma) as f32).to_bits();
            data.extend_from_slice(&((bits >> 16) as u16).to_le_bytes());
        }
    }
    let enc = ctx::encode_bf16(&data, cols);
    assert_eq!(ctx::decode_bf16(&enc, data.len(), cols).unwrap(), data);
    for cut in (0..enc.len()).step_by(37) {
        assert!(
            ctx::decode_bf16(&enc[..cut], data.len(), cols).is_err(),
            "cut {cut}"
        );
    }
}

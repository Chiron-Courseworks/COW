use cow::{ctx, planes, rans};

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

/// BF16 rows drawn from Gaussians whose sigma differs per row.
fn scaled_rows(seed: u64, rows: usize, cols: usize) -> Vec<u8> {
    let mut r = Xs(seed);
    let mut out = Vec::with_capacity(rows * cols * 2);
    for _ in 0..rows {
        let sigma = 2f64.powf(-8.0 + 8.0 * r.unit());
        for _ in 0..cols {
            let bits = ((r.gauss() * sigma) as f32).to_bits();
            out.extend_from_slice(&((bits >> 16) as u16).to_le_bytes());
        }
    }
    out
}

fn plane_coded_len(data: &[u8]) -> usize {
    planes::split("BF16", data)
        .iter()
        .map(|p| rans::encode(p).len())
        .sum()
}

fn roundtrip(data: &[u8], cols: usize) -> Vec<u8> {
    let enc = ctx::encode_bf16(data, cols);
    assert_eq!(ctx::decode_bf16(&enc, data.len(), cols).unwrap(), data);
    enc
}

#[test]
fn bf16_roundtrips_edge_shapes() {
    let mut r = Xs(5);
    let random: Vec<u8> = (0..20_000).map(|_| r.next() as u8).collect();
    let constant: Vec<u8> = [0x80u8, 0x3f].repeat(5000);
    let n = random.len() / 2;
    for cols in [0, 1, 2, 7, 100, 128, n, n + 1, usize::MAX] {
        roundtrip(&random, cols);
        roundtrip(&constant, cols);
    }
    for len in [0usize, 1, 2, 3, 4, 5, 6, 33] {
        for cols in [0, 1, 2, 3] {
            roundtrip(&random[..len], cols);
        }
    }
    roundtrip(&random[..19_999], 100);
}

#[test]
fn context_coder_beats_planes_on_row_scaled_data() {
    let data = scaled_rows(9, 256, 4096);
    let enc = roundtrip(&data, 4096);
    assert_eq!(enc[0], 2, "context mode selected");
    assert!(enc.len() < plane_coded_len(&data));
    roundtrip(&data, 0);
    roundtrip(&data, 4097);
}

#[test]
fn corrupt_streams_error() {
    let data = scaled_rows(3, 128, 2048);
    let enc = roundtrip(&data, 2048);
    assert_eq!(enc[0], 2);
    for cut in [0, 1, 5, 20, enc.len() / 2, enc.len() - 1] {
        assert!(
            ctx::decode_bf16(&enc[..cut], data.len(), 2048).is_err(),
            "{cut}"
        );
    }
    let mut extra = enc.clone();
    extra.push(0);
    assert!(ctx::decode_bf16(&extra, data.len(), 2048).is_err());
    assert!(ctx::decode_bf16(&enc, data.len(), 255).is_err());
    assert!(ctx::decode_bf16(&enc, data.len() + 2, 256).is_err());
    assert!(ctx::decode_bf16(&enc, data.len(), 0).is_err());
    let mut bad_mode = enc.clone();
    bad_mode[0] = 9;
    assert!(ctx::decode_bf16(&bad_mode, data.len(), 2048).is_err());
    let mut r = Xs(1);
    for _ in 0..200 {
        let mut m = enc.clone();
        let i = (r.next() % m.len() as u64) as usize;
        m[i] ^= 1 << (r.next() % 8);
        if let Ok(v) = ctx::decode_bf16(&m, data.len(), 2048) {
            assert_eq!(v.len(), data.len());
        }
    }
    assert!(ctx::decode_bf16(&[], 4, 1).is_err());
}

#[test]
fn f32_exponent_split_roundtrips() {
    let mut r = Xs(8);
    let raw: Vec<u8> = (0..4096).map(|_| r.next() as u8).collect();
    let p = planes::split_f32_exp(&raw);
    assert_eq!(p.len(), 4);
    assert_eq!(planes::join_f32_exp(&p, raw.len()), raw);
    let odd = &raw[..4095];
    let p = planes::split_f32_exp(odd);
    assert_eq!(p.len(), 1);
    assert_eq!(planes::join_f32_exp(&p, odd.len()), odd);
    let p = planes::split_f32_exp(&[]);
    assert!(planes::join_f32_exp(&p, 0).is_empty());
    let one = 1.5f32.to_le_bytes();
    assert_eq!(planes::split_f32_exp(&one)[0], vec![127]);
}

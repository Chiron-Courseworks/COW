use std::time::Instant;

fn main() {
    let n = 256usize << 20;
    let mut s = 0x9e3779b97f4a7c15u64;
    let data: Vec<u8> = (0..n)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let r = (s >> 32) as u32;
            (r.leading_zeros() as u8).wrapping_mul(7) ^ (r as u8 & 3)
        })
        .collect();
    let t = Instant::now();
    let enc = cow::rans::encode(&data);
    let e = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let dec = cow::rans::decode(&enc).unwrap();
    let d = t.elapsed().as_secs_f64();
    assert_eq!(dec, data);
    let gib = n as f64 / (1u64 << 30) as f64;
    println!(
        "{:.2} GiB: encode {:.2} GiB/s, decode {:.2} GiB/s, ratio {:.3}",
        gib,
        gib / e,
        gib / d,
        enc.len() as f64 / n as f64
    );
}

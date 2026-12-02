use cow::{ExtractOpts, IngestOpts, Store};
use std::path::{Path, PathBuf};

struct Xs(u64);
impl Xs {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn bf16(seed: u64, n: usize) -> Vec<u8> {
    let mut r = Xs(seed);
    let mut out = Vec::with_capacity(n * 2);
    for _ in 0..n {
        let x = r.next();
        let exp = 112 + ((x & 7) + ((x >> 3) & 7)) as u16;
        let v: u16 = (((x >> 9) & 1) as u16) << 15 | exp << 7 | ((x >> 20) & 0x7f) as u16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn safetensors(tensors: &[(&str, usize, &[u8])]) -> Vec<u8> {
    let mut hdr = String::from("{");
    let mut off = 0;
    for (i, (name, cols, d)) in tensors.iter().enumerate() {
        if i > 0 {
            hdr.push(',');
        }
        hdr += &format!(
            "\"{name}\":{{\"dtype\":\"BF16\",\"shape\":[{},{}],\"data_offsets\":[{off},{}]}}",
            d.len() / 2 / cols,
            cols,
            off + d.len()
        );
        off += d.len();
    }
    hdr.push('}');
    let mut f = (hdr.len() as u64).to_le_bytes().to_vec();
    f.extend_from_slice(hdr.as_bytes());
    for (_, _, d) in tensors {
        f.extend_from_slice(d);
    }
    f
}

struct Fixture {
    dir: tempfile::TempDir,
    store: Store,
    file: Vec<u8>,
}

/// A store holding one multi-segment file: small chunks split each tensor into several
/// segments.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join(".cow")).unwrap();
    let a = bf16(1, 40 * 64);
    let b = bf16(2, 24 * 128);
    let file = safetensors(&[("a", 64, &a), ("b", 128, &b)]);
    let src = dir.path().join("src.safetensors");
    std::fs::write(&src, &file).unwrap();
    store
        .ingest_with(
            "m/model.safetensors",
            &src,
            IngestOpts { chunk_bytes: 1024 },
        )
        .unwrap();
    Fixture { dir, store, file }
}

const NAME: &str = "m/model.safetensors";

fn leftover_files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|rd| rd.map(|e| e.unwrap().path()).collect())
        .unwrap_or_default()
}

#[test]
fn one_byte_and_one_gib_budgets_are_bit_exact() {
    let fx = fixture();
    for (i, budget) in [1u64, 1 << 30].into_iter().enumerate() {
        let out = fx.dir.path().join(format!("out{i}"));
        let r = fx
            .store
            .extract(
                NAME,
                &out,
                ExtractOpts {
                    memory_budget_bytes: budget,
                    ..ExtractOpts::default()
                },
            )
            .unwrap();
        assert_eq!(std::fs::read(&r.path).unwrap(), fx.file);
    }
}

#[test]
fn drop_cache_disabled_extracts_bit_exact() {
    let fx = fixture();
    let out = fx.dir.path().join("out");
    let r = fx
        .store
        .extract(
            NAME,
            &out,
            ExtractOpts {
                drop_cache: false,
                ..ExtractOpts::default()
            },
        )
        .unwrap();
    assert_eq!(std::fs::read(&r.path).unwrap(), fx.file);
    assert!(ExtractOpts::default().drop_cache);
}

#[test]
fn tampered_blob_fails_extract_and_leaves_no_file() {
    let fx = fixture();
    let blobs = fx.dir.path().join(".cow").join("blobs");
    let victim = leftover_files(&blobs)
        .into_iter()
        .max_by_key(|p| std::fs::metadata(p).unwrap().len())
        .unwrap();
    let mut bytes = std::fs::read(&victim).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0x55;
    std::fs::write(&victim, &bytes).unwrap();

    for budget in [1u64, 1 << 30] {
        let out = fx.dir.path().join(format!("bad{budget}"));
        let r = fx.store.extract(
            NAME,
            &out,
            ExtractOpts {
                memory_budget_bytes: budget,
                ..ExtractOpts::default()
            },
        );
        assert!(r.is_err());
        assert!(
            leftover_files(&out).is_empty(),
            "failed extract left {:?}",
            leftover_files(&out)
        );
    }
}

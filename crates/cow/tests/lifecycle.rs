use cow::{Error, ExtractOpts, FileState, Store};
use std::path::Path;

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

fn safetensors(tensors: &[(&str, &[u8])]) -> Vec<u8> {
    let mut hdr = String::from("{");
    let mut off = 0;
    for (i, (name, d)) in tensors.iter().enumerate() {
        if i > 0 {
            hdr.push(',');
        }
        hdr += &format!(
            "\"{name}\":{{\"dtype\":\"BF16\",\"shape\":[{}],\"data_offsets\":[{off},{}]}}",
            d.len() / 2,
            off + d.len()
        );
        off += d.len();
    }
    hdr.push('}');
    let mut f = (hdr.len() as u64).to_le_bytes().to_vec();
    f.extend_from_slice(hdr.as_bytes());
    for (_, d) in tensors {
        f.extend_from_slice(d);
    }
    f
}

fn blob_totals(root: &Path) -> (usize, u64) {
    let mut n = 0;
    let mut b = 0;
    for e in std::fs::read_dir(root.join("blobs")).unwrap() {
        n += 1;
        b += e.unwrap().metadata().unwrap().len();
    }
    (n, b)
}

struct Fixture {
    dir: tempfile::TempDir,
    store: Store,
    a: Vec<u8>,
    b: Vec<u8>,
    file: Vec<u8>,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join(".cow")).unwrap();
    let a = bf16(1, 3000);
    let b = bf16(2, 3000);
    let file = safetensors(&[("a", &a), ("b", &b)]);
    let src = dir.path().join("src.safetensors");
    std::fs::write(&src, &file).unwrap();
    store.ingest("models/m/model.safetensors", &src).unwrap();
    Fixture {
        dir,
        store,
        a,
        b,
        file,
    }
}

#[test]
fn extract_roundtrips_bit_exact_with_small_budget() {
    let fx = fixture();
    let out = fx.dir.path().join("work");
    let opts = ExtractOpts {
        memory_budget_bytes: 1,
        ..ExtractOpts::default()
    };
    let r = fx
        .store
        .extract("models/m/model.safetensors", &out, opts)
        .unwrap();
    assert_eq!(r.path, out.join("model.safetensors"));
    assert_eq!(std::fs::read(&r.path).unwrap(), fx.file);
    assert_eq!(r.len, fx.file.len() as u64);
    assert!(out.join(".cow-extract.json").exists());
    let st = fx.store.extract_status(&out).unwrap();
    assert_eq!(
        st,
        vec![("models/m/model.safetensors".to_string(), FileState::Clean)]
    );
}

#[test]
fn unmodified_repack_writes_nothing() {
    let fx = fixture();
    let out = fx.dir.path().join("work");
    fx.store
        .extract("models/m/model.safetensors", &out, ExtractOpts::default())
        .unwrap();
    let before = blob_totals(&fx.dir.path().join(".cow"));
    let rep = fx.store.repack(&out).unwrap();
    assert_eq!(blob_totals(&fx.dir.path().join(".cow")), before);
    assert_eq!(rep.bytes_added, 0);
    assert_eq!(rep.files.len(), 1);
    assert!(!rep.files[0].changed);
}

#[test]
fn modified_repack_stores_only_new_segment_and_extracts_back() {
    let fx = fixture();
    let out = fx.dir.path().join("work");
    let name = "models/m/model.safetensors";
    let r = fx
        .store
        .extract(name, &out, ExtractOpts::default())
        .unwrap();
    let edited = safetensors(&[("a", &fx.a), ("b", &bf16(9, 3000))]);
    assert_ne!(edited, fx.b);
    std::fs::write(&r.path, &edited).unwrap();
    let (n0, _) = blob_totals(&fx.dir.path().join(".cow"));
    let rep = fx.store.repack(&out).unwrap();
    let (n1, b1) = blob_totals(&fx.dir.path().join(".cow"));
    assert_eq!(n1, n0 + 1);
    assert!(rep.files[0].changed);
    assert!(rep.bytes_added > 0 && rep.bytes_added <= b1);
    let out2 = fx.dir.path().join("work2");
    let r2 = fx
        .store
        .extract(name, &out2, ExtractOpts::default())
        .unwrap();
    assert_eq!(std::fs::read(r2.path).unwrap(), edited);
}

#[test]
fn release_refuses_unrepacked_edit_then_succeeds() {
    let fx = fixture();
    let out = fx.dir.path().join("work");
    let r = fx
        .store
        .extract("models/m/model.safetensors", &out, ExtractOpts::default())
        .unwrap();
    std::fs::write(out.join("keep.txt"), b"x").unwrap();
    let mut edited = fx.file.clone();
    *edited.last_mut().unwrap() ^= 1;
    std::fs::write(&r.path, &edited).unwrap();
    match fx.store.release(&out) {
        Err(Error::Refused(m)) => assert!(m.contains("model.safetensors")),
        other => panic!("expected refusal, got {other:?}"),
    }
    assert_eq!(std::fs::read(&r.path).unwrap(), edited);
    fx.store.repack(&out).unwrap();
    fx.store.release(&out).unwrap();
    assert!(!r.path.exists());
    assert!(!out.join(".cow-extract.json").exists());
    assert!(out.join("keep.txt").exists());
}

#[test]
fn failed_extract_leaves_no_file() {
    let fx = fixture();
    let out = fx.dir.path().join("work");
    for e in std::fs::read_dir(fx.dir.path().join(".cow/blobs")).unwrap() {
        std::fs::remove_file(e.unwrap().path()).unwrap();
    }
    let r = fx
        .store
        .extract("models/m/model.safetensors", &out, ExtractOpts::default());
    assert!(r.is_err());
    let left: Vec<_> = std::fs::read_dir(&out).unwrap().collect();
    assert!(left.is_empty());
    assert!(matches!(
        fx.store.extract("missing/x", &out, ExtractOpts::default()),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn extracts_non_safetensors_file() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join(".cow")).unwrap();
    let data: Vec<u8> = (0..5000u32).map(|i| (i * 7 % 251) as u8).collect();
    let src = dir.path().join("raw.bin");
    std::fs::write(&src, &data).unwrap();
    store.ingest("raw.bin", &src).unwrap();
    let out = dir.path().join("work");
    let r = store
        .extract("raw.bin", &out, ExtractOpts::default())
        .unwrap();
    assert_eq!(std::fs::read(r.path).unwrap(), data);
    store.release(&out).unwrap();
}

use cow::{ExtractOpts, IngestOpts, Store, CHUNK_BYTES};
use std::path::{Path, PathBuf};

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

fn bytes(seed: u64, n: usize) -> Vec<u8> {
    let mut r = Xs(seed);
    (0..n).map(|_| (r.next() >> 24) as u8 & 0x3f).collect()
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

struct T {
    dtype: &'static str,
    shape: Vec<usize>,
    data: Vec<u8>,
}

fn t(dtype: &'static str, shape: &[usize], data: Vec<u8>) -> T {
    T {
        dtype,
        shape: shape.to_vec(),
        data,
    }
}

fn safetensors(ts: &[T]) -> Vec<u8> {
    let mut hdr = String::from("{");
    let mut off = 0;
    for (i, x) in ts.iter().enumerate() {
        if i > 0 {
            hdr.push(',');
        }
        let shape: Vec<String> = x.shape.iter().map(|d| d.to_string()).collect();
        hdr += &format!(
            "\"t{i}\":{{\"dtype\":\"{}\",\"shape\":[{}],\"data_offsets\":[{off},{}]}}",
            x.dtype,
            shape.join(","),
            off + x.data.len()
        );
        off += x.data.len();
    }
    hdr.push('}');
    let mut f = (hdr.len() as u64).to_le_bytes().to_vec();
    f.extend_from_slice(hdr.as_bytes());
    for x in ts {
        f.extend_from_slice(&x.data);
    }
    f
}

struct Env {
    dir: tempfile::TempDir,
    store: Store,
}

fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join(".cow")).unwrap();
    Env { dir, store }
}

impl Env {
    fn write(&self, file: &str, bytes: &[u8]) -> PathBuf {
        let p = self.dir.path().join(file);
        std::fs::write(&p, bytes).unwrap();
        p
    }
    fn root(&self) -> PathBuf {
        self.dir.path().join(".cow")
    }
}

fn opts(chunk_bytes: usize) -> IngestOpts {
    IngestOpts { chunk_bytes }
}

/// Segment `(dtype, len)` list of the only manifest in the store.
fn segments(root: &Path) -> Vec<(Option<String>, u64)> {
    let mut found = Vec::new();
    for e in std::fs::read_dir(root.join("manifests")).unwrap() {
        let v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(e.unwrap().path()).unwrap()).unwrap();
        found.push(v);
    }
    assert_eq!(found.len(), 1);
    found[0]["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["dtype"].as_str().map(str::to_string),
                s["len"].as_u64().unwrap(),
            )
        })
        .collect()
}

fn typed_lens(root: &Path) -> Vec<u64> {
    segments(root)
        .into_iter()
        .filter(|(d, _)| d.is_some())
        .map(|(_, l)| l)
        .collect()
}

fn blob_stats(root: &Path) -> (usize, u64) {
    let mut n = 0;
    let mut b = 0;
    for e in std::fs::read_dir(root.join("blobs")).unwrap() {
        n += 1;
        b += e.unwrap().metadata().unwrap().len();
    }
    (n, b)
}

fn restored(e: &Env, name: &str) -> Vec<u8> {
    let out = e.dir.path().join("restored");
    e.store.restore_to(name, &out).unwrap();
    let v = std::fs::read(&out).unwrap();
    std::fs::remove_file(&out).unwrap();
    v
}

#[test]
fn default_chunk_size_is_16_mib() {
    assert_eq!(CHUNK_BYTES, 16 << 20);
    assert_eq!(IngestOpts::default().chunk_bytes, CHUNK_BYTES);
}

#[test]
fn large_bf16_tensor_chunks_on_row_boundaries_and_restores() {
    let e = env();
    let (rows, cols) = (64, 100);
    let file = safetensors(&[t("BF16", &[rows, cols], bytes(1, rows * cols * 2))]);
    let p = e.write("m.safetensors", &file);
    e.store.ingest_with("m", &p, opts(4096)).unwrap();
    let lens = typed_lens(&e.root());
    let row = (cols * 2) as u64;
    assert_eq!(lens.iter().sum::<u64>(), (rows * cols * 2) as u64);
    assert_eq!(lens, vec![4000, 4000, 4000, 800]);
    assert!(lens.iter().all(|l| l % row == 0));
    assert_eq!(restored(&e, "m"), file);
    e.store.verify("m").unwrap();
}

#[test]
fn identical_copy_adds_no_bytes() {
    let e = env();
    let file = safetensors(&[t("BF16", &[64, 100], bytes(2, 64 * 100 * 2))]);
    let p = e.write("a.safetensors", &file);
    let first = e.store.ingest_with("a", &p, opts(4096)).unwrap();
    assert!(first.added > 0);
    let before = blob_stats(&e.root());
    let second = e.store.ingest_with("b", &p, opts(4096)).unwrap();
    assert_eq!(second.added, 0);
    assert_eq!(blob_stats(&e.root()), before);
}

#[test]
fn rank_one_odd_sizes_and_other_dtypes_chunk_aligned() {
    let e = env();
    let file = safetensors(&[
        t("BF16", &[5000], bytes(3, 10_000)),
        t("I64", &[1000], bytes(4, 8000)),
        t("F32", &[40, 50], bytes(5, 8000)),
        t("F8_E4M3", &[3000], bytes(6, 3000)),
        t("I16", &[7, 3], bytes(7, 42)),
    ]);
    let p = e.write("m.safetensors", &file);
    e.store.ingest_with("m", &p, opts(4100)).unwrap();
    let segs = segments(&e.root());
    let of = |d: &str| -> Vec<u64> {
        segs.iter()
            .filter(|(x, _)| x.as_deref() == Some(d))
            .map(|(_, l)| *l)
            .collect()
    };
    assert_eq!(of("BF16"), vec![4100, 4100, 1800]);
    assert_eq!(of("I64"), vec![4096, 3904]);
    assert_eq!(of("F32"), vec![4000, 4000]);
    assert_eq!(of("F8_E4M3"), vec![3000]);
    assert_eq!(of("I16"), vec![42]);
    assert_eq!(restored(&e, "m"), file);
}

#[test]
fn tiny_and_exact_chunk_sized_tensors_stay_whole_and_row_tail_splits() {
    let e = env();
    let file = safetensors(&[
        t("BF16", &[1], bytes(8, 2)),
        t("BF16", &[16, 128], bytes(9, 4096)),
        t("BF16", &[16, 129], bytes(10, 16 * 129 * 2)),
    ]);
    let p = e.write("m.safetensors", &file);
    e.store.ingest_with("m", &p, opts(4096)).unwrap();
    let lens = typed_lens(&e.root());
    assert_eq!(lens[..2], [2, 4096]);
    assert_eq!(lens[2..], [3870, 258]);
    assert_eq!(restored(&e, "m"), file);
}

#[test]
fn chunk_smaller_than_a_row_yields_one_row_chunks() {
    let e = env();
    let file = safetensors(&[t("BF16", &[4, 50], bytes(11, 400))]);
    let p = e.write("m.safetensors", &file);
    e.store.ingest_with("m", &p, opts(10)).unwrap();
    assert_eq!(typed_lens(&e.root()), vec![100; 4]);
    assert_eq!(restored(&e, "m"), file);
}

#[test]
fn untyped_data_larger_than_chunk_splits_anywhere() {
    let e = env();
    let raw = bytes(12, 1000);
    let p = e.write("raw.bin", &raw);
    e.store.ingest_with("raw", &p, opts(300)).unwrap();
    let segs = segments(&e.root());
    assert_eq!(
        segs.iter().map(|(_, l)| *l).collect::<Vec<_>>(),
        vec![300, 300, 300, 100]
    );
    assert!(segs.iter().all(|(d, _)| d.is_none()));
    assert_eq!(restored(&e, "raw"), raw);
}

#[test]
fn extract_and_repack_work_with_chunked_manifests() {
    let e = env();
    let a = bytes(13, 64 * 100 * 2);
    let file = safetensors(&[t("BF16", &[64, 100], a.clone())]);
    let p = e.write("src.safetensors", &file);
    e.store
        .ingest_with("models/m.safetensors", &p, opts(4096))
        .unwrap();
    let work = e.dir.path().join("work");
    let r = e
        .store
        .extract(
            "models/m.safetensors",
            &work,
            ExtractOpts {
                memory_budget_bytes: 1,
                ..ExtractOpts::default()
            },
        )
        .unwrap();
    assert_eq!(std::fs::read(&r.path).unwrap(), file);
    let before = blob_stats(&e.root());
    let rep = e.store.repack(&work).unwrap();
    assert_eq!(rep.bytes_added, 0);
    assert_eq!(blob_stats(&e.root()), before);

    let mut edited = file.clone();
    let n = edited.len();
    edited[n - 1] ^= 0x55;
    std::fs::write(&r.path, &edited).unwrap();
    let rep = e.store.repack(&work).unwrap();
    assert!(rep.files[0].changed);
    assert!(rep.bytes_added > 0);
    let again = e.dir.path().join("again");
    let r2 = e
        .store
        .extract("models/m.safetensors", &again, ExtractOpts::default())
        .unwrap();
    assert_eq!(std::fs::read(&r2.path).unwrap(), edited);
}

#[test]
fn row_scaled_bf16_uses_the_context_coder_and_beats_planes() {
    let (rows, cols) = (128, 2048);
    let data = scaled_rows(21, rows, cols);
    let chunk = 256 * 1024;

    let two_d = env();
    let file2 = safetensors(&[t("BF16", &[rows, cols], data.clone())]);
    let p2 = two_d.write("m.safetensors", &file2);
    two_d.store.ingest_with("m", &p2, opts(chunk)).unwrap();
    assert_eq!(typed_lens(&two_d.root()), vec![chunk as u64; 2]);
    assert_eq!(restored(&two_d, "m"), file2);

    let flat = env();
    let file1 = safetensors(&[t("BF16", &[rows * cols], data)]);
    let p1 = flat.write("m.safetensors", &file1);
    flat.store.ingest_with("m", &p1, opts(chunk)).unwrap();
    assert_eq!(restored(&flat, "m"), file1);

    // Blob header: magic(4) version(1) typed(1) dtype len(1) "BF16"(4) raw len(8) count(1)
    // puts the first plane kind at offset 20; kind 2 is the context-coded plane.
    let ctx_blobs = std::fs::read_dir(two_d.root().join("blobs"))
        .unwrap()
        .filter(|e| std::fs::read(e.as_ref().unwrap().path()).unwrap()[20] == 2)
        .count();
    assert!(ctx_blobs > 0, "no context-coded blob written");
    assert!(blob_stats(&two_d.root()).1 < blob_stats(&flat.root()).1);
}

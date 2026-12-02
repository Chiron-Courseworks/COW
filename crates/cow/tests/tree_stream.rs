use cow::{Error, ExtractOpts, SafetensorsTensorMeta, Store};
use std::fs;
use std::os::unix::fs::symlink;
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
    let mut r = Xs(seed | 1);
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

fn put(path: &Path, data: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

fn small_st(seed: u64) -> Vec<u8> {
    safetensors(&[("a", &bf16(seed, 3000)), ("b", &bf16(seed + 1, 2000))])
}

/// Source tree with a safetensors file, text files, an empty file, a directory and links.
fn basic_tree(root: &Path) {
    put(&root.join("model.safetensors"), &small_st(1));
    put(&root.join("notes.txt"), b"plain text, not a tensor file\n");
    put(&root.join("empty.bin"), b"");
    fs::create_dir_all(root.join("sub")).unwrap();
    put(&root.join("sub/inner.json"), b"{\"k\":1}");
    symlink("../notes.txt", root.join("sub/notes-link.txt")).unwrap();
    symlink("model.safetensors", root.join("alias.safetensors")).unwrap();
    symlink("missing.txt", root.join("dangling")).unwrap();
}

/// Hub-like tree whose snapshot links point at hash-named blobs.
fn hub_tree(root: &Path) {
    put(&root.join("blobs/abcd01"), &small_st(5));
    put(&root.join("blobs/keep02"), b"{\"cfg\":true}");
    fs::create_dir_all(root.join("snap")).unwrap();
    symlink("../blobs/abcd01", root.join("snap/m.safetensors")).unwrap();
    symlink("../blobs/keep02", root.join("snap/config.json")).unwrap();
    put(&root.join("notes.txt"), b"readme");
    put(&root.join("top.safetensors"), &small_st(9));
}

fn open(dir: &Path) -> Store {
    Store::open(dir.join("store")).unwrap()
}

fn stream(store: &Store, name: &str, rel: &str) -> cow::Result<Vec<u8>> {
    let mut out = Vec::new();
    let n = store.stream_tree_file(name, rel, &mut out)?;
    assert_eq!(n, out.len() as u64);
    Ok(out)
}

fn names_under(root: &Path) -> Vec<String> {
    fn go(dir: &Path, rel: &str, out: &mut Vec<String>) {
        for e in fs::read_dir(dir).unwrap() {
            let n = e.unwrap().file_name().into_string().unwrap();
            let r = if rel.is_empty() {
                n.clone()
            } else {
                format!("{rel}/{n}")
            };
            let p = dir.join(&n);
            if fs::symlink_metadata(&p).unwrap().is_dir() {
                go(&p, &r, out);
            } else if r != ".cow-tree.json" {
                out.push(r);
            }
        }
    }
    let mut out = Vec::new();
    go(root, "", &mut out);
    out.sort();
    out
}

#[test]
fn streams_multi_chunk_safetensors_exactly() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    let big = safetensors(&[
        ("a", &bf16(11, 5 << 20)),
        ("b", &bf16(12, 5 << 20)),
        ("c", &bf16(13, 1000)),
    ]);
    assert!(big.len() > cow::CHUNK_BYTES);
    put(&src.join("big.safetensors"), &big);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    assert!(stream(&store, "t", "big.safetensors").unwrap() == big);
}

#[test]
fn streams_plain_empty_and_linked_files() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    basic_tree(&src);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    for rel in [
        "model.safetensors",
        "notes.txt",
        "sub/inner.json",
        "empty.bin",
        "alias.safetensors",
        "sub/notes-link.txt",
    ] {
        let want = fs::read(src.join(rel)).unwrap();
        assert_eq!(stream(&store, "t", rel).unwrap(), want, "{rel}");
    }
    assert_eq!(stream(&store, "t", "empty.bin").unwrap().len(), 0);
}

#[test]
fn corrupt_blob_fails_the_stream() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    put(&src.join("m.safetensors"), &small_st(3));
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    assert!(stream(&store, "t", "m.safetensors").is_ok());
    let blob = fs::read_dir(d.path().join("store/blobs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .max_by_key(|p| fs::metadata(p).unwrap().len())
        .unwrap();
    let mut bytes = fs::read(&blob).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0x5a;
    fs::write(&blob, &bytes).unwrap();
    let mut out = Vec::new();
    assert!(store
        .stream_tree_file("t", "m.safetensors", &mut out)
        .is_err());
}

#[test]
fn missing_blob_fails_the_stream() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    put(&src.join("m.safetensors"), &small_st(4));
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    for e in fs::read_dir(d.path().join("store/blobs")).unwrap() {
        fs::remove_file(e.unwrap().path()).unwrap();
    }
    assert!(stream(&store, "t", "m.safetensors").is_err());
}

#[test]
fn unknown_directory_and_dangling_paths_fail() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    basic_tree(&src);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    for rel in ["nope.txt", "sub", "dangling", "../x", "/notes.txt", ""] {
        assert!(stream(&store, "t", rel).is_err(), "{rel:?}");
    }
    assert!(matches!(
        stream(&store, "absent", "notes.txt"),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn file_list_matches_ingested_set() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    basic_tree(&src);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    let list = store.tree_file_list("t").unwrap();
    let mut got: Vec<(String, u64, bool, Option<String>)> = list
        .iter()
        .map(|f| (f.path.clone(), f.len, f.is_symlink, f.link_target.clone()))
        .collect();
    got.sort();
    let st_len = small_st(1).len() as u64;
    let mut want = vec![
        ("model.safetensors".to_string(), st_len, false, None),
        ("notes.txt".to_string(), 30, false, None),
        ("empty.bin".to_string(), 0, false, None),
        ("sub/inner.json".to_string(), 7, false, None),
        (
            "sub/notes-link.txt".to_string(),
            30,
            true,
            Some("../notes.txt".to_string()),
        ),
        (
            "alias.safetensors".to_string(),
            st_len,
            true,
            Some("model.safetensors".to_string()),
        ),
        (
            "dangling".to_string(),
            0,
            true,
            Some("missing.txt".to_string()),
        ),
    ];
    want.sort();
    assert_eq!(got, want);
    assert!(matches!(
        store.tree_file_list("absent"),
        Err(Error::NotFound(_))
    ));
}

fn exclude_opts() -> ExtractOpts {
    ExtractOpts {
        exclude_suffixes: vec![".safetensors".to_string()],
        ..ExtractOpts::default()
    }
}

#[test]
fn partial_extract_writes_only_kept_files_and_release_empties_it() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    hub_tree(&src);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    let dest = d.path().join("out");
    let r = store.extract_tree("t", &dest, exclude_opts()).unwrap();
    assert_eq!(r.files, 2);
    assert_eq!(
        names_under(&dest),
        vec!["blobs/keep02", "notes.txt", "snap/config.json"]
    );
    assert_eq!(fs::read(dest.join("notes.txt")).unwrap(), b"readme");
    assert!(fs::read_to_string(dest.join(".cow-tree.json"))
        .unwrap()
        .contains("\"partial\":true"));
    let st = store.tree_status(&dest).unwrap();
    assert_eq!(st.len(), 2);
    assert!(st.iter().all(|(_, s)| *s == cow::FileState::Clean));
    assert!(matches!(store.repack_tree(&dest), Err(Error::Refused(_))));
    assert!(matches!(
        store.repack_tree_with(&dest, true),
        Err(Error::Refused(_))
    ));
    let rep = store.release_tree_report(&dest).unwrap();
    assert!(rep.released && rep.unrecorded.is_empty());
    assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
}

#[test]
fn excluded_files_remain_streamable_after_partial_extract() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    hub_tree(&src);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    let dest = d.path().join("out");
    store.extract_tree("t", &dest, exclude_opts()).unwrap();
    assert_eq!(
        stream(&store, "t", "snap/m.safetensors").unwrap(),
        fs::read(src.join("blobs/abcd01")).unwrap()
    );
}

#[test]
fn empty_exclude_list_matches_plain_extract() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    basic_tree(&src);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    store.extract_tree("t", &a, ExtractOpts::default()).unwrap();
    let opts = ExtractOpts {
        exclude_suffixes: Vec::new(),
        ..ExtractOpts::default()
    };
    store.extract_tree("t", &b, opts).unwrap();
    assert_eq!(names_under(&a), names_under(&b));
    assert!(!names_under(&a).is_empty());
    for n in names_under(&a) {
        if fs::symlink_metadata(a.join(&n)).unwrap().is_file() {
            assert_eq!(fs::read(a.join(&n)).unwrap(), fs::read(b.join(&n)).unwrap());
        }
    }
    let rec = fs::read_to_string(b.join(".cow-tree.json")).unwrap();
    assert!(!rec.contains("partial"));
    assert!(store.repack_tree(&b).is_ok());
}

type Spec = (&'static str, &'static str, Vec<u64>, Vec<u8>);

/// A safetensors file whose tensors follow each other in the order given.
fn st_file(tensors: &[Spec]) -> Vec<u8> {
    let mut hdr = String::from("{\"__metadata__\":{\"format\":\"pt\"}");
    let mut off = 0usize;
    for (name, dtype, shape, d) in tensors {
        let dims: Vec<String> = shape.iter().map(u64::to_string).collect();
        hdr += &format!(
            ",\"{name}\":{{\"dtype\":\"{dtype}\",\"shape\":[{}],\"data_offsets\":[{off},{}]}}",
            dims.join(","),
            off + d.len()
        );
        off += d.len();
    }
    hdr.push('}');
    let mut f = (hdr.len() as u64).to_le_bytes().to_vec();
    f.extend_from_slice(hdr.as_bytes());
    for (_, _, _, d) in tensors {
        f.extend_from_slice(d);
    }
    f
}

fn raw_st(json: &str, data: &[u8]) -> Vec<u8> {
    let mut f = (json.len() as u64).to_le_bytes().to_vec();
    f.extend_from_slice(json.as_bytes());
    f.extend_from_slice(data);
    f
}

fn store_one(file: &[u8]) -> (tempfile::TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    put(&d.path().join("src/m.safetensors"), file);
    let store = open(d.path());
    store.ingest_tree("t", &d.path().join("src")).unwrap();
    (d, store)
}

type Collected = (u64, Vec<(SafetensorsTensorMeta, Vec<u8>)>);

fn collect(store: &Store) -> cow::Result<Collected> {
    let mut got = Vec::new();
    let n = store.stream_safetensors("t", "m.safetensors", &mut |m, b| {
        got.push((m.clone(), b.to_vec()));
        Ok(())
    })?;
    Ok((n, got))
}

fn mixed_dtypes() -> Vec<Spec> {
    let dts: [(&str, usize); 10] = [
        ("F32", 4),
        ("BF16", 2),
        ("F16", 2),
        ("I8", 1),
        ("U8", 1),
        ("I64", 8),
        ("I32", 4),
        ("BOOL", 1),
        ("F8_E4M3", 1),
        ("F8_E5M2", 1),
    ];
    dts.iter()
        .enumerate()
        .map(|(i, (dt, es))| {
            let n = 100 + 7 * i;
            let name: &'static str = Box::leak(format!("w{}", 9 - i).into_boxed_str());
            (
                name,
                *dt,
                vec![n as u64],
                bf16(i as u64 + 20, n * es / 2 + 1)[..n * es].to_vec(),
            )
        })
        .collect()
}

#[test]
fn safetensors_stream_keeps_dtypes_order_and_bytes() {
    let specs = mixed_dtypes();
    let file = st_file(&specs);
    let (_d, store) = store_one(&file);
    let (n, got) = collect(&store).unwrap();
    assert_eq!(n, file.len() as u64);
    assert_eq!(got.len(), specs.len());
    let mut off = file.len() - specs.iter().map(|s| s.3.len()).sum::<usize>();
    for ((meta, bytes), (name, dtype, shape, data)) in got.iter().zip(&specs) {
        assert_eq!(meta.name, *name);
        assert_eq!(meta.dtype, *dtype);
        assert_eq!(&meta.shape, shape);
        assert_eq!(meta.offset_in_file, off as u64);
        assert_eq!(meta.len, data.len() as u64);
        assert!(bytes == data, "{name}");
        assert_eq!(&file[off..off + data.len()], &bytes[..]);
        off += data.len();
    }
}

#[test]
fn safetensors_header_alone_lists_the_tensors() {
    let specs = mixed_dtypes();
    let file = st_file(&specs);
    let (_d, store) = store_one(&file);
    let head = store.safetensors_header("t", "m.safetensors").unwrap();
    let (_, got) = collect(&store).unwrap();
    assert_eq!(head, got.into_iter().map(|g| g.0).collect::<Vec<_>>());
    assert_eq!(head.len(), specs.len());
    assert!(store.safetensors_header("t", "nope").is_err());
}

#[test]
fn safetensors_stream_fails_on_corrupt_blob() {
    let file = st_file(&mixed_dtypes());
    let (d, store) = store_one(&file);
    let blob = fs::read_dir(d.path().join("store/blobs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .max_by_key(|p| fs::metadata(p).unwrap().len())
        .unwrap();
    let mut bytes = fs::read(&blob).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0x33;
    fs::write(&blob, &bytes).unwrap();
    assert!(collect(&store).is_err());
}

#[test]
fn safetensors_tensor_spanning_several_chunks() {
    let big = bf16(31, 17 << 20);
    assert!(big.len() > 2 * cow::CHUNK_BYTES);
    let specs: Vec<Spec> = vec![
        ("a", "BF16", vec![10], bf16(32, 10)),
        ("big", "BF16", vec![17 << 20], big),
        ("c", "BF16", vec![5], bf16(33, 5)),
    ];
    let file = st_file(&specs);
    let (_d, store) = store_one(&file);
    let (n, got) = collect(&store).unwrap();
    assert_eq!(n, file.len() as u64);
    assert_eq!(got.len(), 3);
    for ((_, bytes), spec) in got.iter().zip(&specs) {
        assert!(*bytes == spec.3);
    }
}

#[test]
fn safetensors_zero_length_tensors_get_empty_slices() {
    let specs: Vec<Spec> = vec![
        ("e0", "F32", vec![0], vec![]),
        ("a", "F32", vec![25], bf16(41, 50)),
        ("e1", "F32", vec![0, 3], vec![]),
        ("b", "U8", vec![50], bf16(42, 25)),
        ("e2", "BF16", vec![0], vec![]),
    ];
    let file = st_file(&specs);
    let (_d, store) = store_one(&file);
    let (_, got) = collect(&store).unwrap();
    let names: Vec<&str> = got.iter().map(|g| g.0.name.as_str()).collect();
    assert_eq!(names, ["e0", "a", "e1", "b", "e2"]);
    for ((_, bytes), spec) in got.iter().zip(&specs) {
        assert!(*bytes == spec.3);
    }
    assert_eq!(
        store
            .safetensors_header("t", "m.safetensors")
            .unwrap()
            .len(),
        5
    );
}

fn rejected(file: &[u8]) {
    let (_d, store) = store_one(file);
    assert!(collect(&store).is_err());
}

#[test]
fn safetensors_rejects_gap_between_tensors() {
    let j = r#"{"a":{"dtype":"U8","shape":[4],"data_offsets":[0,4]},"b":{"dtype":"U8","shape":[4],"data_offsets":[8,12]}}"#;
    rejected(&raw_st(j, &[1u8; 12]));
}

#[test]
fn safetensors_rejects_overlapping_tensors() {
    let j = r#"{"a":{"dtype":"U8","shape":[6],"data_offsets":[0,6]},"b":{"dtype":"U8","shape":[6],"data_offsets":[4,10]}}"#;
    rejected(&raw_st(j, &[1u8; 10]));
}

#[test]
fn safetensors_rejects_overrun_and_trailing_bytes() {
    let j = r#"{"a":{"dtype":"U8","shape":[8],"data_offsets":[0,8]}}"#;
    rejected(&raw_st(j, &[1u8; 5]));
    rejected(&raw_st(j, &[1u8; 12]));
}

#[test]
fn safetensors_rejects_oversized_header() {
    let mut f = u64::MAX.to_le_bytes().to_vec();
    f.extend_from_slice(&[0u8; 64]);
    rejected(&f);
}

fn window_file() -> Vec<u8> {
    let small: Vec<Vec<u8>> = (0..24).map(|i| bf16(100 + i, 700)).collect();
    let big = bf16(77, 3 << 20);
    let mut t: Vec<(String, &[u8])> = Vec::new();
    for (i, s) in small.iter().enumerate().take(8) {
        t.push((format!("s{i:02}"), s));
    }
    t.push(("zbig".to_string(), &big));
    for (i, s) in small.iter().enumerate().skip(8) {
        t.push((format!("s{i:02}"), s));
    }
    let refs: Vec<(&str, &[u8])> = t.iter().map(|(n, d)| (n.as_str(), *d)).collect();
    safetensors(&refs)
}

fn window_store(d: &Path, file: &[u8]) -> Store {
    put(&d.join("src/w.safetensors"), file);
    let store = open(d);
    store.ingest_tree("t", &d.join("src")).unwrap();
    store
}

#[test]
fn windowed_stream_equals_file_for_tiny_mid_and_large_budgets() {
    let d = tempfile::tempdir().unwrap();
    let file = window_file();
    let store = window_store(d.path(), &file);
    for budget in [1u64, 64 << 10, 7 << 20, 1 << 30] {
        let mut out = Vec::new();
        let n = store
            .stream_tree_file_with_budget("t", "w.safetensors", budget, &mut out)
            .unwrap();
        assert_eq!(n, file.len() as u64, "budget {budget}");
        assert!(out == file, "budget {budget}");
    }
}

#[test]
fn windowed_stream_keeps_order_when_later_segments_decode_first() {
    let d = tempfile::tempdir().unwrap();
    let file = window_file();
    let store = window_store(d.path(), &file);
    let mut out = Vec::new();
    store
        .stream_tree_file_with_budget("t", "w.safetensors", 1 << 30, &mut out)
        .unwrap();
    assert!(out == file);
}

#[test]
fn windowed_stream_corruption_delivers_only_a_strict_prefix() {
    let d = tempfile::tempdir().unwrap();
    let file = window_file();
    let store = window_store(d.path(), &file);
    let blob = fs::read_dir(d.path().join("store/blobs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .max_by_key(|p| fs::metadata(p).unwrap().len())
        .unwrap();
    let mut bytes = fs::read(&blob).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0x5a;
    fs::write(&blob, &bytes).unwrap();
    for budget in [1u64, 1 << 30] {
        let mut out = Vec::new();
        assert!(store
            .stream_tree_file_with_budget("t", "w.safetensors", budget, &mut out)
            .is_err());
        assert!(out.len() < file.len());
        assert!(file.starts_with(&out), "budget {budget}");
    }
}

#[test]
fn header_only_read_stops_early_on_a_windowed_file() {
    let d = tempfile::tempdir().unwrap();
    let file = window_file();
    let store = window_store(d.path(), &file);
    let metas = store.safetensors_header("t", "w.safetensors").unwrap();
    assert_eq!(metas.len(), 25);
}

use cow::{rans, Archive, Store};
use std::path::{Path, PathBuf};

fn safetensors(dtype: &str, data: &[u8]) -> Vec<u8> {
    let hdr = format!(
        "{{\"t\":{{\"dtype\":\"{dtype}\",\"shape\":[{}],\"data_offsets\":[0,{}]}}}}",
        data.len(),
        data.len()
    );
    let mut f = (hdr.len() as u64).to_le_bytes().to_vec();
    f.extend_from_slice(hdr.as_bytes());
    f.extend_from_slice(data);
    f
}

fn sample(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 7 % 13) as u8).collect()
}

fn ingested(dtype: &str) -> (tempfile::TempDir, Store, Vec<u8>) {
    let dir = tempfile::tempdir().unwrap();
    let file = safetensors(dtype, &sample(4000));
    let p = dir.path().join("m.safetensors");
    std::fs::write(&p, &file).unwrap();
    let store = Store::open(dir.path().join(".cow")).unwrap();
    store.ingest("m", &p).unwrap();
    (dir, store, file)
}

fn blobs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir.join(".cow/blobs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    v.sort();
    v
}

/// Serialized archive holding one raw (untyped) blob, for byte-level tampering.
fn one_blob_archive() -> Vec<u8> {
    let mut ar = Archive::new();
    ar.add("a", &sample(2000));
    ar.to_bytes()
}

#[test]
fn rans_rejects_oversize_length_without_allocating() {
    let mut buf = u64::MAX.to_le_bytes().to_vec();
    buf.extend_from_slice(&[0u8; 600]);
    assert!(rans::decode(&buf).is_err());
    let enc = rans::encode(&sample(100));
    assert!(rans::decode_bounded(&enc, 99).is_err());
    assert_eq!(rans::decode_bounded(&enc, 100).unwrap(), sample(100));
}

#[test]
fn rans_truncated_and_trailing_streams_error() {
    let enc = rans::encode(&sample(5000));
    for cut in [0, 7, 8, 100, 520, enc.len() - 1] {
        assert!(rans::decode(&enc[..cut]).is_err(), "cut {cut}");
    }
    let mut extra = enc.clone();
    extra.push(0);
    assert!(rans::decode(&extra).is_err());
}

#[test]
fn rans_bad_frequency_table_errors() {
    let mut enc = rans::encode(&sample(5000));
    enc[8] = enc[8].wrapping_add(1);
    assert!(rans::decode(&enc).is_err());
    let mut over = rans::encode(&sample(5000));
    over[8..10].copy_from_slice(&u16::MAX.to_le_bytes());
    assert!(rans::decode(&over).is_err());
}

#[test]
fn rans_corrupt_state_never_panics() {
    let enc = rans::encode(&sample(3000));
    for i in 520..enc.len().min(540) {
        let mut b = enc.clone();
        b[i] ^= 0xa5;
        let _ = rans::decode(&b);
    }
}

#[test]
fn blob_magic_flags_and_checksum_are_enforced() {
    let good = one_blob_archive();
    assert!(Archive::from_bytes(&good).is_ok());
    let blob = 4 + 8;
    assert_eq!(&good[blob..blob + 4], b"COWB");
    assert_eq!(good[blob + 4], 2);
    for (off, label) in [
        (0, "magic"),
        (4, "version"),
        (5, "typed flag"),
        (6, "dtype len"),
        (blob_len(&good), "checksum"),
    ] {
        let mut b = good.clone();
        b[blob + off] ^= 0x01;
        assert!(Archive::from_bytes(&b).is_err(), "{label}");
    }
    let mut mid = good.clone();
    mid[blob + 30] ^= 0x01;
    assert!(Archive::from_bytes(&mid).is_err(), "payload");
}

/// Offset, within the first blob, of its last checksum byte: the header is 25 bytes for an
/// untyped single-plane blob, followed by the plane bytes and 32 checksum bytes.
fn blob_len(archive: &[u8]) -> usize {
    let plane = u64::from_le_bytes(archive[12 + 17..12 + 25].try_into().unwrap()) as usize;
    25 + plane + 31
}

#[test]
fn blob_flag_byte_must_be_zero_or_one() {
    let good = one_blob_archive();
    let mut b = good.clone();
    b[4 + 8 + 5] = 2;
    assert!(Archive::from_bytes(&b).is_err());
}

#[test]
fn v2_blobs_roundtrip_through_archive() {
    let mut ar = Archive::new();
    let f = safetensors("BF16", &sample(4000));
    ar.add("f", &f);
    let rt = Archive::from_bytes(&ar.to_bytes()).unwrap();
    assert_eq!(rt.restore("f").unwrap(), f);
}

#[test]
fn oversize_dtype_is_stored_untyped_and_restores_exactly() {
    let long = "X".repeat(300);
    let file = safetensors(&long, &sample(100));
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("m.safetensors");
    std::fs::write(&p, &file).unwrap();
    let store = Store::open(dir.path().join(".cow")).unwrap();
    store.ingest("m", &p).unwrap();
    let out = dir.path().join("m.out");
    store.restore_to("m", &out).unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), file);
    let mut ar = Archive::new();
    ar.add("m", &file);
    let rt = Archive::from_bytes(&ar.try_to_bytes().unwrap()).unwrap();
    assert_eq!(rt.restore("m").unwrap(), file);
}

#[test]
fn store_repairs_a_truncated_blob_on_reingest() {
    let (dir, store, file) = ingested("BF16");
    let blob = blobs(dir.path())
        .into_iter()
        .find(|p| p.to_string_lossy().ends_with("-BF16"))
        .unwrap();
    let full = std::fs::metadata(&blob).unwrap().len();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&blob)
        .unwrap()
        .set_len(full - 10)
        .unwrap();
    assert!(store.verify("m").is_err());
    let r = store
        .ingest("m", &dir.path().join("m.safetensors"))
        .unwrap();
    assert!(r.added >= full, "truncated blob rewritten");
    assert_eq!(std::fs::metadata(&blob).unwrap().len(), full);
    store.verify("m").unwrap();
    let out = dir.path().join("out");
    store.restore_to("m", &out).unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), file);
}

#[test]
fn store_stats_ignore_tmp_files() {
    let (dir, store, _) = ingested("BF16");
    let before = store.stats().unwrap();
    std::fs::write(dir.path().join(".cow/blobs/.x.1.2.3.tmp"), vec![0u8; 999]).unwrap();
    std::fs::write(dir.path().join(".cow/manifests/.y.1.2.3.tmp"), b"junk").unwrap();
    assert_eq!(store.stats().unwrap(), before);
}

#[test]
fn manifest_checksum_is_verified_and_v1_manifests_still_read() {
    let (dir, store, _) = ingested("BF16");
    let m = std::fs::read_dir(dir.path().join(".cow/manifests"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = std::fs::read_to_string(&m).unwrap();
    assert!(text.contains("\"format\":2") && text.contains("manifest_blake3"));
    std::fs::write(&m, text.replace("\"len\":", "\"len\":1")).unwrap();
    assert!(store.verify("m").is_err());
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let o = v.as_object_mut().unwrap();
    o.remove("format");
    o.remove("manifest_blake3");
    std::fs::write(&m, v.to_string()).unwrap();
    store.verify("m").unwrap();
}

#[test]
fn restore_to_leaves_no_partial_file_on_error() {
    let (dir, store, _) = ingested("BF16");
    let blob = blobs(dir.path())
        .into_iter()
        .find(|p| p.to_string_lossy().ends_with("-BF16"))
        .unwrap();
    let mut bytes = std::fs::read(&blob).unwrap();
    let n = bytes.len();
    bytes[n / 2] ^= 0xff;
    std::fs::write(&blob, bytes).unwrap();
    let out_dir = dir.path().join("dest");
    std::fs::create_dir(&out_dir).unwrap();
    let out = out_dir.join("restored");
    assert!(store.restore_to("m", &out).is_err());
    assert!(!out.exists());
    assert_eq!(
        std::fs::read_dir(&out_dir).unwrap().count(),
        0,
        "no temp file left"
    );
}

#[test]
fn hostile_dtype_names_never_reach_blob_paths() {
    let dir = tempfile::tempdir().unwrap();
    let store = cow::Store::open(dir.path().join("s")).unwrap();
    let header = br#"{"a":{"dtype":"../../x","shape":[2],"data_offsets":[0,4]}}"#;
    let mut file = (header.len() as u64).to_le_bytes().to_vec();
    file.extend_from_slice(header);
    file.extend_from_slice(&[1, 2, 3, 4]);
    let src = dir.path().join("m.safetensors");
    std::fs::write(&src, &file).unwrap();
    store.ingest("m", &src).unwrap();
    let out = dir.path().join("o.bin");
    store.restore_to("m", &out).unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), file);
    assert!(!dir.path().join("x").exists());
}

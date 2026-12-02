use cow::{planes, rans, Archive};

struct Xs(u64);
impl Xs {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// BF16 values with a bell-shaped exponent spread and uniform mantissa.
fn bf16_weights(seed: u64, n: usize) -> Vec<u8> {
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

fn safetensors(tensors: &[(&str, &str, &[u8])], pad: usize, trailer: &[u8]) -> Vec<u8> {
    let mut hdr = String::from("{");
    let mut off = 0;
    for (i, (name, dt, d)) in tensors.iter().enumerate() {
        if i > 0 {
            hdr.push(',');
        }
        hdr += &format!(
            "\"{name}\":{{\"dtype\":\"{dt}\",\"shape\":[{}],\"data_offsets\":[{off},{}]}}",
            d.len(),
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
    f.extend(std::iter::repeat_n(0, pad));
    f.extend_from_slice(trailer);
    f
}

#[test]
fn rans_roundtrips_edge_inputs() {
    let mut r = Xs(7);
    let random: Vec<u8> = (0..70_000).map(|_| r.next() as u8).collect();
    let skew: Vec<u8> = (0..50_000)
        .map(|i| if i % 97 == 0 { 3 } else { 0 })
        .collect();
    for d in [
        vec![],
        vec![5],
        vec![9; 1000],
        random,
        skew,
        (0..=255).collect::<Vec<u8>>(),
    ] {
        assert_eq!(rans::decode(&rans::encode(&d)).unwrap(), d);
    }
}

#[test]
fn rans_compresses_skewed_data() {
    let d: Vec<u8> = (0..100_000).map(|i| (i % 5 == 0) as u8).collect();
    assert!(rans::encode(&d).len() < d.len() / 4);
}

#[test]
fn planes_roundtrip_every_dtype() {
    let mut r = Xs(3);
    let raw: Vec<u8> = (0..4096).map(|_| r.next() as u8).collect();
    for dt in ["BF16", "F16", "F32", "F64", "U8", "F8_E4M3", "I32"] {
        let p = planes::split(dt, &raw);
        assert_eq!(planes::join(dt, &p, raw.len()), raw, "{dt}");
        let odd = &raw[..4095];
        let p = planes::split(dt, odd);
        assert_eq!(planes::join(dt, &p, odd.len()), odd, "{dt} odd");
    }
}

#[test]
fn safetensors_with_padding_trailer_and_duplicates_restore_exactly() {
    let a = bf16_weights(1, 20_000);
    let b = bf16_weights(2, 20_000);
    let f8: Vec<u8> = (0..9000).map(|i| (i * 31 % 251) as u8).collect();
    let file1 = safetensors(
        &[("a", "BF16", &a), ("b", "BF16", &b), ("q", "F8_E4M3", &f8)],
        5,
        b"tail",
    );
    let file2 = safetensors(&[("x", "BF16", &a), ("y", "BF16", &a)], 0, b"");
    let mut ar = Archive::new();
    ar.add("one.safetensors", &file1);
    ar.add("two.safetensors", &file2);
    let rt = Archive::from_bytes(&ar.to_bytes()).unwrap();
    assert_eq!(rt.restore("one.safetensors").unwrap(), file1);
    assert_eq!(rt.restore("two.safetensors").unwrap(), file2);
    let s = ar.stats();
    assert_eq!(s.original as usize, file1.len() + file2.len());
    assert!(s.unique < s.original, "duplicate tensors stored once");
    assert!(s.encoded < s.unique, "bf16 planes compress");
    assert_eq!(rt.stats().encoded, s.encoded);
}

#[test]
fn non_safetensors_and_malformed_inputs_restore_exactly() {
    let mut r = Xs(11);
    let junk: Vec<u8> = (0..10_000).map(|_| r.next() as u8).collect();
    let bad_header = {
        let mut v = 1_000_000u64.to_le_bytes().to_vec();
        v.extend_from_slice(&junk);
        v
    };
    let overlap = safetensors(&[("a", "BF16", &[1, 2, 3, 4])], 0, b"").to_vec();
    let mut ar = Archive::new();
    for (i, d) in [junk, bad_header, overlap, vec![], vec![1, 2, 3]]
        .iter()
        .enumerate()
    {
        ar.add(&format!("f{i}"), d);
        assert_eq!(&ar.restore(&format!("f{i}")).unwrap(), d);
    }
}

#[test]
fn rejects_corrupt_archive() {
    assert!(Archive::from_bytes(b"nope").is_err());
    let mut ar = Archive::new();
    ar.add(
        "a",
        &safetensors(&[("a", "BF16", &bf16_weights(5, 100))], 0, b""),
    );
    let mut bytes = ar.to_bytes();
    bytes.truncate(bytes.len() - 5);
    assert!(Archive::from_bytes(&bytes).is_err());
    assert!(ar.restore("missing").is_err());
}

#[test]
fn store_ingests_dedups_verifies_and_restores_without_touching_sources() {
    use cow::Store;
    let dir = tempfile::tempdir().unwrap();
    let a = bf16_weights(1, 30_000);
    let b = bf16_weights(2, 30_000);
    let f1 = safetensors(&[("a", "BF16", &a), ("b", "BF16", &b)], 3, b"end");
    let f2 = safetensors(&[("x", "BF16", &a)], 0, b"");
    let (p1, p2) = (
        dir.path().join("one.safetensors"),
        dir.path().join("two.safetensors"),
    );
    std::fs::write(&p1, &f1).unwrap();
    std::fs::write(&p2, &f2).unwrap();
    let store = Store::open(dir.path().join(".cow")).unwrap();
    let r1 = store.ingest("m/one", &p1).unwrap();
    let r2 = store.ingest("m/two", &p2).unwrap();
    assert!(r2.added < r1.added / 4, "shared tensor not rewritten");
    store.verify("m/one").unwrap();
    store.verify("m/two").unwrap();
    let out = dir.path().join("restored");
    store.restore_to("m/one", &out).unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), f1);
    assert_eq!(std::fs::read(&p1).unwrap(), f1, "source untouched");
    let s = store.stats().unwrap();
    assert_eq!(s.files, 2);
    assert_eq!(s.original as usize, f1.len() + f2.len());
    assert!(s.stored < s.original);
    assert!(store.verify("missing").is_err());
}

#[test]
fn store_detects_a_corrupted_blob() {
    use cow::Store;
    let dir = tempfile::tempdir().unwrap();
    let f = safetensors(&[("a", "BF16", &bf16_weights(9, 20_000))], 0, b"");
    let p = dir.path().join("m.safetensors");
    std::fs::write(&p, &f).unwrap();
    let store = Store::open(dir.path().join(".cow")).unwrap();
    store.ingest("m", &p).unwrap();
    let blob = std::fs::read_dir(dir.path().join(".cow/blobs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().ends_with("-BF16"))
        .unwrap();
    let mut bytes = std::fs::read(&blob).unwrap();
    let n = bytes.len();
    bytes[n / 2] ^= 0xff;
    std::fs::write(&blob, bytes).unwrap();
    assert!(store.verify("m").is_err());
}

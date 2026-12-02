use cow::{Error, ExtractOpts, FileState, Store};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::Path;

fn bytes(seed: u64, n: usize) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

fn put(path: &Path, data: &[u8], mode: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Builds an HF-hub-like entry whose blobs are seeded by `seed`.
fn hf_entry(root: &Path, seed: u64) {
    let b1 = root.join("blobs/1111aaaa");
    let b2 = root.join("blobs/2222bbbb");
    put(&b1, &bytes(seed, 3000), 0o644);
    put(&b2, &bytes(seed + 1, 5000), 0o600);
    put(&root.join("blobs/3333cccc"), b"", 0o644);
    let snap = root.join("snapshots/rev1");
    fs::create_dir_all(snap.join("sub")).unwrap();
    symlink("../../blobs/1111aaaa", snap.join("config.json")).unwrap();
    symlink("../../../blobs/2222bbbb", snap.join("sub/model.bin")).unwrap();
    symlink("../../blobs/3333cccc", snap.join("empty.txt")).unwrap();
    put(&root.join("refs/main"), b"rev1", 0o644);
    fs::create_dir_all(root.join("refs/empty")).unwrap();
}

/// One line per entry: path, kind, mode, and content hash or link target.
fn listing(root: &Path) -> Vec<String> {
    fn go(dir: &Path, rel: &str, out: &mut Vec<String>) {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        for n in names {
            if rel.is_empty() && n == ".cow-tree.json" {
                continue;
            }
            let p = dir.join(&n);
            let r = if rel.is_empty() {
                n.clone()
            } else {
                format!("{rel}/{n}")
            };
            let m = fs::symlink_metadata(&p).unwrap();
            let mode = m.permissions().mode() & 0o7777;
            if m.file_type().is_symlink() {
                out.push(format!("{r} L {}", fs::read_link(&p).unwrap().display()));
            } else if m.is_dir() {
                out.push(format!("{r} D {mode:o}"));
                go(&p, &r, out);
            } else {
                let h = blake3::hash(&fs::read(&p).unwrap()).to_hex();
                out.push(format!("{r} F {mode:o} {h}"));
            }
        }
    }
    let mut out = Vec::new();
    go(root, "", &mut out);
    out
}

fn open(dir: &Path) -> Store {
    Store::open(dir.join("store")).unwrap()
}

fn tree_manifest_path(store_dir: &Path) -> std::path::PathBuf {
    for e in fs::read_dir(store_dir.join("manifests")).unwrap() {
        let p = e.unwrap().path();
        if fs::read_to_string(&p)
            .unwrap()
            .contains("\"kind\":\"tree\"")
        {
            return p;
        }
    }
    panic!("no tree manifest");
}

fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                fs::read(&p).unwrap(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn hf_entry_round_trips() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src/models--org--name");
    hf_entry(&src, 1);
    let store = open(d.path());
    let r = store.ingest_tree("hf", &src).unwrap();
    assert_eq!((r.files, r.symlinks), (4, 3));
    assert_eq!(r.original, 8000 + 4);
    assert!(store.has_tree("hf"));
    assert!(!store.has_tree("nope"));
    assert_eq!(store.list_trees().unwrap(), vec!["hf".to_string()]);
    let dest = d.path().join("out/entry");
    let got = store
        .extract_tree("hf", &dest, ExtractOpts::default())
        .unwrap();
    assert_eq!(
        (got.files, got.symlinks, got.dirs),
        (r.files, r.symlinks, r.dirs)
    );
    assert_eq!(listing(&src), listing(&dest));
    assert_eq!(
        fs::read(dest.join("snapshots/rev1/sub/model.bin")).unwrap(),
        bytes(2, 5000)
    );
    assert_eq!(
        fs::read_link(dest.join("snapshots/rev1/config.json")).unwrap(),
        Path::new("../../blobs/1111aaaa")
    );
    assert!(dest.join("refs/empty").is_dir());
    assert_eq!(
        fs::metadata(dest.join("blobs/2222bbbb"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let leftovers = fs::read_dir(d.path().join("out")).unwrap().count();
    assert_eq!(leftovers, 1);
}

#[test]
fn trees_sharing_blobs_add_nothing() {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    hf_entry(&a, 7);
    hf_entry(&b, 7);
    let store = open(d.path());
    assert!(store.ingest_tree("a", &a).unwrap().added > 0);
    assert_eq!(store.ingest_tree("b", &b).unwrap().added, 0);
}

#[test]
fn extract_then_repack_writes_nothing() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    hf_entry(&src, 3);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    let dest = d.path().join("w");
    store
        .extract_tree("t", &dest, ExtractOpts::default())
        .unwrap();
    let before = (
        snapshot(&d.path().join("store/blobs")),
        snapshot(&d.path().join("store/manifests")),
    );
    for paranoid in [false, true] {
        let r = store.repack_tree_with(&dest, paranoid).unwrap();
        assert_eq!(r.bytes_added, 0);
        assert!(!r.committed && r.changed.is_empty() && r.added.is_empty() && r.deleted.is_empty());
    }
    let after = (
        snapshot(&d.path().join("store/blobs")),
        snapshot(&d.path().join("store/manifests")),
    );
    assert!(before == after);
    assert!(store
        .tree_status(&dest)
        .unwrap()
        .iter()
        .all(|(_, s)| *s == FileState::Clean));
}

#[test]
fn modified_repack_then_extract_equals() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    hf_entry(&src, 4);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    let dest = d.path().join("w");
    store
        .extract_tree("t", &dest, ExtractOpts::default())
        .unwrap();
    // Same size as the original, written immediately after extraction.
    fs::write(dest.join("blobs/1111aaaa"), bytes(99, 3000)).unwrap();
    fs::remove_file(dest.join("refs/main")).unwrap();
    put(&dest.join("snapshots/rev1/new.txt"), b"fresh file", 0o640);
    fs::create_dir_all(dest.join("extra/dir")).unwrap();
    symlink("../refs", dest.join("extra/link")).unwrap();
    let st = store.tree_status(&dest).unwrap();
    assert!(st.contains(&("blobs/1111aaaa".to_string(), FileState::Modified)));
    let r = store.repack_tree(&dest).unwrap();
    assert_eq!(r.changed, vec!["blobs/1111aaaa".to_string()]);
    assert_eq!(r.added, vec!["snapshots/rev1/new.txt".to_string()]);
    assert_eq!(r.deleted, vec!["refs/main".to_string()]);
    assert!(r.committed && r.bytes_added > 0);
    let again = store.repack_tree(&dest).unwrap();
    assert!(!again.committed && again.bytes_added == 0);
    let copy = d.path().join("copy");
    store
        .extract_tree("t", &copy, ExtractOpts::default())
        .unwrap();
    assert_eq!(listing(&dest), listing(&copy));
}

#[test]
fn release_removes_only_recorded_paths() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    hf_entry(&src, 5);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    let dest = d.path().join("w");
    store
        .extract_tree("t", &dest, ExtractOpts::default())
        .unwrap();
    fs::write(dest.join("refs/stray.log"), b"keep me").unwrap();
    let r = store.release_tree_report(&dest).unwrap();
    assert!(r.released);
    assert_eq!(r.unrecorded, vec!["refs/stray.log".to_string()]);
    assert_eq!(fs::read(dest.join("refs/stray.log")).unwrap(), b"keep me");
    assert!(!dest.join("blobs").exists());
    assert!(!dest.join("snapshots").exists());
    assert!(!dest.join(".cow-tree.json").exists());
    assert!(!store.release_tree(&dest).unwrap());

    let clean = d.path().join("clean");
    store
        .extract_tree("t", &clean, ExtractOpts::default())
        .unwrap();
    assert!(store.release_tree(&clean).unwrap());
    assert_eq!(fs::read_dir(&clean).unwrap().count(), 0);
}

#[test]
fn release_without_record_is_a_noop() {
    let d = tempfile::tempdir().unwrap();
    let store = open(d.path());
    let dest = d.path().join("never");
    assert!(!store.release_tree(&dest).unwrap());
    fs::create_dir(&dest).unwrap();
    fs::write(dest.join("f"), b"x").unwrap();
    assert!(!store.release_tree(&dest).unwrap());
    assert!(dest.join("f").exists());
}

#[test]
fn release_refuses_unrepacked_edit() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    hf_entry(&src, 6);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    let dest = d.path().join("w");
    store
        .extract_tree("t", &dest, ExtractOpts::default())
        .unwrap();
    fs::write(dest.join("blobs/2222bbbb"), bytes(50, 5000)).unwrap();
    match store.release_tree(&dest) {
        Err(Error::Refused(m)) => assert!(m.contains("blobs/2222bbbb"), "{m}"),
        other => panic!("expected refusal, got {other:?}"),
    }
    assert!(dest.join("blobs/1111aaaa").exists());
    store.repack_tree(&dest).unwrap();
    assert!(store.release_tree(&dest).unwrap());
    assert!(!dest.join("blobs").exists());
}

#[test]
fn unsafe_symlink_targets_rejected_at_ingest() {
    let d = tempfile::tempdir().unwrap();
    let store = open(d.path());
    for (i, target) in ["/etc/passwd", "../outside", "x/../../outside"]
        .iter()
        .enumerate()
    {
        let src = d.path().join(format!("s{i}"));
        fs::create_dir_all(&src).unwrap();
        symlink(target, src.join("l")).unwrap();
        assert!(
            matches!(store.ingest_tree("bad", &src), Err(Error::Invalid(_))),
            "{target}"
        );
    }
    let deep = d.path().join("deep");
    fs::create_dir_all(deep.join("a")).unwrap();
    symlink("../../outside", deep.join("a/l")).unwrap();
    assert!(matches!(
        store.ingest_tree("bad", &deep),
        Err(Error::Invalid(_))
    ));
    assert!(!store.has_tree("bad"));
    let ok = d.path().join("ok");
    fs::create_dir_all(ok.join("a")).unwrap();
    symlink("../a/./x", ok.join("a/l")).unwrap();
    store.ingest_tree("ok", &ok).unwrap();
}

#[test]
fn tampered_manifest_path_rejected_without_writes() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    hf_entry(&src, 8);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    let mp = tree_manifest_path(&d.path().join("store"));
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&mp).unwrap()).unwrap();
    let entries = v["entries"].as_array_mut().unwrap();
    let f = entries.iter_mut().find(|e| e["kind"] == "file").unwrap();
    f["path"] = serde_json::Value::String("../x".into());
    v.as_object_mut().unwrap().remove("manifest_blake3");
    let sum = blake3::hash(v.to_string().as_bytes()).to_hex().to_string();
    v["manifest_blake3"] = serde_json::Value::String(sum);
    fs::write(&mp, v.to_string()).unwrap();
    let dest = d.path().join("box/dest");
    assert!(store
        .extract_tree("t", &dest, ExtractOpts::default())
        .is_err());
    assert!(!dest.exists());
    assert!(!d.path().join("box/x").exists());
    assert!(!d.path().join("x").exists());
    assert!(
        !d.path().join("box").exists() || fs::read_dir(d.path().join("box")).unwrap().count() == 0
    );
}

#[test]
fn nonempty_destination_refused() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    hf_entry(&src, 9);
    let store = open(d.path());
    store.ingest_tree("t", &src).unwrap();
    let dest = d.path().join("w");
    fs::create_dir(&dest).unwrap();
    fs::write(dest.join("mine"), b"x").unwrap();
    assert!(matches!(
        store.extract_tree("t", &dest, ExtractOpts::default()),
        Err(Error::Refused(_))
    ));
    assert_eq!(fs::read(dest.join("mine")).unwrap(), b"x");
    fs::remove_file(dest.join("mine")).unwrap();
    store
        .extract_tree("t", &dest, ExtractOpts::default())
        .unwrap();
    assert_eq!(listing(&src), listing(&dest));
    assert!(matches!(
        store.extract_tree("missing", &d.path().join("z"), ExtractOpts::default()),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn many_small_files_round_trip() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("cache");
    for i in 0..300u64 {
        let p = src.join(format!("d{}/e{}/f{i}.bin", i % 7, i % 5));
        put(
            &p,
            &bytes(i, (i as usize * 13) % 700),
            if i % 2 == 0 { 0o644 } else { 0o755 },
        );
    }
    let store = open(d.path());
    let r = store.ingest_tree("cache", &src).unwrap();
    assert_eq!(r.files, 300);
    let dest = d.path().join("out");
    let opts = ExtractOpts {
        memory_budget_bytes: 4096,
        ..ExtractOpts::default()
    };
    store.extract_tree("cache", &dest, opts).unwrap();
    assert_eq!(listing(&src), listing(&dest));
    assert!(store.release_tree(&dest).unwrap());
    assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
}

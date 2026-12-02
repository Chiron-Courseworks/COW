//! Ingests every safetensors file under a models root into a COW store, verifying each file
//! decodes bit-exact right after it is stored. Sources are never modified.
//! Usage: compress_models <models-root> <store-dir>
use cow::Store;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.file_name().is_some_and(|n| n == ".cow") {
            continue;
        }
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "safetensors")
            && p.canonicalize().is_ok_and(|c| c == p || true)
        {
            out.push(p);
        }
    }
}

fn main() -> cow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (root, store_dir) = (PathBuf::from(&args[1]), PathBuf::from(&args[2]));
    let store = Store::open(&store_dir)?;
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();
    let mut seen = std::collections::HashSet::new();
    for p in files {
        let real = p.canonicalize()?;
        if !seen.insert(real.clone()) {
            continue;
        }
        let name = p
            .strip_prefix(&root)
            .unwrap_or(&p)
            .to_string_lossy()
            .into_owned();
        let r = store.ingest(&name, &real)?;
        store.verify(&name)?;
        println!("ok {name} original={} added={}", r.original, r.added);
    }
    let s = store.stats()?;
    println!(
        "files {} original {:.3} GB stored {:.3} GB saved {:.1}%",
        s.files,
        s.original as f64 / 1e9,
        s.stored as f64 / 1e9,
        100.0 * (1.0 - s.stored as f64 / s.original as f64)
    );
    Ok(())
}

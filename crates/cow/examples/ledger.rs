//! Archives the given files and prints the size ledger, then verifies every file restores exactly.
use cow::Archive;
use std::path::PathBuf;

fn main() -> cow::Result<()> {
    let mut ar = Archive::new();
    let paths: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    for p in &paths {
        ar.add_path(&p.to_string_lossy(), p)?;
    }
    let s = ar.stats();
    let gb = |b: u64| b as f64 / 1e9;
    println!("original {:.3} GB", gb(s.original));
    println!(
        "after dedup {:.3} GB ({:.1}% saved)",
        gb(s.unique),
        100.0 * (1.0 - s.unique as f64 / s.original as f64)
    );
    println!(
        "encoded {:.3} GB ({:.1}% saved)",
        gb(s.encoded),
        100.0 * s.saved()
    );
    let reloaded = Archive::from_bytes(&ar.to_bytes())?;
    for p in &paths {
        let name = p.to_string_lossy();
        let orig = std::fs::read(p)?;
        assert!(reloaded.restore(&name)? == orig, "mismatch: {name}");
    }
    println!("verified {} files bit-exact", paths.len());
    Ok(())
}

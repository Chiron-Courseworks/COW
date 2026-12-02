use cow::lifecycle::ExtractOpts;
use cow::Store;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (src, store_dir, out) = (
        PathBuf::from(&a[1]),
        PathBuf::from(&a[2]),
        PathBuf::from(&a[3]),
    );
    let gib = std::fs::metadata(&src).unwrap().len() as f64 / (1u64 << 30) as f64;
    let store = Store::open(&store_dir).unwrap();
    let t = Instant::now();
    let rep = store.ingest("bench", &src).unwrap();
    let ing = t.elapsed().as_secs_f64();
    println!(
        "ingest {gib:.2} GiB in {ing:.1}s = {:.2} GiB/s, stored {:.2} GiB",
        gib / ing,
        rep.added as f64 / (1u64 << 30) as f64
    );
    std::fs::create_dir_all(&out).unwrap();
    let t = Instant::now();
    store
        .extract("bench", &out, ExtractOpts::default())
        .unwrap();
    let ex = t.elapsed().as_secs_f64();
    println!("extract in {ex:.1}s = {:.2} GiB/s", gib / ex);
    let t = Instant::now();
    let r = store.repack(&out).unwrap();
    let rp = t.elapsed().as_secs_f64();
    println!(
        "repack unmodified in {rp:.1}s = {:.2} GiB/s ({r:?})",
        gib / rp
    );
}

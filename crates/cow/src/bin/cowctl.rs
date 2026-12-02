//! Command line driver over a COW store for shell callers.
//!
//! `cowctl <store-dir> <command> <args...>` with commands `tree-ingest <name> <dir>`,
//! `tree-extract <name> <dest> [--exclude-suffix <suf>]...`, `tree-cat <name> <relpath>`,
//! `tree-ls <name>`, `tree-repack <dest>`, `tree-release <dest>`,
//! `tree-status <dest>`, `tree-has <name>`, `file-extract <name> <dest-dir>` and
//! `file-ingest <name> <path>`. `tree-cat` streams the stored file's bytes to stdout without
//! writing any file; its output is valid only when the exit code is 0. `tree-ls` prints
//! `<len>\t<path>` per file, with `\t-> <target>` for symlinks. A tree extracted with
//! `--exclude-suffix` is partial and cannot be repacked.
//! Exit codes: 0 success, 1 error, 3 refused, 4 not stored.
//! `COW_THREADS` sets the worker pool size (default 12) and `COW_MEMORY_BUDGET_MIB` the
//! extraction memory budget.

use cow::{Error, ExtractOpts, FileState, Store};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

fn env_u64(key: &str) -> Option<u64> {
    std::env::var(key).ok()?.trim().parse().ok()
}

fn run(args: &[String]) -> cow::Result<u8> {
    let threads = env_u64("COW_THREADS").unwrap_or(12).max(1) as usize;
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global();
    let mut opts = ExtractOpts::default();
    if let Some(mib) = env_u64("COW_MEMORY_BUDGET_MIB") {
        opts.memory_budget_bytes = mib.saturating_mul(1 << 20);
    }
    let store = Store::open(&args[0])?;
    let a = |i: usize| -> cow::Result<&str> {
        args.get(i)
            .map(String::as_str)
            .ok_or(Error::Invalid("missing argument"))
    };
    match a(1)? {
        "tree-ingest" => {
            let r = store.ingest_tree(a(2)?, Path::new(a(3)?))?;
            println!(
                "ingested tree {}: {} files, {} symlinks, {} dirs, {} bytes, {} added",
                a(2)?,
                r.files,
                r.symlinks,
                r.dirs,
                r.original,
                r.added
            );
        }
        "tree-extract" => {
            let mut opts = opts;
            let mut i = 4;
            while i < args.len() {
                if args[i] != "--exclude-suffix" {
                    return Err(Error::Invalid("unknown tree-extract option"));
                }
                opts.exclude_suffixes.push(a(i + 1)?.to_string());
                i += 2;
            }
            let r = store.extract_tree(a(2)?, Path::new(a(3)?), opts)?;
            println!(
                "extracted tree {} to {}: {} files, {} symlinks, {} dirs, {} bytes",
                r.name,
                r.path.display(),
                r.files,
                r.symlinks,
                r.dirs,
                r.bytes
            );
        }
        "tree-cat" => {
            let stdout = std::io::stdout();
            let mut out = std::io::BufWriter::with_capacity(1 << 20, stdout.lock());
            if let Err(e) =
                store.stream_tree_file_with_budget(a(2)?, a(3)?, opts.memory_budget_bytes, &mut out)
            {
                drop(out.into_parts());
                return Err(e);
            }
            out.flush()?;
        }
        "tree-ls" => {
            let stdout = std::io::stdout();
            let mut out = std::io::BufWriter::new(stdout.lock());
            for f in store.tree_file_list(a(2)?)? {
                match &f.link_target {
                    Some(t) => writeln!(out, "{}\t{}\t-> {}", f.len, f.path, t)?,
                    None => writeln!(out, "{}\t{}", f.len, f.path)?,
                }
            }
            out.flush()?;
        }
        "tree-repack" => {
            let r = store.repack_tree(Path::new(a(2)?))?;
            println!(
                "repacked {}: {} changed, {} added, {} deleted, {} hashed, {} bytes added",
                a(2)?,
                r.changed.len(),
                r.added.len(),
                r.deleted.len(),
                r.hashed,
                r.bytes_added
            );
        }
        "tree-release" => {
            let r = store.release_tree_report(Path::new(a(2)?))?;
            println!(
                "{} {}: {} unrecorded paths kept",
                if r.released {
                    "released"
                } else {
                    "nothing to release at"
                },
                a(2)?,
                r.unrecorded.len()
            );
            for p in &r.unrecorded {
                eprintln!("kept: {p}");
            }
        }
        "tree-status" => {
            let st = store.tree_status(Path::new(a(2)?))?;
            let count = |s: FileState| st.iter().filter(|(_, x)| *x == s).count();
            println!(
                "status {}: {} clean, {} modified, {} repacked",
                a(2)?,
                count(FileState::Clean),
                count(FileState::Modified),
                count(FileState::Repacked)
            );
            for (p, s) in &st {
                if *s == FileState::Modified {
                    eprintln!("modified: {p}");
                }
            }
        }
        "tree-has" => {
            let has = store.has_tree(a(2)?);
            println!(
                "tree {} {}",
                a(2)?,
                if has { "stored" } else { "not stored" }
            );
            return Ok(if has { 0 } else { 4 });
        }
        "file-extract" => {
            let r = store.extract(a(2)?, Path::new(a(3)?), opts)?;
            println!(
                "extracted {} to {}: {} bytes",
                r.name,
                r.path.display(),
                r.len
            );
        }
        "file-ingest" => {
            let r = store.ingest(a(2)?, Path::new(a(3)?))?;
            println!(
                "ingested {}: {} bytes, {} added",
                a(2)?,
                r.original,
                r.added
            );
        }
        _ => return Err(Error::Invalid("unknown command")),
    }
    Ok(0)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!(
            "usage: cowctl <store-dir> <command> <args...>\n  \
             tree-ingest <name> <dir> | tree-extract <name> <dest> [--exclude-suffix <suf>]...\n  \
             tree-cat <name> <relpath> | tree-ls <name> | tree-repack <dest> | tree-release <dest>\n  \
             tree-status <dest> | tree-has <name> | file-extract <name> <dest-dir> | file-ingest <name> <path>"
        );
        return ExitCode::from(1);
    }
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(Error::Refused(m)) => {
            eprintln!("refused: {m}");
            ExitCode::from(3)
        }
        Err(Error::NotFound(n)) => {
            eprintln!("not stored: {n}");
            ExitCode::from(4)
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

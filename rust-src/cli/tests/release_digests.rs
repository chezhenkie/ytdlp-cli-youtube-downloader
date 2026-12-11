//! G2 addition (phase 2): the bundle digests pinned in
//! `RELEASE-NOTES.md` are checked with the hand-rolled sha256 whenever
//! the release artifacts exist locally. `releases/` is gitignored, so
//! the hashing part skips in CI and on fresh clones, but the notes'
//! internal consistency always runs first: every digest row is 64-hex,
//! the digest rows name exactly the eight release assets, and the size
//! table names the same set. The README carries no digest rows: the
//! same file ships inside every bundle, so a release's numbers live in
//! that release's notes only.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use ytsumrizer::sha256::Sha256;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Streaming hash, 1 MiB chunks, mirroring the python `sha256_file`.
fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(digest: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0xF) as usize] as char);
    }
    out
}

/// Digest rows in the notes look like `<digest>  <artifact file name>`;
/// the name embeds the release tag. A line counts as a digest row when
/// its second token is such a name, whatever the first token holds, so
/// a malformed digest is collected and then refused by the 64-hex
/// assertion instead of silently dropping out of the row set.
fn digest_rows(text: &str) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(digest), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        if name.starts_with("ytsumrizer-v") {
            rows.push((digest.to_string(), name.to_string()));
        }
    }
    rows
}

/// The release assets, by the suffix after `ytsumrizer-v<ver>-`.
const ASSET_SUFFIXES: [&str; 8] = [
    "windows.zip",
    "windows-setup.exe",
    "windows-arm64.zip",
    "linux.tar.gz",
    "linux-arm64.tar.gz",
    "linux-musl.tar.gz",
    "linux-arm64-musl.tar.gz",
    "macos-arm64.pkg",
];

/// The exact asset names for the version a digest row names.
fn expected_assets(first_row_name: &str) -> BTreeSet<String> {
    let rest = first_row_name
        .strip_prefix("ytsumrizer-")
        .expect("digest row name starts with ytsumrizer-");
    let version = rest
        .split('-')
        .next()
        .expect("digest row name carries a version");
    ASSET_SUFFIXES
        .iter()
        .map(|suffix| format!("ytsumrizer-{version}-{suffix}"))
        .collect()
}

/// Asset file names in the notes' size table (the backticked first
/// column of the "What is in this release" table).
fn size_table_names(text: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in text.lines() {
        if !line.trim_start().starts_with('|') {
            continue;
        }
        for column in line.split('|') {
            let name = column.trim().trim_matches('`');
            if name.starts_with("ytsumrizer-v") {
                names.insert(name.to_string());
            }
        }
    }
    names
}

/// A README that ships inside every bundle must not pin any release, in
/// any shape: a versioned artifact name or a digest token counts, even
/// when the line is a table row rather than a checksum block.
fn release_pin(text: &str) -> Option<String> {
    for line in text.lines() {
        for token in line.split(|c: char| {
            !(c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' || c == '<' || c == '>')
        }) {
            let lower = token.to_ascii_lowercase();
            let versioned = lower.starts_with("ytsumrizer-v")
                && lower
                    .as_bytes()
                    .get("ytsumrizer-v".len())
                    .is_some_and(|b| b.is_ascii_digit());
            let digest = token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit());
            if versioned || digest {
                return Some(line.to_string());
            }
        }
    }
    None
}

/// Every file under `releases/`, at any depth: the release tree keeps
/// the published files under per-flavour bundle folders.
fn release_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            release_files(&path, found);
        } else {
            found.push(path);
        }
    }
}

#[test]
fn notes_pinned_digests_match_when_releases_exist() {
    let root = repo_root();
    let readme = std::fs::read_to_string(root.join("README.md")).expect("README.md readable");
    if let Some(line) = release_pin(&readme) {
        panic!("README.md ships in every bundle and must not pin a release: {line}");
    }

    let notes =
        std::fs::read_to_string(root.join("RELEASE-NOTES.md")).expect("RELEASE-NOTES.md readable");
    let rows = digest_rows(&notes);
    assert!(!rows.is_empty(), "RELEASE-NOTES.md carries no digest rows");
    for (digest, name) in &rows {
        assert!(
            digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
            "RELEASE-NOTES.md digest row for {name} is not 64 hex: {digest}"
        );
    }
    let expected = expected_assets(&rows[0].1);
    let row_names: BTreeSet<String> = rows.iter().map(|(_, name)| name.clone()).collect();
    assert_eq!(
        rows.len(),
        expected.len(),
        "RELEASE-NOTES.md digest rows do not name each release asset exactly once"
    );
    assert_eq!(
        row_names, expected,
        "RELEASE-NOTES.md digest rows do not name exactly the eight release assets"
    );
    assert_eq!(
        size_table_names(&notes),
        expected,
        "RELEASE-NOTES.md size table does not name exactly the eight release assets"
    );

    let mut files = Vec::new();
    release_files(&root.join("releases"), &mut files);
    if files.is_empty() {
        println!("releases/ absent: RELEASE-NOTES digest check skipped (dev-only, per the plan)");
        return;
    }
    let mut present = 0;
    for (digest, name) in &rows {
        let path = files.iter().find(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy() == name.as_str())
                .unwrap_or(false)
        });
        let Some(path) = path else {
            continue;
        };
        present += 1;
        let got = sha256_file(path).unwrap_or_else(|e| panic!("hash {}: {e}", path.display()));
        assert_eq!(&got, digest, "digest mismatch for {name}");
    }
    assert_eq!(
        present,
        rows.len(),
        "some pinned artifacts are missing locally: {present} of {} found",
        rows.len()
    );
    println!("{present} release artifacts hashed and matched");
}

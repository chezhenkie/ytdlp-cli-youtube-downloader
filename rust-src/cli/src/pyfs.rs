//! Filesystem primitives with python's semantics (specsheet section 4,
//! layer 7; the phase-8 port notes): `os.replace`,
//! `tempfile.mkdtemp`, `shutil.rmtree(ignore_errors=True)`, the
//! `os.chmod(target, 0o755)` step and
//! `Path.with_name(name + ".part")`.
//!
//! Only the updaters and the ffmpeg install use these; every other path
//! in the port is rendered by `resolve`. The differences from the std
//! calls are the ones python's behaviour depends on: `mkdtemp` must
//! hand out a name nobody else holds, and `rmtree` must swallow every
//! error because it runs in a `finally` that must not mask the real
//! result. `replace` is `std::fs::rename` (which overwrites on windows
//! too); the wrapper stays so the replace steps keep one named call
//! site.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

/// `os.replace(src, dst)`: rename over whatever is already there.
/// `std::fs::rename` already overwrites on windows (MoveFileExW with
/// MOVEFILE_REPLACE_EXISTING), so this is the same call; the wrapper
/// keeps the one choke point the updaters' replace steps cite.
pub fn replace(src: &str, dst: &str) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        fn wide(path: &str) -> Vec<u16> {
            std::ffi::OsStr::new(path)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        }
        let (from, to) = (wide(src), wide(dst));
        let ok = unsafe {
            windows_sys::Win32::Storage::FileSystem::MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                windows_sys::Win32::Storage::FileSystem::MOVEFILE_REPLACE_EXISTING,
            )
        };
        if ok != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
    #[cfg(not(windows))]
    {
        std::fs::rename(src, dst)
    }
}

/// Serial suffix for `mkdtemp`; the atomic `create_dir` is what makes a
/// collision impossible, this only keeps the names apart.
static MKDTEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// One staging directory: mode `0o700` on unix, as python's `mkdtemp`
/// creates it, so the stage is never listable through the umask (P48).
#[cfg(unix)]
fn create_stage_dir(path: &str) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(path)
}

#[cfg(not(unix))]
fn create_stage_dir(path: &str) -> io::Result<()> {
    std::fs::create_dir(path)
}

/// `tempfile.mkdtemp(prefix, dir)`: a fresh directory whose name starts
/// with `prefix`, created inside `dir`.
pub fn mkdtemp(prefix: &str, dir: &str) -> io::Result<String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    for _ in 0..64 {
        let seq = MKDTEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = crate::resolve::py_path_join(dir, &format!("{prefix}{stamp:x}-{seq:x}"));
        match create_stage_dir(&path) {
            Ok(()) => return Ok(path),
            // taken by someone else: another name, same guarantee
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("no free temp name"))
}

/// `shutil.rmtree(path, ignore_errors=True)`: best effort, every error
/// swallowed, symlinks unlinked rather than followed. The walk is an
/// explicit stack over the real `PathBuf` entries (P51): no recursion
/// depth limit from the tree depth, and a name that is not valid UTF-8
/// is walked as itself instead of a lossy stand-in.
pub fn rmtree_quiet(path: &str) {
    let root = std::path::Path::new(path);
    let Ok(meta) = std::fs::symlink_metadata(root) else {
        return;
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        let _ = std::fs::remove_file(root);
        return;
    }
    let mut stack = vec![root.to_path_buf()];
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    while let Some(dir) = stack.pop() {
        dirs.push(dir.clone());
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let entry_path = entry.path();
            match std::fs::symlink_metadata(&entry_path) {
                Ok(entry_meta) if entry_meta.is_dir() && !entry_meta.file_type().is_symlink() => {
                    stack.push(entry_path);
                }
                Ok(_) => {
                    let _ = std::fs::remove_file(&entry_path);
                }
                Err(_) => {}
            }
        }
    }
    // preorder collected ancestors before descendants: reverse removes
    // every directory only after its contents are gone
    for dir in dirs.iter().rev() {
        let _ = std::fs::remove_dir(dir);
    }
}

/// `os.chmod(target, 0o755)`, which python only calls when
/// `os.name != "nt"`.
pub fn chmod_755(path: &str) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

/// `dest.with_name(dest.name + suffix)`: the sibling name. A trailing
/// separator is trimmed first (so `a/b/` siblings `a/b.part`, as
/// python's `Path` reads it), except at a root, where trimming would
/// eat the whole path (P52). An empty path stays the suffix alone.
pub fn with_suffix(path: &str, suffix: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    let base = if trimmed.is_empty() || trimmed.ends_with(':') {
        path
    } else {
        trimmed
    };
    format!("{base}{suffix}")
}

/// `Path.unlink(missing_ok=True)`.
pub fn remove_quiet(path: &str) {
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> String {
        let dir = std::env::temp_dir()
            .join(format!(
                "ytsumrizer-pyfs-test-{}-{name}",
                std::process::id()
            ))
            .to_string_lossy()
            .into_owned();
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn with_suffix_takes_the_last_component() {
        assert_eq!(with_suffix("/a/b/blob.zip", ".part"), "/a/b/blob.zip.part");
        assert_eq!(with_suffix("blob.zip", ".part"), "blob.zip.part");
        assert_eq!(
            with_suffix("/a/b/ffmpeg.exe", ".new"),
            "/a/b/ffmpeg.exe.new"
        );
        // P52: a trailing separator trims before the suffix appends,
        // except at a root
        assert_eq!(
            with_suffix("/a/b/blob.zip/", ".part"),
            with_suffix("/a/b/blob.zip", ".part")
        );
        assert_eq!(with_suffix("/a/b/blob.zip/", ".part"), "/a/b/blob.zip.part");
        assert_eq!(with_suffix("/", ".part"), "/.part", "root kept");
        assert_eq!(with_suffix("C:\\", ".part"), "C:\\.part", "drive root kept");
    }

    #[test]
    fn replace_overwrites_an_existing_file() {
        let dir = scratch("replace");
        let old = format!("{dir}/old");
        let new = format!("{dir}/new");
        std::fs::write(&old, b"old bytes").unwrap();
        std::fs::write(&new, b"new bytes").unwrap();
        replace(&new, &old).unwrap();
        assert_eq!(std::fs::read(&old).unwrap(), b"new bytes");
        assert!(!std::path::Path::new(&new).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mkdtemp_hands_out_distinct_directories() {
        let dir = scratch("mkdtemp");
        let mut made = Vec::new();
        for _ in 0..4 {
            let path = mkdtemp(".ff-", &dir).unwrap();
            assert!(
                std::path::Path::new(&path)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(".ff-"),
                "prefix kept: {path}"
            );
            assert!(!made.contains(&path), "fresh name: {path}");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&path).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o700, "stage dir is owner-only: {path}");
            }
            made.push(path);
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4);
        rmtree_quiet(&dir);
        assert!(!std::path::Path::new(&dir).exists());
    }

    #[test]
    fn rmtree_quiet_swallows_everything() {
        let dir = scratch("rmtree");
        let nested = format!("{dir}/.ff-1/bin");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(format!("{nested}/ffmpeg"), b"x").unwrap();
        rmtree_quiet(&dir);
        assert!(!std::path::Path::new(&dir).exists());
        // a second pass and a missing path are both no-ops
        rmtree_quiet(&dir);
        rmtree_quiet(&format!("{dir}/gone"));
    }

    /// P51: the walk is iterative over real paths - a tree nested past
    /// recursion comfort, a symlink inside it and a non-UTF-8 file name
    /// all come away, and the symlink target outside the tree stays.
    #[cfg(unix)]
    #[test]
    fn rmtree_quiet_walks_deep_trees_and_real_paths() {
        // a deep chain, built iteratively
        let deep = scratch("rmtree-deep");
        let mut cur = std::path::PathBuf::from(&deep);
        for _ in 0..400 {
            cur.push("a");
            std::fs::create_dir(&cur).unwrap();
        }
        std::fs::write(cur.join("leaf"), b"x").unwrap();
        rmtree_quiet(&deep);
        assert!(
            !std::path::Path::new(&deep).exists(),
            "deep tree removed in full"
        );

        // a symlink inside the tree unlinks without following; on
        // Linux a non-UTF-8 name joins it and is walked as itself
        // (macOS filesystems reject arbitrary name bytes at creation)
        let dir = scratch("rmtree-real");
        let outside = scratch("rmtree-outside");
        let keep = format!("{outside}/keep");
        std::fs::write(&keep, b"keep me").unwrap();
        std::os::unix::fs::symlink(&outside, format!("{dir}/link")).unwrap();
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::ffi::OsStringExt;
            let mut bad_bytes = format!("{dir}/bad-").into_bytes();
            bad_bytes.push(0xff);
            let bad_name = std::ffi::OsString::from_vec(bad_bytes);
            std::fs::write(&bad_name, b"x").unwrap();
        }
        rmtree_quiet(&dir);
        assert!(
            !std::path::Path::new(&dir).exists(),
            "tree with link removed"
        );
        assert_eq!(
            std::fs::read(&keep).unwrap(),
            b"keep me",
            "link target untouched"
        );
        std::fs::remove_dir_all(&outside).unwrap();
    }

    #[test]
    fn chmod_755_leaves_the_file_readable() {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("chmod");
        let path = format!("{dir}/ffmpeg");
        std::fs::write(&path, b"x").unwrap();
        chmod_755(&path).unwrap();
        let meta = std::fs::metadata(&path).unwrap();
        #[cfg(unix)]
        assert_eq!(meta.permissions().mode() & 0o777, 0o755);
        #[cfg(not(unix))]
        assert!(meta.len() == 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

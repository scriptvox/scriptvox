//! Folders ScriptVox writes into and files it copies out of a project, which can come from another person. A link
//! there is refused, so a write or a copy stays on the file the name says.

use std::io;
use std::path::Path;

/// Check an output without creating a probe file or any missing folders.
/// The actual open can still fail if permissions change after this check.
pub(crate) fn check_output(out: &Path) -> io::Result<()> {
    fn writable(path: &Path, directory: bool) -> io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let name = std::ffi::CString::new(path.as_os_str().as_bytes())?;
            let mode = libc::W_OK | if directory { libc::X_OK } else { 0 };
            // SAFETY: name owns the terminated string throughout access().
            if unsafe { libc::access(name.as_ptr(), mode) } != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        #[cfg(not(unix))]
        if !directory && path.metadata()?.permissions().readonly() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }
    let folder = out.parent().unwrap_or(Path::new("."));
    let parent = folder
        .ancestors()
        .find(|p| p.exists())
        .unwrap_or(Path::new("."));
    if !parent.is_dir() {
        return Err(io::Error::other(format!(
            "{} is not a folder",
            parent.display()
        )));
    }
    writable(parent, true)?;
    if out.exists() {
        if !out.is_file() {
            return Err(io::Error::other("expected a file"));
        }
        writable(out, false)?;
    }
    Ok(())
}

fn refused(path: &Path, what: &str) -> io::Error {
    io::Error::other(format!(
        "{} is {what}; ScriptVox does not follow links in a project. Nothing was written",
        path.display()
    ))
}

/// Fails, naming the path, when `path` is there and is not a plain file (a link, a folder, a device).
pub fn plain_file(path: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if !m.file_type().is_file() => Err(refused(path, "not a plain file")),
        _ => Ok(()),
    }
}

/// Fails, naming the path, when `base/rel`, a folder on the way from `base` to it, or anything inside it is a link
/// (only its own entries when `deep` is false: a run folder holds tool caches with links of their own). `base` itself
/// is checked only when `rel` is empty (a folder the user named). A part that is not there yet passes: what
/// `create_dir_all` makes later is a real folder.
// ponytail: a deep walk reads the whole folder; slow only if a user names a huge --dir.
pub fn no_links(base: &Path, rel: &Path, deep: bool) -> io::Result<()> {
    fn link(p: &Path) -> io::Result<()> {
        match std::fs::symlink_metadata(p) {
            Ok(m) if m.file_type().is_symlink() => Err(refused(p, "a link")),
            _ => Ok(()),
        }
    }
    fn walk(d: &Path, deep: bool) -> io::Result<()> {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let t = e.file_type()?;
            if t.is_symlink() {
                return Err(refused(&e.path(), "a link"));
            }
            if deep && t.is_dir() {
                walk(&e.path(), deep)?;
            }
        }
        Ok(())
    }
    if rel.as_os_str().is_empty() {
        link(base)?;
    }
    let mut at = base.to_path_buf();
    for c in rel.components() {
        at.push(c);
        link(&at)?;
    }
    walk(&at, deep)
}

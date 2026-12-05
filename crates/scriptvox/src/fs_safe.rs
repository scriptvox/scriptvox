//! Folders ScriptVox writes into and files it copies out of a project, which can come from another person. A link
//! there is refused, so a write or a copy stays on the file the name says.

use std::io;
use std::path::Path;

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

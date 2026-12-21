#[cfg(unix)]
use std::ffi::OsString;
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    Error, Result,
    git::{Git, GitBackend},
};

pub trait ConfigMigrator {
    /// Lists the local-only files that would be copied, without copying them.
    fn discover(&self, source: &Path) -> Result<Vec<PathBuf>>;
    fn migrate(&self, source: &Path, destination: &Path) -> Result<Vec<PathBuf>>;
}
pub struct LocalConfigMigrator<'a> {
    pub git: &'a Git,
}

impl ConfigMigrator for LocalConfigMigrator<'_> {
    fn discover(&self, source: &Path) -> Result<Vec<PathBuf>> {
        let mut output = self.git.run(
            source,
            &[
                "ls-files".into(),
                "--others".into(),
                "--exclude-standard".into(),
                "-z".into(),
            ],
        )?;
        output.extend(self.git.run(
            source,
            &[
                "ls-files".into(),
                "--others".into(),
                "--ignored".into(),
                "--exclude-standard".into(),
                "-z".into(),
            ],
        )?);
        let mut candidates = output
            .split(|b| *b == 0)
            .filter(|b| !b.is_empty())
            .filter_map(relative_from_git)
            .filter(|p| selected(p))
            .collect::<Vec<_>>();
        candidates.sort();
        candidates.dedup();
        Ok(candidates)
    }

    fn migrate(&self, source: &Path, destination: &Path) -> Result<Vec<PathBuf>> {
        let candidates = self.discover(source)?;
        let mut created = vec![];
        for relative in candidates {
            let from = source.join(&relative);
            if !from.exists() {
                continue;
            }
            let metadata = fs::symlink_metadata(&from)?;
            if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
                rollback(&created);
                return Err(Error::Safety(format!(
                    "refusing to migrate special file {}",
                    from.display()
                )));
            }
            let to = destination.join(&relative);
            if to.exists() {
                rollback(&created);
                return Err(Error::Safety(format!(
                    "migration destination already exists: {}",
                    to.display()
                )));
            }
            if let Some(parent) = to.parent() {
                crate::platform::ensure_dir(parent)?;
            }
            let tmp = to.with_extension(format!("agentwt-{}.tmp", std::process::id()));
            if let Err(e) = fs::copy(&from, &tmp).and_then(|_| fs::rename(&tmp, &to)) {
                let _ = fs::remove_file(&tmp);
                rollback(&created);
                return Err(e.into());
            }
            crate::platform::secure_file(&to)?;
            created.push(to);
        }
        Ok(created)
    }
}
fn selected(path: &Path) -> bool {
    let first = path
        .components()
        .next()
        .map(|c| c.as_os_str().to_string_lossy())
        .unwrap_or_default();
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    (name == ".env" || name.starts_with(".env.")) || first == ".claude" || first == ".cursor"
}
fn rollback(paths: &[PathBuf]) {
    for path in paths.iter().rev() {
        let _ = fs::remove_file(path);
    }
}
#[cfg(unix)]
fn relative_from_git(bytes: &[u8]) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let p = PathBuf::from(OsString::from_vec(bytes.to_vec()));
    safe_relative(p)
}
#[cfg(windows)]
fn relative_from_git(bytes: &[u8]) -> Option<PathBuf> {
    safe_relative(PathBuf::from(String::from_utf8_lossy(bytes).into_owned()))
}
fn safe_relative(p: PathBuf) -> Option<PathBuf> {
    (!p.is_absolute()
        && p.components()
            .all(|c| matches!(c, std::path::Component::Normal(_))))
    .then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection() {
        assert!(selected(Path::new(".env.local")));
        assert!(selected(Path::new(".claude/settings.local.json")));
        assert!(!selected(Path::new("src/a.rs")));
    }

    #[test]
    fn safe_relative_never_accepts_escapes() {
        let mut state = 0x1234_5678_9abc_def0u64;
        for _ in 0..2_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let len = (state % 24) as usize;
            let mut bytes = Vec::with_capacity(len);
            for _ in 0..len {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push((state & 0xff) as u8);
            }
            let path = PathBuf::from(String::from_utf8_lossy(&bytes).into_owned());
            if let Some(safe) = safe_relative(path) {
                assert!(!safe.is_absolute());
                assert!(
                    safe.components()
                        .all(|c| matches!(c, std::path::Component::Normal(_)))
                );
            }
        }
    }
}

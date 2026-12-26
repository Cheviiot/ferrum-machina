//! Пути данных, записанные под Windows (и в XML модов), на Linux ищутся с учётом регистра как на
//! Windows: если файла с точным именем нет, компоненты пути подбираются без учёта регистра.

use std::path::{Component, Path, PathBuf};

/// Ближайшее совпадение пути: существующий путь как есть, иначе — с исправленным регистром
/// компонентов; не найденный компонент оставляет остаток пути исходным.
pub fn resolve(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(name) => {
                let candidate = out.join(name);
                if candidate.exists() {
                    out = candidate;
                    continue;
                }
                match find_ci(&out, name) {
                    Some(found) => out.push(found),
                    None => return path.to_path_buf(),
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn find_ci(dir: &Path, name: &std::ffi::OsStr) -> Option<std::ffi::OsString> {
    let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
    let wanted = name.to_string_lossy().to_lowercase();
    let mut entries: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name()).collect();
    entries.sort();
    entries.into_iter().find(|entry| entry.to_string_lossy().to_lowercase() == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_case_insensitively() {
        let dir = std::env::temp_dir().join(format!("exm_ci_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Sub")).unwrap();
        std::fs::write(dir.join("Sub/File.XML"), b"x").unwrap();
        let found = resolve(&dir.join("sub/file.xml"));
        assert!(found.is_file(), "путь с другим регистром должен находиться: {}", found.display());
        assert_eq!(std::fs::read(&found).unwrap(), b"x");
        let missing = dir.join("sub/none.xml");
        assert_eq!(resolve(&missing), missing);
        std::fs::remove_dir_all(&dir).ok();
    }
}

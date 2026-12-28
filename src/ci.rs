//! Пути данных, записанные под Windows (и в XML модов), на Linux ищутся с учётом регистра как на
//! Windows: если файла с точным именем нет, компоненты пути подбираются без учёта регистра.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

/// Ближайшее совпадение пути: существующий путь как есть, иначе — с исправленным регистром
/// компонентов; не найденный компонент оставляет остаток пути исходным.
///
/// Разрешение кэшируется: один и тот же путь (модели, текстуры, XML) спрашивают многократно, а на
/// Android каждый `stat`/`read_dir` заметно дорог. Каталоги читаются не чаще раза за запуск.
pub fn resolve(path: &Path) -> PathBuf {
    static RESOLVED: Mutex<Option<HashMap<PathBuf, PathBuf>>> = Mutex::new(None);
    {
        let guard = RESOLVED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = guard.as_ref().and_then(|m| m.get(path)) {
            return hit.clone();
        }
    }
    let out = resolve_uncached(path);
    RESOLVED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(path.to_path_buf(), out.clone());
    out
}

fn resolve_uncached(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(name) => {
                // Как в оригинале: сперва точное имя (`stat`), и только при его отсутствии — листинг
                // каталога без учёта регистра (кэшируется: один `read_dir` на каталог за запуск).
                let candidate = out.join(name);
                if candidate.exists() {
                    out = candidate;
                    continue;
                }
                match find_entry(&out, name) {
                    Some(found) => out.push(found),
                    None => return path.to_path_buf(),
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn find_entry(dir: &Path, name: &std::ffi::OsStr) -> Option<OsString> {
    static DIRS: Mutex<Option<HashMap<PathBuf, Vec<OsString>>>> = Mutex::new(None);
    let key = if dir.as_os_str().is_empty() { PathBuf::from(".") } else { dir.to_path_buf() };
    let lookup = |entries: &[OsString]| -> Option<OsString> {
        if let Some(exact) = entries.iter().find(|e| e.as_os_str() == name) {
            return Some(exact.clone());
        }
        let wanted = name.to_string_lossy().to_lowercase();
        entries.iter().find(|e| e.to_string_lossy().to_lowercase() == wanted).cloned()
    };
    if let Some(entries) = DIRS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&key)) {
        return lookup(entries);
    }
    // Листинг читаем без блокировки: медленный `read_dir` не должен задерживать другие потоки.
    let mut entries: Vec<OsString> = std::fs::read_dir(&key).ok()?.flatten().map(|e| e.file_name()).collect();
    entries.sort();
    let found = lookup(&entries);
    DIRS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).entry(key).or_insert(entries);
    found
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

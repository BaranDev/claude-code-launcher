use super::path_env::*;

#[test]
fn appends_after_existing_entries_keeping_variables() {
    assert_eq!(
        append_path_entry("C:\\a;%USERPROFILE%\\b", "C:\\x"),
        Some("C:\\a;%USERPROFILE%\\b;C:\\x".to_string())
    );
}

#[test]
fn present_entry_is_not_added_again() {
    assert_eq!(append_path_entry("C:\\a;C:\\X", "c:\\x"), None);
    assert_eq!(append_path_entry("C:\\a;C:\\x\\", "C:\\x"), None);
    assert_eq!(append_path_entry("C:\\a;C:\\x", "C:\\x\\"), None);
}

#[test]
fn empty_current_gives_just_the_entry() {
    assert_eq!(append_path_entry("", "C:\\x"), Some("C:\\x".to_string()));
}

#[test]
fn trailing_separator_does_not_double() {
    assert_eq!(
        append_path_entry("C:\\a;", "C:\\x"),
        Some("C:\\a;C:\\x".to_string())
    );
}

#[cfg(windows)]
mod registry_tests {
    use std::path::Path;

    use super::super::path_env::append_to_registry_path;
    use super::super::registry::{ValueKind, delete_key, open_key, read_text, write_text};

    #[test]
    fn two_appends_write_once_and_keep_the_expandable_type() {
        let subkey = format!("Software\\claude-launcher-test-{}", std::process::id());
        let key = open_key(&subkey).unwrap();
        write_text(&key, "Path", ValueKind::Expandable, "%USERPROFILE%\\a").unwrap();
        let first = append_to_registry_path(&subkey, Path::new("C:\\x"));
        let second = append_to_registry_path(&subkey, Path::new("C:\\x"));
        let stored = read_text(&key, "Path");
        drop(key);
        delete_key(&subkey).unwrap();
        assert_eq!(first, Ok(true));
        assert_eq!(second, Ok(false));
        assert_eq!(
            stored,
            Ok(Some((
                "%USERPROFILE%\\a;C:\\x".to_string(),
                ValueKind::Expandable
            )))
        );
    }

    #[test]
    fn missing_value_is_created_expandable() {
        let subkey = format!(
            "Software\\claude-launcher-test-missing-{}",
            std::process::id()
        );
        let key = open_key(&subkey).unwrap();
        let wrote = append_to_registry_path(&subkey, Path::new("C:\\x"));
        let stored = read_text(&key, "Path");
        drop(key);
        delete_key(&subkey).unwrap();
        assert_eq!(wrote, Ok(true));
        assert_eq!(
            stored,
            Ok(Some(("C:\\x".to_string(), ValueKind::Expandable)))
        );
    }
}

use std::fs;
use std::path::Path;

use super::check_skin;

fn write_skin(launcher: &Path, name: &str, text: &str) {
    let folder = launcher.join("skins").join(name);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("skin.toml"), text).unwrap();
}

fn run_check(name: &str, launcher: &Path) -> (i32, Vec<u8>) {
    let mut out = Vec::new();
    let code = check_skin(name, launcher, &mut out);
    (code, out)
}

fn has_control_bytes(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    text.chars()
        .any(|glyph| glyph.is_control() && glyph != '\n')
}

const HOSTILE: &str = "\\u001b[2J\\u0007\\u009b";

#[test]
fn check_output_has_no_control_bytes_from_the_skin() {
    let launcher = tempfile::tempdir().unwrap();
    let text = format!(
        "name = \"n{HOSTILE}\"\nauthor = \"a{HOSTILE}\"\n\"k{HOSTILE}\" = 1\n\n[text]\ntitle = \"t{HOSTILE}\"\n\n[[layer]]\ntype = \"image\"\nfile = \"f{HOSTILE}.png\"\n"
    );
    write_skin(launcher.path(), "evil", &text);
    let (code, out) = run_check("evil", launcher.path());
    assert_eq!(code, 0);
    assert!(
        !has_control_bytes(&out),
        "{:?}",
        String::from_utf8_lossy(&out)
    );
    let shown = String::from_utf8_lossy(&out);
    assert!(shown.contains("n "), "{shown}");
}

#[test]
fn check_error_line_has_no_control_bytes() {
    let launcher = tempfile::tempdir().unwrap();
    let (code, out) = run_check("missing\u{1b}[2J\u{7}", launcher.path());
    assert_eq!(code, 1);
    assert!(
        !has_control_bytes(&out),
        "{:?}",
        String::from_utf8_lossy(&out)
    );
}

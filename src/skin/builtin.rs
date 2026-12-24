use super::{BUILTIN_SKIN_NAME, Skin, SkinIssue, load_skin_package_bytes, parse_skin};

pub fn list_builtin_skins() -> &'static [(&'static str, &'static [u8])] {
    &[
        (
            BUILTIN_SKIN_NAME,
            include_bytes!("../../skins/synthwave.cclskin"),
        ),
        ("bubblegum", include_bytes!("../../skins/bubblegum.cclskin")),
        (
            "bubblegum-dark",
            include_bytes!("../../skins/bubblegum-dark.cclskin"),
        ),
        ("voyage", include_bytes!("../../skins/voyage.cclskin")),
        ("medieval", include_bytes!("../../skins/medieval.cclskin")),
    ]
}

pub fn label_skin(name: &str) -> &str {
    match name {
        "bubblegum" => "bubblegum light",
        "bubblegum-dark" => "bubblegum dark",
        _ => name,
    }
}

pub fn find_builtin_skin_bytes(name: &str) -> Option<&'static [u8]> {
    list_builtin_skins()
        .iter()
        .find(|(builtin_name, _)| *builtin_name == name)
        .map(|(_, bytes)| *bytes)
}

pub fn is_builtin_skin_name(name: &str) -> bool {
    find_builtin_skin_bytes(name).is_some()
}

pub fn load_builtin_skin(name: &str) -> Option<Result<(Skin, Vec<SkinIssue>), SkinIssue>> {
    find_builtin_skin_bytes(name).map(load_skin_package_bytes)
}

pub fn read_builtin_author(name: &str) -> String {
    let bytes = find_builtin_skin_bytes(name).unwrap_or_default();
    let Ok(text) = std::str::from_utf8(bytes) else {
        return String::new();
    };
    let head = text.split("\n[images]").next().unwrap_or_default();
    parse_skin(head, None).0.author
}

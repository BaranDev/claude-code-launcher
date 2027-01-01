pub struct Section {
    pub name: &'static str,
    pub prefixes: &'static [&'static str],
}

const SECTIONS: [Section; 10] = [
    Section {
        name: "Colors",
        prefixes: &["colors"],
    },
    Section {
        name: "Texts",
        prefixes: &["name", "author", "format", "text"],
    },
    Section {
        name: "Logo",
        prefixes: &["logo", "header"],
    },
    Section {
        name: "Scene layers",
        prefixes: &["scene", "layer"],
    },
    Section {
        name: "Tab status",
        prefixes: &["tab"],
    },
    Section {
        name: "Pop-ups",
        prefixes: &["notifications"],
    },
    Section {
        name: "Glyphs",
        prefixes: &["glyphs"],
    },
    Section {
        name: "Intro and outro",
        prefixes: &["intro", "outro"],
    },
    Section {
        name: "Terminal",
        prefixes: &["terminal"],
    },
    Section {
        name: "Save",
        prefixes: &[],
    },
];

pub const SCENE_SECTION: usize = 3;
pub const POPUP_SECTION: usize = 5;
pub const SAVE_SECTION: usize = 9;

pub fn list_sections() -> &'static [Section] {
    &SECTIONS
}

pub fn is_in_section(section: usize, path: &str) -> bool {
    let prefix = path.split('.').next().unwrap_or_default();
    SECTIONS
        .get(section)
        .is_some_and(|found| found.prefixes.contains(&prefix))
}

//! Skia's Android font manager reads HarmonyOS's fonts too, given its font list as a `fonts.xml`.

use skia_safe::FontMgr;

#[cfg(not(target_env = "ohos"))]
pub fn system_font_mgr() -> FontMgr {
    FontMgr::new()
}

#[cfg(target_env = "ohos")]
pub fn system_font_mgr() -> FontMgr {
    static SHARED: std::sync::OnceLock<ohos::Shared> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| ohos::Shared(ohos::load().unwrap_or_else(FontMgr::new))).0.clone()
}

#[cfg(any(target_env = "ohos", test))]
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod ohos {
    use std::collections::{HashMap, HashSet};
    use std::fmt::Write;

    use serde_json::Value;
    use skia_safe::FontMgr;

    const LIST: &str = "/system/etc/fontconfig.json";
    const FONTS: &str = "/system/fonts/";
    const CACHE: &str = "/data/storage/el2/base/cache";

    const WEIGHTS: [(&str, u32); 9] = [
        ("Thin", 100),
        ("ExtraLight", 200),
        ("Light", 300),
        ("Regular", 400),
        ("Medium", 500),
        ("SemiBold", 600),
        ("Bold", 700),
        ("ExtraBold", 800),
        ("Black", 900),
    ];

    /// Android's font manager locks around its cache; only the handle isn't marked.
    pub struct Shared(pub FontMgr);
    unsafe impl Send for Shared {}
    unsafe impl Sync for Shared {}

    #[cfg(target_env = "ohos")]
    pub fn load() -> Option<FontMgr> {
        let files: HashSet<String> = std::fs::read_dir(FONTS)
            .ok()?
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        let list = std::fs::read(LIST).ok().and_then(|list| serde_json::from_slice(&list).ok());
        with_file(&fonts_xml(&list.unwrap_or(Value::Null), &files), |path| {
            FontMgr::custom_android(FONTS, path)
        })
    }

    #[cfg(target_env = "ohos")]
    fn with_file<T>(contents: &str, read: impl Fn(&str) -> Option<T>) -> Option<T> {
        use std::io::Write;
        use std::os::fd::{AsRawFd, FromRawFd};

        let memory = unsafe { libc::memfd_create(c"canvas-fonts".as_ptr(), libc::MFD_CLOEXEC) };
        if memory >= 0 {
            let mut file = unsafe { std::fs::File::from_raw_fd(memory) };
            let path = format!("/proc/self/fd/{}", file.as_raw_fd());
            if file.write_all(contents.as_bytes()).is_ok() && std::fs::File::open(&path).is_ok() {
                return read(&path);
            }
        }
        let path = format!("{CACHE}/canvas-fonts-{}.xml", std::process::id());
        std::fs::write(&path, contents).ok()?;
        let result = read(&path);
        let _ = std::fs::remove_file(&path);
        result
    }

    struct Files<'a> {
        by_name: HashMap<&'a str, &'a str>,
    }

    impl<'a> Files<'a> {
        fn new(list: &'a Value, present: &'a HashSet<String>) -> Self {
            let mut by_name = HashMap::new();
            for entry in array(&list["font_file_map"]) {
                for (name, file) in entry.as_object().into_iter().flatten() {
                    if let Some(file) = file.as_str().filter(|file| present.contains(*file)) {
                        by_name.entry(name.as_str()).or_insert(file);
                    }
                }
            }
            Self { by_name }
        }

        fn fonts(&self, family: &str, variations: &Value) -> String {
            let mut fonts = String::new();
            for (suffix, style) in [("", "normal"), (" Italic", "italic")] {
                let base = [format!("{family}{suffix}"), format!("{family} Regular{suffix}")];
                let Some(file) = base.iter().find_map(|name| self.by_name.get(name.as_str())) else {
                    continue;
                };
                let axes = weights(file, variations);
                if !axes.is_empty() {
                    for (weight, wght) in axes {
                        let _ = write!(
                            fonts,
                            r#"<font weight="{weight}" style="{style}">{file}<axis tag="wght" stylevalue="{wght}"/></font>"#
                        );
                    }
                    continue;
                }
                let _ = write!(fonts, r#"<font weight="400" style="{style}">{file}</font>"#);
                for (name, weight) in WEIGHTS {
                    if let Some(file) = self.by_name.get(format!("{family} {name}{suffix}").as_str()) {
                        if weight != 400 {
                            let _ = write!(fonts, r#"<font weight="{weight}" style="{style}">{file}</font>"#);
                        }
                    }
                }
            }
            fonts
        }
    }

    fn array(value: &Value) -> &[Value] {
        value.as_array().map(Vec::as_slice).unwrap_or_default()
    }

    fn weights(file: &str, variations: &Value) -> Vec<(u64, u64)> {
        let listed: Vec<_> = array(variations)
            .iter()
            .filter_map(|v| Some((v["weight"].as_u64()?, v["wght"].as_u64()?)))
            .collect();
        if listed.is_empty() && file.contains("wght") {
            return WEIGHTS.iter().map(|(_, weight)| (*weight as u64, *weight as u64)).collect();
        }
        listed
    }

    pub fn fonts_xml(list: &Value, present: &HashSet<String>) -> String {
        let files = Files::new(list, present);
        let mut xml = String::from(r#"<?xml version="1.0"?><familyset version="23">"#);
        let mut aliases = String::new();
        let mut default = None;

        for generic in array(&list["generic"]) {
            let Some(family) = generic["family"].as_str() else {
                continue;
            };
            let fonts = files.fonts(family, &generic["font-variations"]);
            if fonts.is_empty() {
                continue;
            }
            // Android's default family, by its name.
            let name = if default.is_none() { "sans-serif" } else { family };
            default.get_or_insert(family);
            let _ = write!(xml, r#"<family name="{name}">{fonts}</family>"#);
            if name != family {
                let _ = write!(aliases, r#"<alias name="{family}" to="{name}"/>"#);
            }
            for alias in array(&generic["alias"]) {
                for (alias, weight) in alias.as_object().into_iter().flatten() {
                    let _ = match weight.as_u64() {
                        Some(weight @ 1..) if alias != "monospace" => {
                            write!(aliases, r#"<alias name="{alias}" to="{name}" weight="{weight}"/>"#)
                        }
                        _ => write!(aliases, r#"<alias name="{alias}" to="{name}"/>"#),
                    };
                }
            }
        }
        if default.is_none() {
            let sans = present.iter().find(|file| file.as_str() == "HarmonyOS_Sans.ttf");
            if let Some(file) = sans.or_else(|| present.iter().min()) {
                let _ = write!(xml, r#"<family name="sans-serif"><font weight="400" style="normal">{file}</font></family>"#);
            }
        }

        let mut fallbacks = 0;
        for group in array(&list["fallback"]) {
            for entry in array(&group[""]) {
                for (language, family) in entry.as_object().into_iter().flatten() {
                    let Some(family) = family.as_str() else {
                        continue;
                    };
                    let fonts = files.fonts(family, &entry["font-variations"]);
                    if !fonts.is_empty() {
                        fallbacks += 1;
                        let language = language.replace(',', " ");
                        let _ = write!(xml, r#"<family lang="{language}">{fonts}</family>"#);
                    }
                }
            }
        }
        if fallbacks == 0 {
            let mut all: Vec<_> = present.iter().collect();
            all.sort();
            for file in all {
                let _ = write!(xml, r#"<family><font weight="400" style="normal">{file}</font></family>"#);
            }
        }
        xml.push_str(&aliases);
        xml.push_str("</familyset>");
        xml
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn lists_generics_aliases_and_fallbacks() {
            let list = serde_json::json!({
                "generic": [
                    { "family": "Sans", "alias": [{ "Sans-Bold": 700 }], "font-variations": [{ "weight": 400, "wght": 410 }] },
                    { "family": "Noto Serif", "alias": [{ "serif": 0 }] }
                ],
                "fallback": [{ "": [{ "und-Geor,und-Geok": "Noto Sans Georgian" }, { "ja": "Gone" }] }],
                "font_file_map": [
                    { "Sans": "Sans.ttf" },
                    { "Noto Serif Regular": "Serif.ttf" },
                    { "Noto Serif Bold": "Serif-Bold.ttf" },
                    { "Noto Sans Georgian Regular": "Georgian[wght].ttf" },
                    { "Gone": "Gone.ttf" }
                ]
            });
            let present = ["Sans.ttf", "Serif.ttf", "Serif-Bold.ttf", "Georgian[wght].ttf"];
            let xml = fonts_xml(&list, &present.iter().map(|file| file.to_string()).collect());
            assert!(xml.contains(r#"<family name="sans-serif"><font weight="400" style="normal">Sans.ttf<axis tag="wght" stylevalue="410"/></font></family>"#));
            assert!(xml.contains(r#"<alias name="Sans" to="sans-serif"/><alias name="Sans-Bold" to="sans-serif" weight="700"/>"#));
            assert!(xml.contains(r#"<font weight="700" style="normal">Serif-Bold.ttf</font></family>"#));
            assert!(xml.contains(r#"<alias name="serif" to="Noto Serif"/>"#));
            assert!(xml.contains(r#"<family lang="und-Geor und-Geok">"#) && xml.contains(r#"stylevalue="900""#));
            assert!(!xml.contains("Gone"));
        }

        #[test]
        fn every_file_without_a_list() {
            let present = ["HarmonyOS_Sans.ttf", "A.ttf"].iter().map(|file| file.to_string()).collect();
            let xml = fonts_xml(&Value::Null, &present);
            assert!(xml.contains(r#"<family name="sans-serif"><font weight="400" style="normal">HarmonyOS_Sans.ttf"#));
            assert!(xml.contains("A.ttf"));
        }
    }
}

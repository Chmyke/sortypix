//! ROLE: The interface's language. Texts are written in English in the code, which is also
//! their key: `t("Undo")`; each other language has one table from the English text to its own
//! (`fr.rs`). A text missing from a table shows in English.
//! OWNER: The interface sets the language once at start and when the person changes it; every
//! crate that shows text (interface, engine messages) reads it through `t`, `tf` and `tn`.
//! INVARIANTS: every key used in the code is in every table, with the same `{placeholders}`
//! (checked by `tests/coverage.rs`, run by `check.ps1`).
use std::{
    collections::HashMap,
    sync::{
        OnceLock,
        atomic::{AtomicU8, Ordering},
    },
};

mod fr;
mod fr_ai;
mod fr_tags;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Fr];
    /// Code saved in the settings.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Fr => "fr",
        }
    }
    /// The language's own name, as shown in the language menu.
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Fr => "Français",
        }
    }
    /// A code or locale name ("fr", "fr-FR", "fr_CA.UTF-8", "french"); `None` when unknown.
    pub fn from_code(code: &str) -> Option<Lang> {
        let code = code.trim().to_ascii_lowercase();
        let primary = code.split(['-', '_', '.']).next().unwrap_or("");
        match primary {
            "en" | "english" => Some(Lang::En),
            "fr" | "french" | "francais" | "français" => Some(Lang::Fr),
            _ => None,
        }
    }
}

/// The language to start in when the person never chose one: the installer's, then the
/// system's, else English.
pub fn detect() -> Lang {
    system::remembered()
        .or_else(system::language)
        .unwrap_or(Lang::En)
}

/// Keeps the person's choice where the installer writes its own, so the Explorer menu follows.
pub fn remember(lang: Lang) {
    system::remember(lang);
}

#[cfg(windows)]
mod system {
    use super::Lang;
    use windows::{
        Win32::{
            Globalization::GetUserDefaultUILanguage,
            System::Registry::{
                HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
            },
        },
        core::w,
    };
    /// The language the installer (or the person in Sortypix) chose.
    pub fn remembered() -> Option<Lang> {
        let mut buffer = [0u16; 32];
        let mut size = (buffer.len() * 2) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Sortypix"),
                w!("Language"),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if status.is_err() {
            return None;
        }
        let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Lang::from_code(&String::from_utf16_lossy(&buffer[..length]))
    }
    pub fn language() -> Option<Lang> {
        // Primary language of the display language: LANG_ENGLISH 0x09, LANG_FRENCH 0x0c.
        match unsafe { GetUserDefaultUILanguage() } & 0x3ff {
            0x09 => Some(Lang::En),
            0x0c => Some(Lang::Fr),
            _ => None,
        }
    }
    pub fn remember(lang: Lang) {
        let value: Vec<u16> = lang.code().encode_utf16().chain(Some(0)).collect();
        let _ = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Sortypix"),
                w!("Language"),
                REG_SZ.0,
                Some(value.as_ptr().cast()),
                (value.len() * 2) as u32,
            )
        };
    }
}

#[cfg(not(windows))]
mod system {
    use super::Lang;
    pub fn remembered() -> Option<Lang> {
        None
    }
    /// The POSIX locale: LC_ALL, then LC_MESSAGES, then LANG.
    pub fn language() -> Option<Lang> {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .and_then(|value| Lang::from_code(&value))
    }
    pub fn remember(_: Lang) {}
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::Fr,
        _ => Lang::En,
    }
}

/// The table of a language other than English: English text to translation.
pub fn table(lang: Lang) -> Option<&'static HashMap<&'static str, &'static str>> {
    static FR: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    match lang {
        Lang::En => None,
        Lang::Fr => Some(FR.get_or_init(|| {
            fr::TEXTS
                .iter()
                .chain(fr_ai::TEXTS.iter())
                .chain(fr_tags::TAGS.iter())
                .copied()
                .collect()
        })),
    }
}

/// The texts of a language's table (not the tag names), for the coverage check.
pub fn texts(lang: Lang) -> Vec<(&'static str, &'static str)> {
    match lang {
        Lang::En => Vec::new(),
        Lang::Fr => fr::TEXTS.iter().chain(fr_ai::TEXTS).copied().collect(),
    }
}

/// The tag names of a language's table, for the coverage check of Sortypix AI's vocabulary.
pub fn tags(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang {
        Lang::En => &[],
        Lang::Fr => fr_tags::TAGS,
    }
}

/// A tag name of Sortypix AI in the current language.
pub fn tag(english: &'static str) -> &'static str {
    t(english)
}

/// `english` in the current language.
pub fn t(english: &'static str) -> &'static str {
    in_lang(current(), english)
}

/// `english` in `lang`.
pub fn in_lang(lang: Lang, english: &'static str) -> &'static str {
    table(lang)
        .and_then(|table| table.get(english).copied())
        .unwrap_or(english)
}

/// `template` translated, its `{name}` placeholders replaced by their values.
pub fn tf(template: &'static str, values: &[(&str, &dyn std::fmt::Display)]) -> String {
    fill(t(template), values)
}

/// One of two forms by `count`, `{n}` replaced by it: English takes `one` for 1 only,
/// French for 0 and 1.
pub fn tn(count: usize, one: &'static str, other: &'static str) -> String {
    let singular = match current() {
        Lang::En => count == 1,
        Lang::Fr => count < 2,
    };
    fill(t(if singular { one } else { other }), &[("n", &count)])
}

fn fill(text: &str, values: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = text.to_owned();
    for (name, value) in values {
        out = out.replace(&format!("{{{name}}}"), &value.to_string());
    }
    out
}

/// The `{placeholders}` of a text, sorted.
pub fn placeholders(text: &str) -> Vec<&str> {
    let mut found: Vec<&str> = text
        .split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}').map(|(name, _)| name))
        .filter(|name| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        .collect();
    found.sort_unstable();
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texts_follow_the_language_and_fall_back_to_english() {
        set(Lang::Fr);
        assert_eq!(t("Undo"), "Annuler");
        assert_eq!(t("A text no table has"), "A text no table has");
        assert_eq!(tn(0, "{n} photo", "{n} photos"), "0 photo");
        assert_eq!(tn(2, "{n} photo", "{n} photos"), "2 photos");
        set(Lang::En);
        assert_eq!(t("Undo"), "Undo");
        assert_eq!(tn(0, "{n} photo", "{n} photos"), "0 photos");
        assert_eq!(tn(1, "{n} photo", "{n} photos"), "1 photo");
        assert_eq!(tf("{a} and {b}", &[("a", &1), ("b", &"two")]), "1 and two");
    }
    #[test]
    fn locale_names_are_understood() {
        assert_eq!(Lang::from_code("fr-FR"), Some(Lang::Fr));
        assert_eq!(Lang::from_code("fr_CA.UTF-8"), Some(Lang::Fr));
        assert_eq!(Lang::from_code("french"), Some(Lang::Fr));
        assert_eq!(Lang::from_code("en-US"), Some(Lang::En));
        assert_eq!(Lang::from_code("de-DE"), None);
        assert_eq!(
            placeholders("{n} new · {removed} gone {}"),
            ["n", "removed"]
        );
    }
}

//! Every text the code shows is translated: each key of `t`, `tf`, `tn` and `in_lang` is in every
//! table with the same placeholders and a bounded length, no table keeps an unused text, and
//! no visible text is written outside these functions.
use sortypix_i18n::{Lang, placeholders, table};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The sources are read where the tests were built; tests cross-compiled and run on another
/// machine (the Linux probe on the Pi) have none, and the check ran on the build machine.
fn sources_here() -> bool {
    let here = crates().join("sortypix-ui/src").is_dir();
    if !here {
        eprintln!("sources absent on this machine: checked where the tests were built");
    }
    here
}

/// Rust sources of the crates that show text, without their tests and probes.
fn sources() -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    for dir in [
        "sortypix-ui/src",
        "sortypix-app/src",
        "sortypix-ai/src",
        "sortypix-core/src",
        "sortypix-shell/src",
    ] {
        collect(&crates().join(dir), &mut files);
    }
    files
        .into_iter()
        .filter(|path| {
            let name = path.to_string_lossy().replace('\\', "/");
            !["diagnostic.rs", "benchmark.rs", "session_probe.rs"]
                .iter()
                .any(|probe| name.ends_with(probe))
        })
        .map(|path| {
            let text = fs::read_to_string(&path).unwrap();
            // Unit tests check English texts; they are not shown.
            let code = match text.find("#[cfg(test)]") {
                Some(at) => text[..at].to_owned(),
                None => text,
            };
            (path, code)
        })
        .collect()
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The string literal starting at `at` (on its opening quote), unescaped, and where it ends.
fn literal(code: &str, at: usize) -> Option<(String, usize)> {
    let bytes = code.as_bytes();
    if bytes.get(at) != Some(&b'"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = code[at + 1..].char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, at + 1 + i + 1)),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                '\'' => out.push('\''),
                '\n' => {
                    // A line continuation skips the next line's indentation.
                    let rest = &code[at + 1 + i + 2..];
                    let skip = rest.len() - rest.trim_start().len();
                    for _ in 0..rest[..skip].chars().count() {
                        chars.next();
                    }
                }
                other => panic!("unexpected escape \\{other}"),
            },
            c => out.push(c),
        }
    }
    None
}

fn skip_space(code: &str, mut at: usize) -> usize {
    while code[at..].starts_with(char::is_whitespace) {
        at += code[at..].chars().next().unwrap().len_utf8();
    }
    at
}

/// Keys used in the code: (file, key).
fn keys() -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for (path, code) in sources() {
        for name in ["t(", "tf(", "tn(", "in_lang("] {
            let mut from = 0;
            while let Some(i) = code[from..].find(name) {
                let at = from + i;
                from = at + name.len();
                let before = code[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let mut cursor = skip_space(&code, at + name.len());
                // tn(count, one, other) and in_lang(lang, text): skip the first argument.
                if name == "tn(" || name == "in_lang(" {
                    let mut depth = 0;
                    loop {
                        match code[cursor..].chars().next() {
                            Some('(') => depth += 1,
                            Some(')') => depth -= 1,
                            Some(',') if depth == 0 => break,
                            None => break,
                            _ => {}
                        }
                        cursor += code[cursor..].chars().next().unwrap().len_utf8();
                    }
                    cursor = skip_space(&code, cursor + 1);
                }
                let Some((key, end)) = literal(&code, cursor) else {
                    continue;
                };
                found.push((path.clone(), key));
                if name == "tn(" {
                    let next = skip_space(&code, end);
                    if code[next..].starts_with(',') {
                        let other = skip_space(&code, next + 1);
                        if let Some((key, _)) = literal(&code, other) {
                            found.push((path.clone(), key));
                        }
                    }
                }
            }
        }
    }
    found
}

#[test]
fn every_text_is_translated_with_the_same_placeholders_and_a_bounded_length() {
    if !sources_here() {
        return;
    }
    let mut problems = Vec::new();
    for lang in Lang::ALL {
        let Some(table) = table(lang) else { continue };
        for (path, key) in keys() {
            let file = path.file_name().unwrap().to_string_lossy();
            match table.get(key.as_str()) {
                None => problems.push(format!("{file}: no {lang:?} text for {key:?}")),
                Some(text) => {
                    if placeholders(text) != placeholders(&key) {
                        problems.push(format!("{file}: placeholders differ in {key:?} / {text:?}"));
                    }
                    // English is the length reference: short labels stay short.
                    let (en, tr) = (key.chars().count(), text.chars().count());
                    if en <= 40 && tr > en + (en * 6 / 10).max(8) {
                        problems.push(format!(
                            "{file}: {lang:?} text too long for {key:?}: {text:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn tables_hold_no_unused_text() {
    if !sources_here() {
        return;
    }
    let used: BTreeSet<String> = keys().into_iter().map(|(_, key)| key).collect();
    let fr = sortypix_i18n::texts(Lang::Fr);
    let unused: Vec<_> = fr.iter().filter(|(key, _)| !used.contains(*key)).collect();
    let mut seen = BTreeSet::new();
    let twice: Vec<_> = fr.iter().filter(|(key, _)| !seen.insert(*key)).collect();
    assert!(twice.is_empty(), "texts in the tables twice: {twice:#?}");
    assert!(unused.is_empty(), "unused French texts: {unused:#?}");
}

/// Calls that put text on screen: their text must come from the tables.
const SHOWN: [&str; 14] = [
    ".on_hover_text(\"",
    ".on_disabled_hover_text(\"",
    "label(\"",
    "heading(\"",
    "button(\"",
    "weak(\"",
    "strong(\"",
    "RichText::new(\"",
    "Button::new(\"",
    "checkbox(",
    "colored_label(",
    "text(\"",
    "Err(\"",
    "Err(format!(\"",
];

#[test]
fn no_visible_text_is_written_outside_the_tables() {
    if !sources_here() {
        return;
    }
    let mut problems = Vec::new();
    for (path, code) in sources() {
        let name = path.to_string_lossy().replace('\\', "/");
        // The AI engine's errors are logged, never shown (the interface says "analysis failed").
        if name.contains("sortypix-ai/") || name.contains("sortypix-core/") {
            continue;
        }
        for (number, line) in code.lines().enumerate() {
            if line.contains("i18n-ok") || line.trim_start().starts_with("//") {
                continue;
            }
            for call in SHOWN {
                let Some(at) = line.find(call) else { continue };
                let rest = &line[at + call.len()..];
                // The first literal after the call, if it is written there.
                let (literal, wrapped) = if call.ends_with('"') {
                    (Some(rest), false)
                } else {
                    match rest.find('"') {
                        Some(q) => (
                            Some(&rest[q + 1..]),
                            ["t(", "tf(", "tn("]
                                .iter()
                                .any(|f| rest[..q].trim_end().ends_with(f))
                                || rest[..q].contains("tn("),
                        ),
                        None => (None, false),
                    }
                };
                let Some(literal) = literal else { continue };
                let text: String = literal.chars().take_while(|&c| c != '"').collect();
                if text.chars().filter(|c| c.is_alphabetic()).count() >= 2 && !wrapped {
                    let file = path.file_name().unwrap().to_string_lossy();
                    problems.push(format!("{file}:{}: {}", number + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "texts shown without t():\n{}",
        problems.join("\n")
    );
}

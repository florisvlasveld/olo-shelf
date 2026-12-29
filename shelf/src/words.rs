//! The Shelf's words in the person's language, the one Olo is set to
//! (`olo_kit::words::current`). The words it shares with Olo's own
//! programs (Open, Quit, New Window, Empty Trash) are in Olo's catalogs,
//! and the kit finds those. Its own words (Keep on Shelf, Magnification)
//! are in catalogs of its own, `words/CODE.txt` in this crate, in the
//! format of Olo's: a program beside Olo can't add to Olo's catalogs.
//! They are built into the program. Olo reads its catalogs from files so
//! that a changed word doesn't build 47 crates again; here it builds
//! only the Shelf.
//!
//! Every word a person reads is handed over as [`of`] with the English
//! as a literal, where it is shown. The test below finds them so in the
//! code and checks each is in every language.

use std::{collections::HashMap, sync::OnceLock};

use olo_kit::SharedString;

/// The Shelf's catalogs, by the language's tag.
const CATALOGS: [(&str, &str); 12] = [
    ("de", include_str!("../words/de.txt")),
    ("es", include_str!("../words/es.txt")),
    ("fr", include_str!("../words/fr.txt")),
    ("hi", include_str!("../words/hi.txt")),
    ("it", include_str!("../words/it.txt")),
    ("ja", include_str!("../words/ja.txt")),
    ("ko", include_str!("../words/ko.txt")),
    ("nl", include_str!("../words/nl.txt")),
    ("pt-BR", include_str!("../words/pt-BR.txt")),
    ("ru", include_str!("../words/ru.txt")),
    ("zh-Hans", include_str!("../words/zh-Hans.txt")),
    ("zh-Hant", include_str!("../words/zh-Hant.txt")),
];

/// `english` as the Shelf shows it, in the language Olo is set to: from
/// the Shelf's catalog, else from Olo's (the kit's `words::of`), else as
/// it is. In English nothing is looked up.
pub fn of(english: &'static str) -> SharedString {
    let language = olo_kit::words::current();
    if language.code != "en"
        && let Some(said) = own(language.code).and_then(|words| words.get(english))
    {
        // (Not a literal: the kit shows it as it is, and doesn't look it
        // up again in Olo's catalog.)
        return SharedString::new(*said);
    }
    olo_kit::words::of(english)
}

/// A word of Olo's own, in English, for what says it in the person's
/// language by itself: an alert's buttons. Handed over in that language, it
/// is looked up once more: the French for Install is “Installer”, which is
/// Olo's English for its installer.
pub fn olos(english: &'static str) -> &'static str {
    english
}

/// The Shelf's words in the language with this tag, read the first time
/// a language other than English is wanted.
fn own(code: &str) -> Option<&'static HashMap<&'static str, &'static str>> {
    static READ: OnceLock<HashMap<&'static str, HashMap<&'static str, &'static str>>> = OnceLock::new();
    READ.get_or_init(|| CATALOGS.iter().map(|(code, text)| (*code, read(text))).collect()).get(code)
}

/// A catalog's English and translations: blocks apart by an empty line,
/// the English and then the translation, `#` beginning a comment.
fn read(text: &'static str) -> HashMap<&'static str, &'static str> {
    let mut words = HashMap::new();
    let mut block: Vec<&'static str> = Vec::new();
    for line in text.lines().chain([""]) {
        if line.trim().is_empty() {
            if let [english, said, ..] = block[..] {
                words.insert(english, said);
            }
            block.clear();
        } else if !line.starts_with('#') {
            block.push(line);
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, path::Path};

    use super::*;

    /// Every word the Shelf shows is in each of Olo's languages: in the
    /// Shelf's catalog or, for a word it shares with Olo's own programs,
    /// in the catalog of the Olo release it is built against. A word
    /// added without its translations, or one that Olo's catalogs drop,
    /// would stay English in every other language. Each catalog holds
    /// only words the Shelf still shows.
    #[test]
    fn every_word_is_in_every_language() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut shown, mut olos) = (HashSet::new(), HashSet::new());
        for file in std::fs::read_dir(dir.join("src")).unwrap() {
            let code = std::fs::read_to_string(file.unwrap().path()).unwrap();
            for (call, words) in [("words::of(\"", &mut shown), ("words::olos(\"", &mut olos)] {
                let mut rest = code.as_str();
                while let Some(at) = rest.find(call) {
                    rest = &rest[at + call.len()..];
                    let end = rest.find("\")").expect("a word's literal ends");
                    words.insert(rest[..end].to_owned());
                    rest = &rest[end..];
                }
            }
        }
        // (Why an update failed, in the words of the crate that knows.)
        shown.extend(olo_app_update::WORDS.map(str::to_owned));
        assert!(shown.contains("Keep on Shelf") && shown.contains("Quit") && olos.contains("Cancel"), "the words weren't found in the code: {shown:?} {olos:?}");
        for language in olo_kit::words::LANGUAGES.iter().filter(|l| l.code != "en") {
            let own = own(language.code).unwrap_or_else(|| panic!("the Shelf has no catalog for {}", language.code));
            // (Olo's catalog as the release it's built against has it, in
            // the checkout the crate is built in.)
            let olo = std::fs::read_to_string(dir.join("../../data/words").join(format!("{}.txt", language.code))).map(|t| read(t.leak())).unwrap_or_default();
            let named: Vec<&str> = own.iter().filter(|(english, said)| english.contains("Shelf") && !said.contains("Shelf")).map(|(english, _)| *english).collect();
            assert!(named.is_empty(), "{}: the app is called Shelf in every language, not so in {named:?}", language.code);
            let mut missing: Vec<&str> = shown.iter().map(String::as_str).filter(|w| !own.contains_key(w) && olo.get(w).is_none_or(|s| s.is_empty())).collect();
            missing.extend(olos.iter().map(String::as_str).filter(|w| olo.get(w).is_none_or(|s| s.is_empty())));
            missing.sort();
            assert!(missing.is_empty(), "{}: no translation of {missing:?}", language.code);
            let mut unshown: Vec<&str> = own.keys().copied().filter(|w| !shown.contains(*w)).collect();
            unshown.sort();
            assert!(unshown.is_empty(), "{}: words the Shelf no longer shows: {unshown:?}", language.code);
        }
    }
}

//! Per-language settings used by the operations, so that no operation tests for a language code.

/// Behaviour of one language that its packs and rule data do not already carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageSettings {
    /// Language code (for example `"gem-pro"`).
    pub code: &'static str,
    /// Pairings listed as `variants` when an entry is written without a chosen pairing.
    pub write_variants: &'static [&'static str],
    /// Rune key prefix shared by all of the language's scripts, instead of the orthography id.
    pub rune_key_family: Option<&'static str>,
    /// Headwords take their final rune from the inflection class (Old Norse `r` or `ʀ`).
    pub class_rune_endings: bool,
    /// Entries may have a class but no stored forms, so their forms are matched on demand.
    pub forms_on_demand: bool,
    /// `read` works without a pack and notes that no words are installed.
    pub reads_without_words: bool,
    /// Prosody has verse rules for the language, so verse words are looked up in the lexicon.
    pub verse_rules: bool,
    /// The name builder supports the language.
    pub names: bool,
    /// Letters that were written for each other. A query with the first one is also tried with the
    /// second (Old English manuscripts use `ð` and `þ` for the same sounds, packs have `þ`).
    pub letter_variants: &'static [(char, char)],
}

const PLAIN: LanguageSettings = LanguageSettings {
    code: "",
    write_variants: &[],
    rune_key_family: None,
    class_rune_endings: false,
    forms_on_demand: false,
    reads_without_words: false,
    verse_rules: false,
    names: false,
    letter_variants: &[],
};

/// Settings of every language that differs from the plain defaults.
const LANGUAGES: &[LanguageSettings] = &[
    LanguageSettings {
        code: "gem-pro",
        verse_rules: true,
        names: true,
        ..PLAIN
    },
    LanguageSettings {
        code: "non",
        write_variants: &[
            "non.younger-futhark.long-branch",
            "non.younger-futhark.short-twig",
            "non.younger-futhark.staveless",
        ],
        rune_key_family: Some("younger-futhark"),
        class_rune_endings: true,
        forms_on_demand: true,
        reads_without_words: true,
        ..PLAIN
    },
    LanguageSettings {
        code: "ang",
        forms_on_demand: true,
        reads_without_words: true,
        letter_variants: &[('ð', 'þ'), ('Ð', 'Þ'), ('ƿ', 'w'), ('Ƿ', 'W')],
        ..PLAIN
    },
];

/// Returns the settings for `code`, or plain defaults for a language without its own row.
pub fn language_settings(code: &str) -> &'static LanguageSettings {
    LANGUAGES.iter().find(|l| l.code == code).unwrap_or(&PLAIN)
}

/// Returns `text` with the letters of the packs, when that differs from what was typed.
pub fn with_pack_letters(code: &str, text: &str) -> Option<String> {
    let variants = language_settings(code).letter_variants;
    if !text.contains(|c| variants.iter().any(|&(from, _)| from == c)) {
        return None;
    }
    let to_pack = |c| variants.iter().find(|v| v.0 == c).map_or(c, |v| v.1);
    Some(text.chars().map(to_pack).collect())
}

#[cfg(test)]
mod tests {
    use super::{language_settings, with_pack_letters};

    #[test]
    fn eth_counts_as_thorn_in_old_english_only() {
        assert_eq!(with_pack_letters("ang", "ðing").as_deref(), Some("þing"));
        assert_eq!(with_pack_letters("ang", "þing"), None);
        assert_eq!(with_pack_letters("non", "við"), None);
    }

    #[test]
    fn unknown_languages_get_plain_settings() {
        let plain = language_settings("xx");
        assert!(plain.write_variants.is_empty() && !plain.forms_on_demand && !plain.names);
        assert!(language_settings("gem-pro").names);
        assert!(language_settings("non").forms_on_demand);
    }
}

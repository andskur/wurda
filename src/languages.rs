//! Per-language settings used by the operations. A new language gets a row here instead of a test for
//! its code. A few older checks for Old Norse pairings and inscriptions are still in the operations.

/// Behaviour of one language that its packs and rule data do not already carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageSettings {
    /// Language code (for example `"gem-pro"`).
    pub code: &'static str,
    /// Pairing used when none is chosen, instead of the first one in the rule pack.
    pub default_pairing: Option<&'static str>,
    /// Pairings listed as `variants` when an entry is written without a chosen pairing.
    pub write_variants: &'static [&'static str],
    /// `entry` lists the `write_variants` of the headword too.
    pub entry_variants: bool,
    /// Script whose letters are accepted wherever a word can be typed.
    pub input_script: Option<&'static str>,
    /// Latin letter pairs that can be typed for one letter, for example `th` for `þ`.
    pub typed_letters: &'static [(&'static str, &'static str)],
    /// Rune key prefix shared by all of the language's scripts, instead of the orthography id.
    pub rune_key_family: Option<&'static str>,
    /// Headwords take their final rune from the inflection class (Old Norse `r` or `ʀ`).
    pub class_rune_endings: bool,
    /// Inscriptions of a word are counted by period (Viking Age, medieval).
    pub period_counts: bool,
    /// Entries may have a class but no stored forms, so their forms are matched on demand.
    pub forms_on_demand: bool,
    /// `read` works without a pack and notes that no words are installed.
    pub reads_without_words: bool,
    /// Prosody has verse rules for the language, so verse words are looked up in the lexicon.
    pub verse_rules: bool,
    /// In verse, the lexicon tells which words begin with an unstressed prefix (Old English
    /// `for-bærnan`), so that the stave is read from the syllable after it.
    pub verse_prefixes: bool,
    /// The name builder supports the language.
    pub names: bool,
    /// Letters that were written for each other. A query with the first one is also tried with the
    /// second (Old English manuscripts use `ð` and `þ` for the same sounds, packs have `þ`).
    pub letter_variants: &'static [(char, char)],
    /// `entry` lists the search spellings of the pack as other spellings of the word. Off where the
    /// packs also keep abbreviations and inflected forms there (Gothic `gþ` for `guþ`).
    pub other_spellings: bool,
    /// Alliteration, rhyme and metre say that they do not support the language.
    pub no_prosody: bool,
}

const PLAIN: LanguageSettings = LanguageSettings {
    code: "",
    default_pairing: None,
    write_variants: &[],
    entry_variants: false,
    input_script: None,
    typed_letters: &[],
    rune_key_family: None,
    class_rune_endings: false,
    period_counts: false,
    forms_on_demand: false,
    reads_without_words: false,
    verse_rules: false,
    verse_prefixes: false,
    names: false,
    letter_variants: &[],
    other_spellings: false,
    no_prosody: false,
};

/// Settings of every language that differs from the plain defaults.
const LANGUAGES: &[LanguageSettings] = &[
    LanguageSettings {
        code: "gem-pro",
        default_pairing: Some("gem-pro.elder-futhark"),
        verse_rules: true,
        names: true,
        ..PLAIN
    },
    LanguageSettings {
        code: "non",
        default_pairing: Some("non.younger-futhark.long-branch"),
        write_variants: &[
            "non.younger-futhark.long-branch",
            "non.younger-futhark.short-twig",
            "non.younger-futhark.staveless",
            "non.medieval-runes",
        ],
        rune_key_family: Some("younger-futhark"),
        class_rune_endings: true,
        period_counts: true,
        forms_on_demand: true,
        reads_without_words: true,
        ..PLAIN
    },
    LanguageSettings {
        code: "ang",
        default_pairing: Some("ang.futhorc"),
        forms_on_demand: true,
        reads_without_words: true,
        typed_letters: &[("th", "þ")],
        verse_rules: true,
        verse_prefixes: true,
        letter_variants: &[('ð', 'þ'), ('Ð', 'Þ'), ('ƿ', 'w'), ('Ƿ', 'W')],
        other_spellings: true,
        ..PLAIN
    },
    LanguageSettings {
        code: "ofs",
        default_pairing: Some("ofs.anglo-frisian-futhorc"),
        reads_without_words: true,
        no_prosody: true,
        other_spellings: true,
        ..PLAIN
    },
    LanguageSettings {
        code: "got",
        default_pairing: Some("got.gothic"),
        write_variants: &["got.gothic", "got.elder-futhark"],
        entry_variants: true,
        input_script: Some("gothic"),
        typed_letters: &[("th", "þ"), ("hw", "ƕ"), ("hv", "ƕ")],
        reads_without_words: true,
        no_prosody: true,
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

/// Settings of every language that accepts the letters of its own script as input.
pub(crate) fn languages_with_input_script()
-> impl Iterator<Item = (&'static LanguageSettings, &'static str)> {
    LANGUAGES
        .iter()
        .filter_map(|l| l.input_script.map(|script| (l, script)))
}

#[cfg(test)]
mod tests {
    use super::{LANGUAGES, language_settings, with_pack_letters};

    #[test]
    fn only_old_english_and_old_frisian_show_other_spellings() {
        for language in LANGUAGES {
            assert_eq!(
                language.other_spellings,
                matches!(language.code, "ang" | "ofs")
            );
        }
    }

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

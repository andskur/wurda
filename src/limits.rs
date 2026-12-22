//! Input limits and pre-engine validation helpers.

use crate::errors::WurdaError;

/// Default language tag used when requests omit an explicit language.
pub const DEFAULT_LANGUAGE: &str = "gem-pro";
/// Default pairing identifier used when requests omit an explicit pairing.
pub const DEFAULT_PAIRING: &str = "gem-pro.elder-futhark";
/// Default script identifier used when transliteration omits an explicit script.
pub const DEFAULT_SCRIPT: &str = "elder-futhark";

/// Maximum search query length in Unicode scalar values.
pub const MAX_SEARCH_QUERY_CHARS: usize = 64;
/// Default maximum search hits returned when `limit == 0`.
pub const DEFAULT_SEARCH_LIMIT: u16 = 20;
/// Hard maximum search hits allowed per request.
pub const MAX_SEARCH_LIMIT: u16 = 100;
/// Maximum entry ID or lemma lookup string length in scalar values.
pub const MAX_ID_OR_LEMMA_CHARS: usize = 128;
/// Maximum input text length for `write` in scalar values.
pub const MAX_WRITE_CHARS: usize = 256;
/// Maximum word count for `write`.
pub const MAX_WRITE_WORDS: usize = 32;
/// Hard maximum alternative spellings returned by `write`.
pub const MAX_ALTERNATIVES: u8 = 16;
/// Maximum word count for `read`.
pub const MAX_READ_WORDS: usize = 16;
/// Maximum runes per word for `read`.
pub const MAX_RUNES_PER_WORD: usize = 64;
/// Maximum total input length for `read` in scalar values.
pub const MAX_READ_CHARS: usize = MAX_READ_WORDS * (MAX_RUNES_PER_WORD + 4);
/// Default reading candidates per word when `max_candidates == 0`.
pub const DEFAULT_READ_CANDIDATES: u8 = 20;
/// Hard maximum reading candidates per word.
pub const MAX_READ_CANDIDATES: u8 = 50;
/// Maximum inflected form length for `analyse` in scalar values.
pub const MAX_ANALYSE_CHARS: usize = 48;
/// Maximum input length for `transliterate` in scalar values.
pub const MAX_TRANSLIT_CHARS: usize = MAX_READ_CHARS;
/// Maximum query word length for `alliterate` and `rhyme` in scalar values.
pub const MAX_PROSODY_QUERY_CHARS: usize = 64;
/// Default maximum prosody hits returned when `limit == 0`.
pub const DEFAULT_PROSODY_LIMIT: u16 = 50;
/// Hard maximum prosody hits allowed per request.
pub const MAX_PROSODY_LIMIT: u16 = 1000;
/// Maximum total characters accepted by `Core::metre`.
pub const MAX_VERSE_CHARS: usize = wurda_prosody::MAX_VERSE_CHARS;
/// Maximum total words accepted by `Core::metre`.
pub const MAX_VERSE_WORDS: usize = wurda_prosody::MAX_VERSE_WORDS;
/// Maximum lines accepted by `Core::metre`.
pub const MAX_VERSE_LINES: usize = wurda_prosody::MAX_VERSE_LINES;

/// Returns `true` when `s` matches `<lang>/<slug>-<n>`.
#[doc(hidden)]
pub fn is_entry_id(s: &str) -> bool {
    let Some((lang, rest)) = s.split_once('/') else {
        return false;
    };
    if rest.contains('/') || !is_slug_token(lang) {
        return false;
    }
    let Some((slug, num)) = rest.rsplit_once('-') else {
        return false;
    };
    is_slug_token(slug)
        && !num.is_empty()
        && !num.starts_with('0')
        && num.bytes().all(|b| b.is_ascii_digit())
        && num.parse::<u32>().is_ok()
}

fn is_slug_token(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Ensures `value` is non-empty after trimming whitespace, returning the trimmed slice.
pub(crate) fn require_non_empty<'a>(field: &str, value: &'a str) -> Result<&'a str, WurdaError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(WurdaError::invalid_input(
            Some(field),
            format!("field '{field}' must not be empty"),
        ));
    }
    Ok(trimmed)
}

/// Rejects strings exceeding `limit` Unicode scalar values.
pub(crate) fn check_max_chars(field: &str, value: &str, limit: usize) -> Result<(), WurdaError> {
    if value.chars().count() > limit {
        return Err(WurdaError::input_too_long(field, limit));
    }
    Ok(())
}

/// Enforces `write` text character and word limits.
pub(crate) fn check_write_text_limits(text: &str) -> Result<(), WurdaError> {
    check_max_chars("text_or_id", text, MAX_WRITE_CHARS)?;
    if text.split_whitespace().count() > MAX_WRITE_WORDS {
        return Err(WurdaError::input_too_long("words", MAX_WRITE_WORDS));
    }
    Ok(())
}

/// Enforces `read` character, word, per-word rune, and candidate limits.
pub(crate) fn check_read_limits(
    runes: &str,
    max_candidates: u8,
    extra_separators: &[char],
) -> Result<u8, WurdaError> {
    if max_candidates > MAX_READ_CANDIDATES {
        return Err(WurdaError::input_too_long(
            "max_candidates",
            usize::from(MAX_READ_CANDIDATES),
        ));
    }
    check_max_chars("runes", runes, MAX_READ_CHARS)?;

    let is_sep =
        |c: char| matches!(c, ' ' | '᛫' | '᛬' | '᛭' | ':' | '·') || extra_separators.contains(&c);
    let mut words = 0usize;
    for word in runes.split(is_sep).filter(|w| !w.is_empty()) {
        words += 1;
        if words > MAX_READ_WORDS {
            return Err(WurdaError::input_too_long("words", MAX_READ_WORDS));
        }
        if word.chars().count() > MAX_RUNES_PER_WORD {
            return Err(WurdaError::input_too_long("word", MAX_RUNES_PER_WORD));
        }
    }
    if words == 0 {
        return Err(WurdaError::invalid_input(
            Some("runes"),
            "field 'runes' must contain at least one rune",
        ));
    }
    Ok(if max_candidates == 0 {
        DEFAULT_READ_CANDIDATES
    } else {
        max_candidates
    })
}

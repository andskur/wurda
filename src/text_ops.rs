//! Typed input in a language's own letters, and the verses of a text that attest forms.

use std::borrow::Cow;

use wurda_lexicon::{EntryView, Pack, fold_term, text_form_key};

use crate::core::CoreInner;
use crate::labels::{Label, LabelKind};
use crate::languages::{language_settings, languages_with_input_script};
use crate::types::{TextFit, TextOccurrence, TextSource};

/// Rewrites a query in the letters of the language's own script into the Latin spelling of the
/// packs. Any other text is returned as it is.
pub(crate) fn latin_query<'a>(
    inner: &CoreInner,
    language: Option<&str>,
    text: &'a str,
) -> Cow<'a, str> {
    let cleaned = crate::bindrunes::strip_zwj(text);
    for (settings, script_id) in languages_with_input_script() {
        if language.is_some_and(|l| l != settings.code) {
            continue;
        }
        let has_letter = inner
            .alphabet
            .scripts()
            .iter()
            .filter(|s| s.id == script_id)
            .flat_map(|s| &s.letters)
            .any(|l| {
                l.char
                    .as_ref()
                    .and_then(|c| c.chars().next())
                    .is_some_and(|c| cleaned.contains(c))
            });
        if has_letter && let Ok(latin) = inner.alphabet.transliterate(script_id, &cleaned) {
            return Cow::Owned(latin);
        }
    }
    cleaned
}

/// Replaces typed letter pairs such as `th` by the one letter they stand for. The spelling of a
/// dictionary word decides first, so that Gothic *athaban* keeps its `t` and `h`.
pub(crate) fn expand_typed_letters<'a>(
    inner: &CoreInner,
    language: &str,
    text: &'a str,
) -> Cow<'a, str> {
    let pairs = language_settings(language).typed_letters;
    let typed_pair = |word: &str| {
        let lower = word.to_lowercase();
        pairs.iter().any(|(typed, _)| lower.contains(typed))
    };
    if !typed_pair(text) {
        return Cow::Borrowed(text);
    }
    let pack = inner
        .lang_to_pack
        .get(language)
        .map(|&i| &inner.packs[i].pack);
    let words: Vec<String> = text
        .split(' ')
        .map(|word| {
            if !typed_pair(word) {
                return word.to_owned();
            }
            if let Some(spelling) = pack.and_then(|p| dictionary_spelling(p, word)) {
                return spelling;
            }
            let mut out = word.to_lowercase();
            for (typed, letter) in pairs {
                out = out.replace(typed, letter);
            }
            out
        })
        .collect();
    Cow::Owned(words.join(" "))
}

/// Returns the one dictionary spelling of a typed word, if all matching words and forms agree.
fn dictionary_spelling(pack: &Pack, word: &str) -> Option<String> {
    let folded = fold_term(word);
    let mut found: Option<String> = None;
    let lemmas = pack.by_lemma(word).into_iter().map(|entry| entry.lemma);
    let forms = pack.by_form(word).into_iter().map(|hit| hit.form);
    for spelling in lemmas.chain(forms) {
        if fold_term(&spelling) != folded {
            continue;
        }
        match &found {
            Some(other) if text_form_key(other) != text_form_key(&spelling) => return None,
            Some(_) => {}
            None => found = Some(spelling.trim_start_matches('*').to_owned()),
        }
    }
    found
}

/// Number of cells in the stored table of `view` that have the spelling of `form` in the text.
fn cells_with_spelling(pack: &Pack, view: &EntryView, form: &str) -> usize {
    let key = text_form_key(form);
    let Some(forms) = pack.forms(view.id()) else {
        return 0;
    };
    let mut slots = Vec::new();
    for row in &forms.forms().rows {
        if !slots.contains(&row.slot)
            && pack
                .string(row.form)
                .is_some_and(|f| text_form_key(&f) == key)
        {
            slots.push(row.slot);
        }
    }
    slots.len()
}

/// Looks up `form` of the entry `view` in the attesting text of its pack.
pub(crate) fn occurrence(pack: &Pack, view: &EntryView, form: &str) -> Option<TextOccurrence> {
    let text = pack.text_attestation()?;
    let found = pack.verses_of_form(form)?;
    let fit = if found.headwords > 1 {
        TextFit::SeveralWords
    } else if cells_with_spelling(pack, view, form) > 1 {
        TextFit::SeveralCells
    } else {
        TextFit::Exact
    };
    Some(TextOccurrence {
        text: text.name.clone(),
        verses: found
            .verses
            .iter()
            .filter_map(|v| {
                let book = text.books.get(usize::from(v.book))?;
                Some(format!("{book} {}:{}", v.chapter, v.verse))
            })
            .collect(),
        places: found.places,
        fit,
    })
}

/// Marks a form as attested when the text has its spelling and no other word shares it.
pub(crate) fn label_with_text(label: Label, in_text: Option<&TextOccurrence>) -> Label {
    match in_text {
        Some(found) if found.fit != TextFit::SeveralWords => Label {
            kind: LabelKind::Attested,
            ..label
        },
        _ => label,
    }
}

/// Describes the attesting text of a pack.
pub(crate) fn text_source(pack: &Pack) -> Option<TextSource> {
    pack.text_attestation().map(|t| TextSource {
        name: t.name.clone(),
        edition: t.edition.clone(),
        url: t.url.clone(),
    })
}

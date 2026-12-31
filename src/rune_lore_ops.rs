//! `rune`, `poem`, and `kennings` JSON assemblers over a validated `WURDARL\0` record table.
//!
//! Only compiled under the `bindings` feature (`cli`, `wasm`, `swift`) so the
//! minimal `wurda-wasm-probe` target links zero query code.

use serde::{Deserialize, Serialize};
use wurda_alphabet::{Alphabet, LetterDef, RuneLinkDirection, RuneLinkKind, ScriptInfo};

use crate::core::Core;
use crate::errors::{ErrorCode, ErrorDetails, WurdaError};
use crate::rune_lore::{
    Dec, RuneLorePack, TAG_INSCRIPTION_REF, TAG_KENNING, TAG_MEANING, TAG_POEM_FULL,
    TAG_POEM_SUMMARY, TAG_STANZA, TAG_WORK,
};

const MISSING_PACK_NOTICE: &str = "Rune-lore texts are not installed. Install them with `wurda data install wurda-rune-lore-<version>.wpk`.";

const SCRIPT_ORDER: &[&str] = &[
    "elder-futhark",
    "younger-futhark.long-branch",
    "younger-futhark.short-twig",
    "younger-futhark.staveless",
    "medieval-runes",
    "anglo-frisian-futhorc",
];

/// Request for looking up one rune across alphabets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuneRequest {
    /// Rune sign (`ᚠ`), name (`fé`, `feoh`, `*fehu`, or plain Latin), or `letter_id`.
    pub query: String,
    /// Optional script identifier filter.
    pub script: Option<String>,
}

/// Request for listing or fetching a rune poem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoemRequest {
    /// Poem id (`old-english`, `norwegian`, `icelandic`, `swedish`, `abecedarium`), or `None` to list.
    pub id: Option<String>,
}

/// Request for rune kennings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KenningsRequest {
    /// Rune sign, name, or `letter_id`.
    pub query: String,
    /// Optional script identifier filter.
    pub script: Option<String>,
    /// Include entries of kind `description` as well as `kenning`.
    #[serde(default)]
    pub all: bool,
}

impl Core {
    /// Looks up one rune across alphabets, returning the canonical JSON `result` payload.
    pub fn rune_json(&self, req: &RuneRequest) -> Result<String, WurdaError> {
        let inner = self.inner_ref();
        let cleaned = crate::bindrunes::strip_zwj(req.query.trim());
        let query = cleaned.trim();
        let matches = resolve_rune_query(&inner.alphabet, query, req.script.as_deref())?;

        let pack = inner.rune_lore.as_ref();
        let mut used_works: Vec<&str> = Vec::new();
        let mut b = String::from("[");

        for (bi, (script, letter)) in matches.iter().enumerate() {
            if bi > 0 {
                b.push(',');
            }
            b.push('{');
            jkvs(&mut b, "script_id", &script.id, true);
            jkvs(&mut b, "script_name", &script.name, false);
            jkvs(&mut b, "letter_id", &letter.id, false);
            jkvo(&mut b, "char", letter.char.as_deref());
            b.push_str(",\"forms\":[");
            for (fi, v) in letter.variants.iter().enumerate() {
                if fi > 0 {
                    b.push(',');
                }
                b.push('{');
                jkvs(&mut b, "id", &v.id, true);
                jkvo(&mut b, "char", v.char.as_deref());
                jkvo(&mut b, "description", v.description.as_deref());
                jkvo(&mut b, "region", v.region.as_deref());
                jkvo(&mut b, "period", v.period.as_deref());
                jkvs(&mut b, "source", &v.source, false);
                b.push('}');
            }
            b.push(']');
            jkvs(&mut b, "translit", &letter.translit, false);
            jstrs(&mut b, "sounds", &letter.sounds);
            b.push_str(",\"names\":[");
            for (ni, n) in letter.names.iter().enumerate() {
                if ni > 0 {
                    b.push(',');
                }
                b.push('{');
                jkvs(&mut b, "name", &n.name, true);
                jkvs(&mut b, "language", &n.language, false);
                jkvs(&mut b, "source", &n.source, false);
                jbool(&mut b, "uncertain", n.uncertain);
                jbool(&mut b, "description", n.description);
                b.push('}');
            }
            b.push(']');

            let mut meaning_json = "null";
            let mut meaning_script: Option<&str> = None;
            let mut stanzas_json = String::from("[");
            let mut kennings_json = String::from("[");
            let mut ins_json = String::from("[");

            if let Some(p) = pack {
                let nordic = is_nordic_script(&script.id);
                let target_ids = if nordic {
                    same_cluster(&inner.alphabet, &letter.id)
                } else {
                    vec![letter.id.clone()]
                };
                let mut exact_meaning = false;
                let mut first_st = true;
                let mut first_k = true;
                let mut first_i = true;
                for_each_rec(p.body(), &mut |tag, id, aux, keys, works, json| {
                    let has_id = |s: &str| !s.is_empty() && target_ids.iter().any(|t| t == s);
                    match tag {
                        TAG_STANZA if keys.split(' ').any(has_id) => {
                            push_sep(&mut stanzas_json, &mut first_st, json);
                            collect_ids(&mut used_works, works);
                        }
                        TAG_MEANING => {
                            let exact = id == letter.id;
                            let fallback = !exact_meaning
                                && meaning_script.is_none()
                                && nordic
                                && target_ids.iter().any(|t| t == id)
                                && is_nordic_script(aux);
                            if exact || fallback {
                                meaning_json = json;
                                meaning_script = Some(aux);
                                if exact {
                                    exact_meaning = true;
                                }
                                collect_ids(&mut used_works, works);
                            }
                        }
                        TAG_KENNING if has_id(id) && aux == "1" => {
                            push_sep(&mut kennings_json, &mut first_k, json);
                            collect_ids(&mut used_works, works);
                        }
                        TAG_INSCRIPTION_REF if has_id(id) => {
                            push_sep(&mut ins_json, &mut first_i, json);
                            collect_ids(&mut used_works, works);
                        }
                        _ => {}
                    }
                });
            }
            stanzas_json.push(']');
            kennings_json.push(']');
            ins_json.push(']');

            jraw(&mut b, "meaning", meaning_json);
            jkvo(&mut b, "meaning_script_id", meaning_script);
            jraw(&mut b, "stanzas", &stanzas_json);
            jraw(&mut b, "kennings", &kennings_json);
            jraw(&mut b, "inscriptions", &ins_json);
            b.push_str(",\"related_runes\":[");
            for (ri, r) in inner
                .alphabet
                .rune_links(&letter.id)
                .into_iter()
                .enumerate()
            {
                if ri > 0 {
                    b.push(',');
                }
                let target = find_letter_by_id(&inner.alphabet, &r.letter_id);
                let t_char = target.and_then(|(_, l)| l.char.as_deref());
                let t_name = target.and_then(|(_, l)| {
                    l.names
                        .iter()
                        .find(|n| !n.description)
                        .map(|n| n.name.as_str())
                });
                b.push('{');
                jkvs(&mut b, "letter_id", &r.letter_id, true);
                jkvs(&mut b, "script_id", &r.script_id, false);
                jkvo(&mut b, "char", t_char);
                jkvo(&mut b, "name", t_name);
                jkvs(&mut b, "kind", link_kind_str(r.kind), false);
                jkvs(
                    &mut b,
                    "direction",
                    match r.direction {
                        RuneLinkDirection::Outgoing => "outgoing",
                        RuneLinkDirection::Incoming => "incoming",
                    },
                    false,
                );
                jstrs(&mut b, "sources", &r.sources);
                jkvo(&mut b, "note", r.note.as_deref());
                b.push('}');
            }
            b.push_str("]}");
        }
        b.push(']');

        let mut out = String::from("{");
        jkvs(&mut out, "query", query, true);
        jbool(&mut out, "pack_installed", pack.is_some());
        jkvo(
            &mut out,
            "pack_missing_notice",
            pack.is_none().then_some(MISSING_PACK_NOTICE),
        );
        jkvo(&mut out, "licence", pack.map(|p| p.meta().licence.as_str()));
        jraw(&mut out, "blocks", &b);
        out.push_str(",\"sources\":");
        match pack {
            Some(p) => push_works_json(&mut out, p.body(), &used_works),
            None => out.push_str("[]"),
        }
        out.push('}');
        Ok(out)
    }

    /// Lists all poems or returns one poem as a canonical JSON `result` payload.
    pub fn poem_json(&self, req: &PoemRequest) -> Result<String, WurdaError> {
        let p = self.require_rune_lore_pack()?;
        let body = p.body();
        let raw_id = req.id.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let lower_id = raw_id.map(str::to_ascii_lowercase);
        let norm = lower_id.as_deref().map(|id| {
            if id == "abecedarium" {
                "abecedarium-nordmannicum"
            } else {
                id
            }
        });

        let mut summaries = String::from("[");
        let mut first = true;
        let mut found_full: Option<&str> = None;
        let mut used: Vec<&str> = Vec::new();
        for_each_rec(body, &mut |tag, id, _aux, _keys, works, json| {
            if tag == TAG_POEM_SUMMARY {
                push_sep(&mut summaries, &mut first, json);
            } else if tag == TAG_POEM_FULL && norm == Some(id) {
                found_full = Some(json);
                collect_ids(&mut used, works);
            }
        });
        summaries.push(']');

        if let Some(id) = raw_id
            && found_full.is_none()
        {
            return Err(not_found(&format!("unknown poem '{id}'")));
        }

        let mut out = String::from("{\"poems\":");
        out.push_str(&summaries);
        jraw(&mut out, "poem", found_full.unwrap_or("null"));
        jkvs(&mut out, "licence", &p.meta().licence, false);
        out.push_str(",\"sources\":");
        push_works_json(&mut out, body, &used);
        out.push('}');
        Ok(out)
    }

    /// Returns kennings (and optionally descriptions) as a canonical JSON `result` payload.
    pub fn kennings_json(&self, req: &KenningsRequest) -> Result<String, WurdaError> {
        let p = self.require_rune_lore_pack()?;
        let body = p.body();
        let inner = self.inner_ref();
        let cleaned = crate::bindrunes::strip_zwj(req.query.trim());
        let query = cleaned.trim();
        let matches = resolve_rune_query(&inner.alphabet, query, req.script.as_deref())?;

        let mut target_ids: Vec<String> = Vec::new();
        let mut matched_letters = Vec::new();
        for (script, letter) in matches {
            matched_letters.push(letter.id.as_str());
            let ids = if is_nordic_script(&script.id) {
                same_cluster(&inner.alphabet, &letter.id)
            } else {
                vec![letter.id.clone()]
            };
            for id in ids {
                if !target_ids.contains(&id) {
                    target_ids.push(id);
                }
            }
        }

        let mut items = String::from("[");
        let mut first = true;
        let mut used: Vec<&str> = Vec::new();
        let include_all = req.all;
        for_each_rec(body, &mut |tag, id, aux, _keys, works, json| {
            if tag == TAG_KENNING
                && !id.is_empty()
                && target_ids.iter().any(|t| t == id)
                && (include_all || aux == "1")
            {
                push_sep(&mut items, &mut first, json);
                collect_ids(&mut used, works);
            }
        });
        items.push(']');

        let mut out = String::from("{");
        jkvs(&mut out, "query", query, true);
        jbool(&mut out, "include_all", req.all);
        jkvs(&mut out, "licence", &p.meta().licence, false);
        jstr_slice(&mut out, "matched_letters", &matched_letters);
        jraw(&mut out, "items", &items);
        out.push_str(",\"sources\":");
        push_works_json(&mut out, body, &used);
        out.push('}');
        Ok(out)
    }

    fn require_rune_lore_pack(&self) -> Result<&RuneLorePack, WurdaError> {
        self.inner_ref().rune_lore.as_ref().ok_or_else(|| {
            WurdaError::new(
                ErrorCode::NotAvailable,
                MISSING_PACK_NOTICE,
                ErrorDetails::default(),
            )
        })
    }
}

#[inline(never)]
fn resolve_rune_query<'a>(
    alpha: &'a Alphabet,
    query: &str,
    script: Option<&str>,
) -> Result<Vec<(&'a ScriptInfo, &'a LetterDef)>, WurdaError> {
    if query.is_empty() {
        return Err(WurdaError::invalid_input(
            Some("query"),
            "query must not be empty",
        ));
    }
    if let Some(sid) = script
        && !SCRIPT_ORDER.contains(&sid)
    {
        return Err(WurdaError::invalid_input(
            Some("script"),
            format!("unsupported runic script '{sid}'"),
        ));
    }
    let matches = find_matching_letters(alpha, query, script);
    if matches.is_empty() {
        return Err(not_found(&format!("no rune matched '{query}'")));
    }
    Ok(matches)
}

#[inline(never)]
fn for_each_rec<'a>(
    body: &'a [u8],
    f: &mut (dyn FnMut(u8, &'a str, &'a str, &'a str, &'a str, &'a str) + '_),
) {
    let mut d = Dec { b: body, i: 0 };
    let Ok(n) = d.var() else { return };
    for _ in 0..n {
        let Ok(t) = d.slice(1) else { return };
        let (Ok(id), Ok(aux), Ok(keys), Ok(works), Ok(json)) = (
            d.str_ref(),
            d.str_ref(),
            d.str_ref(),
            d.str_ref(),
            d.str_ref(),
        ) else {
            return;
        };
        f(t[0], id, aux, keys, works, json);
    }
}

fn push_sep(out: &mut String, first: &mut bool, json: &str) {
    if !*first {
        out.push(',');
    }
    *first = false;
    out.push_str(json);
}

fn collect_ids<'a>(out: &mut Vec<&'a str>, joined: &'a str) {
    for id in joined.split(' ') {
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
}

fn find_key_value<'a>(json: &'a str, key: &str) -> Option<&'a [u8]> {
    let b = json.as_bytes();
    let k = key.as_bytes();
    let mut i = 0;
    while i + k.len() + 2 <= b.len() {
        if b[i] == b'"'
            && b.get(i + 1..i + 1 + k.len()) == Some(k)
            && b.get(i + 1 + k.len()) == Some(&b'"')
        {
            let mut j = i + k.len() + 2;
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            if b.get(j) == Some(&b':') {
                j += 1;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                return Some(&b[j..]);
            }
        }
        i += 1;
    }
    None
}

/// Minimal byte-scanning request parser avoiding `serde_derive` visitors in WASM.
#[inline(never)]
pub(crate) fn parse_req_str(json: &str, key: &str) -> Option<String> {
    let v = find_key_value(json, key)?;
    if v.first() != Some(&b'"') {
        return None;
    }
    let mut out = Vec::new();
    let mut i = 1;
    while i < v.len() {
        let c = v[i];
        i += 1;
        if c == b'"' {
            return String::from_utf8(out).ok();
        }
        if c == b'\\' {
            let esc = *v.get(i)?;
            i += 1;
            match esc {
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'u' => {
                    let hex = std::str::from_utf8(v.get(i..i + 4)?).ok()?;
                    let cp = u32::from_str_radix(hex, 16).ok()?;
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(char::from_u32(cp)?.encode_utf8(&mut buf).as_bytes());
                    i += 4;
                }
                other => out.push(other),
            }
        } else {
            out.push(c);
        }
    }
    None
}

pub(crate) fn parse_req_bool(json: &str, key: &str) -> bool {
    find_key_value(json, key).is_some_and(|v| v.starts_with(b"true"))
}

fn push_works_json(out: &mut String, body: &[u8], ids: &[&str]) {
    out.push('[');
    if !ids.is_empty() {
        let mut first = true;
        for_each_rec(body, &mut |tag, id, _aux, _keys, _works, json| {
            if tag == TAG_WORK && ids.contains(&id) {
                push_sep(out, &mut first, json);
            }
        });
    }
    out.push(']');
}

#[inline(never)]
fn jkvs(out: &mut String, key: &str, val: &str, first: bool) {
    if !first {
        out.push(',');
    }
    out.push('"');
    out.push_str(key);
    out.push_str("\":");
    push_jstr(out, val);
}

#[inline(never)]
fn jkvo(out: &mut String, key: &str, val: Option<&str>) {
    out.push_str(",\"");
    out.push_str(key);
    out.push_str("\":");
    match val {
        Some(v) => push_jstr(out, v),
        None => out.push_str("null"),
    }
}

#[inline(never)]
fn jbool(out: &mut String, key: &str, val: bool) {
    out.push_str(",\"");
    out.push_str(key);
    out.push_str(if val { "\":true" } else { "\":false" });
}

#[inline(never)]
fn jraw(out: &mut String, key: &str, raw: &str) {
    out.push_str(",\"");
    out.push_str(key);
    out.push_str("\":");
    out.push_str(raw);
}

#[inline(never)]
fn jstrs(out: &mut String, key: &str, items: &[String]) {
    out.push_str(",\"");
    out.push_str(key);
    out.push_str("\":[");
    for (i, s) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_jstr(out, s);
    }
    out.push(']');
}

#[inline(never)]
fn jstr_slice(out: &mut String, key: &str, items: &[&str]) {
    out.push_str(",\"");
    out.push_str(key);
    out.push_str("\":[");
    for (i, s) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_jstr(out, s);
    }
    out.push(']');
}

#[inline(never)]
fn push_jstr(out: &mut String, s: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let v = c as usize;
                out.push_str("\\u00");
                out.push(HEX[(v >> 4) & 0xf] as char);
                out.push(HEX[v & 0xf] as char);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn not_found(msg: &str) -> WurdaError {
    WurdaError::new(ErrorCode::NotFound, msg, ErrorDetails::default())
}

fn is_nordic_script(id: &str) -> bool {
    id.starts_with("younger-futhark") || id == "medieval-runes"
}

fn is_nordic_id(id: &str) -> bool {
    id.starts_with("yf-") || id.starts_with("med.")
}

fn link_kind_str(kind: RuneLinkKind) -> &'static str {
    match kind {
        RuneLinkKind::Same => "same",
        RuneLinkKind::Name => "name",
        RuneLinkKind::Sign => "sign",
        RuneLinkKind::Derived => "derived",
    }
}

fn same_cluster(alpha: &Alphabet, start: &str) -> Vec<String> {
    let mut visited = vec![start.to_owned()];
    let mut idx = 0;
    while idx < visited.len() {
        let cur = visited[idx].clone();
        idx += 1;
        if !is_nordic_id(&cur) {
            continue;
        }
        for link in alpha.rune_links(&cur) {
            if link.kind == RuneLinkKind::Same
                && is_nordic_id(&link.letter_id)
                && !visited.contains(&link.letter_id)
            {
                visited.push(link.letter_id);
            }
        }
    }
    visited
}

fn find_letter_by_id<'a>(alpha: &'a Alphabet, id: &str) -> Option<(&'a ScriptInfo, &'a LetterDef)> {
    for s in alpha.scripts() {
        if let Some(l) = s.letters.iter().find(|l| l.id == id) {
            return Some((s, l));
        }
    }
    None
}

fn find_matching_letters<'a>(
    alpha: &'a Alphabet,
    query: &str,
    script_filter: Option<&str>,
) -> Vec<(&'a ScriptInfo, &'a LetterDef)> {
    let q_fold = fold_name(query);
    let mut out: Vec<(&'a ScriptInfo, &'a LetterDef)> = Vec::new();
    for sid in SCRIPT_ORDER {
        if let Some(f) = script_filter
            && *sid != f
        {
            continue;
        }
        let Some(s) = alpha.scripts().iter().find(|sc| sc.id == *sid) else {
            continue;
        };
        let start = out.len();
        for l in &s.letters {
            let hit = l.id == query
                || l.char.as_deref() == Some(query)
                || l.names
                    .iter()
                    .any(|n| n.name == query || fold_name(&n.name) == q_fold);
            if hit {
                out.push((s, l));
            }
        }
        for i in (start + 1)..out.len() {
            let mut j = i;
            while j > start && out[j].1.id < out[j - 1].1.id {
                out.swap(j, j - 1);
                j -= 1;
            }
        }
    }
    out
}

#[inline(never)]
fn fold_name(s: &str) -> String {
    const MAP: &[(&str, &str)] = &[
        ("áàāâäãą", "a"),
        ("æǽǣ", "ae"),
        ("ċćč", "c"),
        ("ð", "d"),
        ("éèēêëę", "e"),
        ("ġğ", "g"),
        ("íìīîï", "i"),
        ("óòōôöõǫø", "o"),
        ("œ", "oe"),
        ("úùūûü", "u"),
        ("ýỳȳÿ", "y"),
        ("þ", "th"),
        ("₂", "2"),
    ];
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        for lc in c.to_lowercase() {
            if matches!(lc, '*' | '-' | '(' | ')' | '\u{0300}'..='\u{036f}') {
                continue;
            }
            if let Some((_, rep)) = MAP.iter().find(|(chars, _)| chars.contains(lc)) {
                out.push_str(rep);
            } else {
                out.push(lc);
            }
        }
    }
    out
}

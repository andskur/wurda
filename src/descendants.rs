//! Language names and variant-merging helpers for descendant trees.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::types::DescendantInfo;

const LANGUAGE_NAMES_TSV: &str = include_str!("language-names.tsv");

/// Returns the static map from Wiktionary language codes to English display names.
pub fn language_names() -> &'static BTreeMap<&'static str, &'static str> {
    static MAP: OnceLock<BTreeMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = BTreeMap::new();
        let mut skipped_header = false;
        for line in LANGUAGE_NAMES_TSV.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if !skipped_header && line == "code\tname" {
                skipped_header = true;
                continue;
            }
            if let Some((code, name)) = line.split_once('\t') {
                map.insert(code, name);
            }
        }
        map
    })
}

/// Looks up the English display name for a Wiktionary language code.
pub fn language_name(code: &str) -> Option<&'static str> {
    language_names().get(code).copied()
}

/// A single descendant term paired with its optional Wiktionary `roman` spelling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescendantTerm {
    /// Term in the descendant language's own script.
    pub term: String,
    /// Optional Latin-script spelling preserved verbatim from Wiktionary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roman: Option<String>,
}

/// A descendant language node with spelling variants sharing the same subtree merged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergedDescendant {
    /// Wiktionary language code.
    pub lang: String,
    /// Full English language name, if known in the bundled table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang_name: Option<String>,
    /// Merged reflex terms sharing this language, certainty, and child subtree.
    pub terms: Vec<DescendantTerm>,
    /// Whether this derivation is marked uncertain.
    pub uncertain: bool,
    /// Merged nested child reflexes.
    pub children: Vec<MergedDescendant>,
}

/// Response returned by `Core::descendants`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescendantsResponse {
    /// Stable entry ID.
    pub entry_id: String,
    /// Merged descendant tree preserving input order and optional Wiktionary `roman` spellings.
    pub nodes: Vec<MergedDescendant>,
    /// Total merged nodes across all levels.
    pub total_nodes: usize,
    /// Count of distinct language codes across all levels.
    pub language_count: usize,
}

/// Merges sibling descendant nodes that share the same language, certainty, and child subtree.
///
/// Preserves input order for languages and terms. When duplicate terms occur inside a merged
/// node and one carries a `roman` spelling while the other does not, the `roman` value is kept.
pub fn merge_descendants(nodes: &[DescendantInfo]) -> Vec<MergedDescendant> {
    let mut merged: Vec<MergedDescendant> = Vec::new();
    for node in nodes {
        let children = merge_descendants(&node.children);
        if let Some(existing) = merged.iter_mut().find(|m| {
            m.lang == node.lang && m.uncertain == node.uncertain && m.children == children
        }) {
            if let Some(term_entry) = existing.terms.iter_mut().find(|t| t.term == node.term) {
                if term_entry.roman.is_none() && node.roman.is_some() {
                    term_entry.roman = node.roman.clone();
                }
            } else {
                existing.terms.push(DescendantTerm {
                    term: node.term.clone(),
                    roman: node.roman.clone(),
                });
            }
        } else {
            merged.push(MergedDescendant {
                lang: node.lang.clone(),
                lang_name: language_name(&node.lang).map(str::to_owned),
                terms: vec![DescendantTerm {
                    term: node.term.clone(),
                    roman: node.roman.clone(),
                }],
                uncertain: node.uncertain,
                children,
            });
        }
    }
    merged
}

/// Counts total nodes across a merged descendant tree (including all nested levels).
pub fn count_merged_nodes(nodes: &[MergedDescendant]) -> usize {
    nodes
        .iter()
        .map(|n| 1 + count_merged_nodes(&n.children))
        .sum()
}

/// Counts distinct language codes across a merged descendant tree.
pub fn count_merged_languages(nodes: &[MergedDescendant]) -> usize {
    fn collect<'a>(nodes: &'a [MergedDescendant], out: &mut std::collections::BTreeSet<&'a str>) {
        for n in nodes {
            out.insert(n.lang.as_str());
            collect(&n.children, out);
        }
    }
    let mut langs = BTreeSet::new();
    collect(nodes, &mut langs);
    langs.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ReviewInfo, ReviewStatus, SourceInfo};

    fn node(
        lang: &str,
        term: &str,
        roman: Option<&str>,
        uncertain: bool,
        children: Vec<DescendantInfo>,
    ) -> DescendantInfo {
        DescendantInfo {
            lang: lang.to_owned(),
            term: term.to_owned(),
            roman: roman.map(str::to_owned),
            target_id: None,
            uncertain,
            source: SourceInfo::Wiktionary {
                page: "test".to_owned(),
                url: "https://example.org".to_owned(),
                dump_date: "2026-10-01".to_owned(),
            },
            review: ReviewInfo {
                status: ReviewStatus::Imported,
                by: None,
                date: None,
            },
            children,
        }
    }

    #[test]
    fn language_name_table_resolves_known_codes_and_skips_unknown() {
        assert_eq!(language_names().len(), 405);
        assert_eq!(language_name("gmq-pro"), Some("Proto-Norse"));
        assert_eq!(language_name("got"), Some("Gothic"));
        assert_eq!(language_name("yi"), Some("Yiddish"));
        assert_eq!(language_name("und"), None);
        assert_eq!(language_name("zzz"), None);
    }

    #[test]
    fn merge_descendants_keeps_roman_and_merges_matching_subtrees() {
        let input = vec![
            node("gmq-pro", "ᚺᛟᚱᚾᚨ", None, false, vec![]),
            node("gmq-pro", "ᚺᛟᚱᚾᚨ", Some("horna"), false, vec![]),
            node("gmq-pro", "*ᚺᛚᛖᚹᚨᛉ", Some("*hlewaʀ"), false, vec![]),
            node("got", "𐌷𐌰𐌿𐍂𐌽", Some("haurn"), false, vec![]),
            node("yi", "האָרן", Some("horn"), true, vec![]),
        ];
        let merged = merge_descendants(&input);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].lang_name.as_deref(), Some("Proto-Norse"));
        assert_eq!(
            merged[0].terms,
            vec![
                DescendantTerm {
                    term: "ᚺᛟᚱᚾᚨ".to_owned(),
                    roman: Some("horna".to_owned()),
                },
                DescendantTerm {
                    term: "*ᚺᛚᛖᚹᚨᛉ".to_owned(),
                    roman: Some("*hlewaʀ".to_owned()),
                },
            ]
        );
        assert_eq!(count_merged_nodes(&merged), 3);
        assert_eq!(count_merged_languages(&merged), 3);
    }
}

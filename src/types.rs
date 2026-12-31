//! Plain serde-serializable request and response types for [`crate::Core`].

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
pub use wurda_alphabet::{BasisKind, Direction, Separator};
use wurda_alphabet::{Stage as AlphaStage, WarningKind as AlphaWarningKind};
use wurda_lexicon::{
    EtymologyRelation as LexEtymologyRelation, FormOrigin as LexFormOrigin, Gender as LexGender,
    Pos as LexPos, ResolvedDescendant, ResolvedEtymologyLink, ResolvedReview, ResolvedSource,
    ReviewStatus as LexReviewStatus,
};

use crate::errors::ErrorSpan;
use crate::labels::Label;

macro_rules! map_enum {
    ($from:ty => $to:ty { $($v:ident),+ $(,)? }) => {
        impl From<$from> for $to {
            fn from(value: $from) -> Self {
                match value {
                    $(<$from>::$v => <$to>::$v,)+
                }
            }
        }
    };
}

/// Configuration for opening a [`crate::Core`] instance from byte buffers.
#[derive(Debug, Clone, Default)]
pub struct CoreConfig {
    /// Lexicon pack buffers (`WURDAPK\0`).
    pub packs: Vec<Arc<[u8]>>,
    /// Optional custom Alphabet rule pack (`WURDARP\0`), replacing the built-in pack.
    pub alphabet_rules: Option<Arc<[u8]>>,
    /// Optional custom Morphology table pack (`WURDATP\0`), replacing the built-in pack.
    pub morphology_tables: Option<Arc<[u8]>>,
    /// Optional custom Prosody rule pack (`WURDAPP\0`), replacing the built-in pack.
    pub prosody_rules: Option<Arc<[u8]>>,
    /// Optional single inscriptions pack (`WURDAIP\0`) for attestation labels and queries.
    pub inscriptions_pack: Option<Arc<[u8]>>,
    /// Additional inscriptions packs (`WURDAIP\0`), opened alongside `inscriptions_pack`.
    pub inscriptions_packs: Vec<Arc<[u8]>>,
    /// Optional rune-lore pack (`WURDARL\0`) holding poems, kennings, and rune meanings.
    pub rune_lore_pack: Option<Arc<[u8]>>,
    /// Whether to run section SHA-256 and FST verification when opening packs.
    pub verify_packs: bool,
}

impl CoreConfig {
    /// Creates a configuration using built-in engine packs and verified lexicon packs.
    pub const fn new(packs: Vec<Arc<[u8]>>) -> Self {
        Self {
            packs,
            alphabet_rules: None,
            morphology_tables: None,
            prosody_rules: None,
            inscriptions_pack: None,
            inscriptions_packs: Vec::new(),
            rune_lore_pack: None,
            verify_packs: true,
        }
    }

    /// Attaches an optional rune-lore pack (`WURDARL\0`) to this configuration.
    pub fn with_rune_lore_pack(mut self, pack: Arc<[u8]>) -> Self {
        self.rune_lore_pack = Some(pack);
        self
    }

    /// Attaches an optional inscriptions pack (`WURDAIP\0`) to this configuration.
    pub fn with_inscriptions_pack(mut self, pack: Arc<[u8]>) -> Self {
        self.inscriptions_pack = Some(pack);
        self
    }

    /// Replaces the list of inscriptions packs (`WURDAIP\0`) attached to this configuration.
    pub fn with_inscriptions_packs(mut self, packs: Vec<Arc<[u8]>>) -> Self {
        self.inscriptions_pack = None;
        self.inscriptions_packs = packs;
        self
    }

    /// Appends one inscriptions pack (`WURDAIP\0`) to this configuration.
    pub fn add_inscriptions_pack(mut self, pack: Arc<[u8]>) -> Self {
        self.inscriptions_packs.push(pack);
        self
    }
}

/// Summary of an upstream or curated source carried by a pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackSourceSummary {
    /// Stable source identifier.
    pub id: String,
    /// Human-readable source name.
    pub name: String,
    /// Licence identifier.
    pub licence: String,
    /// Canonical URL.
    pub url: String,
    /// Required attribution notice.
    pub attribution: String,
}

/// Summary counts for a loaded lexicon pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackCountsSummary {
    /// Active entries in the pack.
    pub entries: u32,
    /// Total senses across active entries.
    pub senses: u32,
    /// Total packed form rows.
    pub forms: u32,
    /// Entries with name metadata.
    pub names: u32,
    /// Redirect and retirement records.
    pub redirects: u32,
    /// Total etymology links.
    pub etymology_links: u32,
    /// Total descendant tree nodes.
    pub descendants: u32,
}

/// Metadata summary for a loaded lexicon pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackSummary {
    /// Release data version string.
    pub data_version: String,
    /// Pack format major version.
    pub format_major: u16,
    /// Pack format minor version.
    pub format_minor: u16,
    /// Language codes included in this pack.
    pub languages: Vec<String>,
    /// Combined data licence string.
    pub licence: String,
    /// Combined attribution notice.
    pub attribution: String,
    /// Builder version that created the pack.
    pub builder_version: String,
    /// Alphabet rule pack version used for rune keys, if recorded.
    pub alphabet_rule_pack: Option<String>,
    /// Morphology table pack version used for forms, if recorded.
    pub morphology_table_pack: Option<String>,
    /// Orthography major versions used for rune keys, keyed by pairing ID.
    pub orthography_majors: BTreeMap<String, u16>,
    /// Record counts inside the pack.
    pub counts: PackCountsSummary,
    /// Contributing sources.
    pub sources: Vec<PackSourceSummary>,
}

/// Summary counts for a loaded inscriptions pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionsCountsSummary {
    /// Total inscriptions in the pack.
    pub inscriptions: u32,
    /// Total tokens across all inscriptions.
    pub tokens: u32,
    /// Accepted direct links in the pack.
    pub accepted_direct: u32,
    /// Accepted compound links in the pack.
    pub accepted_compound: u32,
    /// Distinct lexicon entries with at least one accepted link.
    pub attested_entries: u32,
}

/// Metadata summary for a loaded inscriptions pack (`WURDAIP\0`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionsPackSummary {
    /// Stable corpus identifier (for example `scandinavia` or `continental`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus_id: Option<String>,
    /// Human-readable corpus label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus_label: Option<String>,
    /// Release data version string.
    pub data_version: String,
    /// Pack format major version.
    pub format_major: u16,
    /// Pack format minor version.
    pub format_minor: u16,
    /// Lexicon pack version verified at build time.
    pub lexicon_version: String,
    /// Alphabet rule pack version used at build time.
    pub alphabet_rule_pack: String,
    /// Builder version that created the pack.
    pub builder_version: String,
    /// Source database metadata and required attribution.
    pub source: InscriptionSourceInfo,
    /// Record and accepted link counts.
    pub counts: InscriptionsCountsSummary,
}

/// Versions, loaded packs, licences, attribution, and compatibility warnings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreInfo {
    /// SDK crate version.
    pub sdk_version: String,
    /// Alphabet engine crate version.
    pub alphabet_version: String,
    /// Loaded Alphabet rule pack content version.
    pub alphabet_rule_pack_version: String,
    /// Morphology engine crate version.
    pub morphology_version: String,
    /// Loaded Morphology table pack content version.
    pub morphology_table_pack_version: String,
    /// Prosody engine crate version.
    pub prosody_version: String,
    /// Loaded Prosody rule pack content version.
    pub prosody_rule_pack_version: String,
    /// Lexicon reader crate version.
    pub lexicon_version: String,
    /// Summaries of all loaded lexicon packs.
    pub packs: Vec<PackSummary>,
    /// Summary of the first loaded inscriptions pack (backward compatibility).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inscriptions_pack: Option<InscriptionsPackSummary>,
    /// Summaries of all loaded inscriptions packs in deterministic order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inscriptions_packs: Vec<InscriptionsPackSummary>,
    /// Metadata for the loaded rune-lore pack, if installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rune_lore_pack: Option<crate::rune_lore::RuneLoreMeta>,
    /// Deduplicated licences across loaded packs.
    pub licences: Vec<String>,
    /// Deduplicated attribution notices across loaded packs.
    pub attribution: Vec<String>,
    /// Compatibility and load warnings (such as orthography major mismatches).
    pub warnings: Vec<String>,
}

/// Universal Dependencies part-of-speech tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pos {
    /// Noun.
    Noun,
    /// Proper noun.
    Propn,
    /// Verb.
    Verb,
    /// Adjective.
    Adj,
    /// Adverb.
    Adv,
    /// Pronoun.
    Pron,
    /// Determiner.
    Det,
    /// Numeral.
    Num,
    /// Adposition.
    Adp,
    /// Coordinating conjunction.
    Cconj,
    /// Particle.
    Part,
    /// Interjection.
    Intj,
    /// Other or affix.
    X,
}
map_enum!(LexPos => Pos { Noun, Propn, Verb, Adj, Adv, Pron, Det, Num, Adp, Cconj, Part, Intj, X });

/// Grammatical gender.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    /// Masculine.
    Masc,
    /// Feminine.
    Fem,
    /// Neuter.
    Neut,
}
map_enum!(LexGender => Gender { Masc, Fem, Neut });

/// Review status of a dictionary fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    /// Imported from Wiktionary without manual review.
    Imported,
    /// Checked by a project reviewer.
    Reviewed,
    /// Verified by a domain expert.
    Verified,
}
map_enum!(LexReviewStatus => ReviewStatus { Imported, Reviewed, Verified });

/// Source citation attached to a fact, gloss, or etymology item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceInfo {
    /// Imported from English Wiktionary.
    Wiktionary {
        /// Page title.
        page: String,
        /// Page URL.
        url: String,
        /// Dump date.
        dump_date: String,
    },
    /// Cited from a scholarly work.
    Work {
        /// Work identifier.
        work: String,
        /// Page or section locator.
        locator: String,
    },
    /// Attested in a corpus inscription.
    Inscription {
        /// Inscription identifier.
        inscription: String,
    },
}

impl From<ResolvedSource> for SourceInfo {
    fn from(value: ResolvedSource) -> Self {
        match value {
            ResolvedSource::Wiktionary {
                page,
                url,
                dump_date,
            } => Self::Wiktionary {
                page,
                url,
                dump_date,
            },
            ResolvedSource::Work { work, locator } => Self::Work { work, locator },
            ResolvedSource::Inscription { inscription } => Self::Inscription { inscription },
        }
    }
}

/// Review metadata attached to a fact, gloss, or etymology item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewInfo {
    /// Review status.
    pub status: ReviewStatus,
    /// Optional reviewer identifier.
    pub by: Option<String>,
    /// Optional ISO-8601 review date.
    pub date: Option<String>,
}

impl From<ResolvedReview> for ReviewInfo {
    fn from(value: ResolvedReview) -> Self {
        Self {
            status: value.status.into(),
            by: value.by,
            date: value.date,
        }
    }
}

/// Search routing strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    /// Automatic headword, form, and gloss routing.
    #[default]
    Auto,
    /// Headword exact, prefix, and typo search only.
    Headword,
    /// English gloss search only.
    Gloss,
}

/// Request for [`crate::Core::search`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchRequest {
    /// Search query string (at most 64 characters; may be empty when `attested_only` is true).
    pub query: String,
    /// Optional language code filter.
    pub language: Option<String>,
    /// Search strategy.
    pub mode: SearchMode,
    /// Result limit (`0` uses default 20; maximum 100).
    pub limit: u16,
    /// Whether bounded typo tolerance is enabled.
    pub typos: bool,
    /// When `true`, restrict results to entries attested in the loaded inscriptions pack.
    #[serde(default)]
    pub attested_only: bool,
}

impl SearchRequest {
    /// Creates a search request with auto mode, default limit, and typos enabled.
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            language: None,
            mode: SearchMode::Auto,
            limit: 0,
            typos: true,
            attested_only: false,
        }
    }
}

/// How a search hit matched the query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SearchMatchKind {
    /// Exact folded headword match.
    Headword,
    /// Folded headword match through a language spelling variant.
    HeadwordVariant,
    /// Folded headword prefix match.
    HeadwordPrefix,
    /// Fuzzy Levenshtein headword match with edit count.
    HeadwordTypo {
        /// Edit distance (`1` or `2`).
        edits: u8,
    },
    /// English gloss match inside a sense.
    Gloss {
        /// Matched sense identifier.
        sense: String,
    },
    /// Inflected form match.
    Form {
        /// Morphological slot of the form.
        slot: String,
    },
}

/// Single ranked search hit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    /// Stable entry identifier.
    pub entry_id: String,
    /// Language code.
    pub language: String,
    /// Headword lemma.
    pub lemma: String,
    /// Part of speech.
    pub pos: Pos,
    /// Optional grammatical gender.
    pub gender: Option<Gender>,
    /// Optional inflection class identifier.
    pub class: Option<String>,
    /// How the query matched.
    pub matched: SearchMatchKind,
    /// Deterministic integer ranking score.
    pub score: u32,
    /// Short English gloss preview.
    pub gloss_preview: String,
    /// Epistemic status label.
    pub label: Label,
}

/// Search response returned by [`crate::Core::search`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchResponse {
    /// Ordered matching hits.
    pub hits: Vec<SearchHit>,
    /// Whether more hits existed beyond `limit` or scan caps.
    pub truncated: bool,
}

/// Request for [`crate::Core::entry`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryRequest {
    /// Stable entry ID or headword lemma.
    pub id_or_lemma: String,
    /// Optional language code filter.
    pub language: Option<String>,
    /// Whether to include the main rune rendering for the language's default pairing.
    pub with_runes: bool,
}

/// Lightweight entry choice returned when a lemma is ambiguous.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntrySummary {
    /// Stable entry identifier.
    pub id: String,
    /// Language code.
    pub language: String,
    /// Headword lemma.
    pub lemma: String,
    /// Part of speech.
    pub pos: Pos,
    /// Optional grammatical gender.
    pub gender: Option<Gender>,
    /// Optional inflection class identifier.
    pub class: Option<String>,
    /// Short English gloss preview.
    pub gloss_preview: String,
    /// Epistemic status label.
    pub label: Label,
}

/// Single gloss within an entry sense.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryGloss {
    /// Gloss language code.
    pub lang: String,
    /// Gloss text.
    pub text: String,
    /// Source citation.
    pub source: SourceInfo,
    /// Review metadata.
    pub review: ReviewInfo,
}

/// Ordered sense within an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntrySense {
    /// Sense identifier.
    pub id: String,
    /// Glosses in this sense.
    pub glosses: Vec<EntryGloss>,
    /// Usage or semantic tags.
    pub tags: Vec<String>,
    /// Optional sense-level epistemic label when it differs from the entry label
    /// (for example a reconstructed sense inside a dictionary-attested entry).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Label>,
}

/// Etymological relationship kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EtymologyRelation {
    /// Inherited from an ancestor language.
    Inherited,
    /// Derived within the language.
    Derived,
    /// Borrowed from a donor language.
    Borrowed,
    /// Cognate in a related language.
    Cognate,
    /// Uncertain connection.
    Uncertain,
}
map_enum!(LexEtymologyRelation => EtymologyRelation { Inherited, Derived, Borrowed, Cognate, Uncertain });

/// Outgoing etymology or cognate link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EtymologyLinkInfo {
    /// Relationship kind.
    pub relation: EtymologyRelation,
    /// Related language code.
    pub lang: String,
    /// Related term text, if present.
    pub term: Option<String>,
    /// Optional gloss.
    pub gloss: Option<String>,
    /// Target Wurda entry ID when present in the pack.
    pub target_id: Option<String>,
    /// Source citation.
    pub source: SourceInfo,
    /// Review metadata.
    pub review: ReviewInfo,
}

impl From<ResolvedEtymologyLink> for EtymologyLinkInfo {
    fn from(value: ResolvedEtymologyLink) -> Self {
        Self {
            relation: value.relation.into(),
            lang: value.lang,
            term: value.term,
            gloss: value.gloss,
            target_id: value.target_id,
            source: value.source.into(),
            review: value.review.into(),
        }
    }
}

/// Nested descendant reflex node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescendantInfo {
    /// Daughter language code.
    pub lang: String,
    /// Reflex term.
    pub term: String,
    /// Optional Latin-script spelling preserved verbatim from Wiktionary's `roman` field.
    ///
    /// Never fabricated or transliterated at runtime. For example, Wiktionary writes
    /// Proto-Norse `*ᚺᛚᛖᚹᚨᛉ` as `*hlewaʀ`, whereas Wurda's own transliteration uses `z`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roman: Option<String>,
    /// Target Wurda entry ID when present in the pack.
    pub target_id: Option<String>,
    /// Whether the derivation is uncertain.
    pub uncertain: bool,
    /// Source citation.
    pub source: SourceInfo,
    /// Review metadata.
    pub review: ReviewInfo,
    /// Nested child reflexes.
    pub children: Vec<DescendantInfo>,
}

impl From<ResolvedDescendant> for DescendantInfo {
    fn from(value: ResolvedDescendant) -> Self {
        Self {
            lang: value.lang,
            term: value.term,
            roman: value.roman,
            target_id: value.target_id,
            uncertain: value.uncertain,
            source: value.source.into(),
            review: value.review.into(),
            children: value.children.into_iter().map(Into::into).collect(),
        }
    }
}

/// Entry-level etymology summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryEtymologySummary {
    /// Optional prose etymology summary.
    pub text: Option<String>,
    /// Outgoing ancestor, donor, and cognate links.
    pub links: Vec<EtymologyLinkInfo>,
    /// Nested descendant reflexes.
    pub descendants: Vec<DescendantInfo>,
}

/// Direction of a resolved cross-language link relative to the current entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrossLinkDirection {
    /// Link from the current entry to an entry in another loaded pack.
    Outgoing,
    /// Reverse link from an entry in another loaded pack to the current entry.
    Incoming,
}

/// Bidirectional cross-language link resolved across loaded packs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossLinkInfo {
    /// Linked entry identifier.
    pub entry_id: String,
    /// Linked entry language code.
    pub language: String,
    /// Linked entry lemma.
    pub lemma: String,
    /// Linked entry part of speech.
    pub pos: Pos,
    /// Short English gloss preview for the linked entry.
    pub gloss_preview: String,
    /// Direction relative to the current entry.
    pub direction: CrossLinkDirection,
    /// Etymological relationship kind when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relation: Option<EtymologyRelation>,
}

/// One text or manuscript that word forms are cited from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextInfo {
    /// Stable identifier, used by [`TextForm::text`].
    pub id: String,
    /// Short display name (for example `Guta lag`).
    pub name: String,
    /// Description naming the manuscript.
    pub description: String,
    /// Edition whose page and line the places use.
    pub source: String,
}

/// A word form as it stands in a text, with its places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextForm {
    /// Form in the spelling of the edition.
    pub form: String,
    /// Slot tag string, when the edition gives the grammar of the form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    /// Identifier of the text ([`TextInfo::id`]).
    pub text: String,
    /// Places as `page:line` of the edition. Empty when it gives only a number.
    pub places: Vec<String>,
    /// Number of occurrences the edition gives.
    pub count: u32,
    /// Optional remark (for example a correction made by the edition).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Reference to another word of the same pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextWordRef {
    /// Stable entry identifier.
    pub entry_id: String,
    /// Headword lemma.
    pub lemma: String,
}

/// Where a word stands in edited texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextEvidence {
    /// Display name of the word's language (for example `Old Gutnish`).
    pub language_name: String,
    /// `false` when only other forms of the word stand in a text, not the headword itself.
    pub headword_attested: bool,
    /// `true` when the edition marks the headword as uncertain.
    pub uncertain: bool,
    /// Headword as printed, when it differs from the lemma.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub printed: Option<String>,
    /// Further headwords printed beside the first one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_headwords: Vec<String>,
    /// Grammar note as printed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grammar: Option<String>,
    /// Words under which the edition lists the places, for words without forms here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places_under: Vec<TextWordRef>,
    /// Forms with their places, in the order of the edition.
    pub forms: Vec<TextForm>,
    /// Texts cited by the forms.
    pub texts: Vec<TextInfo>,
}

/// A word of a related language or dialect that is linked to an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionalWord {
    /// Summary of the word's own entry.
    pub entry: EntrySummary,
    /// Meanings of the word itself. They can differ from those of the linked entry.
    pub senses: Vec<EntrySense>,
    /// Why the two words were linked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Runes of the headword, when a sourced rule covers all of its sounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runes: Option<WriteResponse>,
    /// Where the word stands.
    pub evidence: TextEvidence,
}

/// Evidence for an entry from one place, such as Gotland.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionalEvidence {
    /// Language code of the words.
    pub language: String,
    /// Display name of the language (for example `Old Gutnish`).
    pub language_name: String,
    /// Heading (for example `On Gotland`).
    pub place_label: String,
    /// Words from the place's texts.
    pub words: Vec<RegionalWord>,
    /// Inscriptions from the same place that carry the entry's word, with the carved spellings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carved_on: Option<CarvedOnSummary>,
}

/// A runic spelling attested as a separate Wiktionary headword and folded onto this entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunicSpellingInfo {
    /// Runic spelling text (for example `"ᛋᛏᛅᛁᚾ"`).
    pub runes: String,
    /// Source attribution for this runic spelling.
    pub source: SourceInfo,
}

/// Full entry record returned by [`crate::Core::entry`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryDetail {
    /// Stable entry identifier.
    pub id: String,
    /// Language code.
    pub language: String,
    /// Headword lemma without leading asterisk.
    pub lemma: String,
    /// Other spellings that find the entry in a search, in letters or in runes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_spellings: Vec<String>,
    /// Part of speech.
    pub pos: Pos,
    /// Optional affix classification.
    pub affix: Option<String>,
    /// Optional grammatical gender.
    pub gender: Option<Gender>,
    /// Optional inflection class identifier.
    pub class: Option<String>,
    /// Optional plain-English reason when no safe inflection table can be generated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_table_reason: Option<String>,
    /// Ordered senses.
    pub senses: Vec<EntrySense>,
    /// Etymology summary.
    pub etymology: EntryEtymologySummary,
    /// Resolved bidirectional links to entries in other loaded language packs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cross_links: Vec<CrossLinkInfo>,
    /// Evidence from a place with its own texts, such as Gotland, when such a pack is loaded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regional: Vec<RegionalEvidence>,
    /// Where the word stands, for entries from edited texts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_evidence: Option<TextEvidence>,
    /// Optional main rune rendering when `with_runes` is true.
    pub runes: Option<WriteResponse>,
    /// Runic spellings folded from separate Wiktionary entries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runic_spellings: Vec<RunicSpellingInfo>,
    /// Entry-level sources.
    pub sources: Vec<SourceInfo>,
    /// Entry-level review metadata.
    pub review: ReviewInfo,
    /// Epistemic status label.
    pub label: Label,
    /// Accepted inscription attestations when an inscriptions pack is loaded.
    #[serde(default)]
    pub attestations: Vec<Attestation>,
    /// Places in an attesting text with this spelling, for a language that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_text: Option<TextOccurrence>,
    /// Summary of carved Viking Age inscriptions for dictionary-attested entries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carved_on: Option<CarvedOnSummary>,
}

/// Response returned by [`crate::Core::entry`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryResponse {
    /// Exact entry found.
    Found(Box<EntryDetail>),
    /// Multiple entries match the supplied lemma.
    Ambiguous(Vec<EntrySummary>),
}

/// Single visited node in an etymology walk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EtymologyStepInfo {
    /// Entry summary at this step.
    pub entry: EntrySummary,
    /// Hop depth from root.
    pub depth: u8,
    /// Relation that reached this step.
    pub via_relation: Option<EtymologyRelation>,
    /// Optional prose etymology summary.
    pub text: Option<String>,
    /// Outgoing links from this entry.
    pub links: Vec<EtymologyLinkInfo>,
    /// Nested descendants of this entry.
    pub descendants: Vec<DescendantInfo>,
}

/// Bounded etymology walk response returned by [`crate::Core::etymology`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EtymologyResponse {
    /// Root entry summary.
    pub root: EntrySummary,
    /// Visited entries in deterministic BFS order.
    pub steps: Vec<EtymologyStepInfo>,
    /// Deduplicated cognate links across walked steps.
    pub cognates: Vec<EtymologyLinkInfo>,
    /// Root descendant tree.
    pub descendants: Vec<DescendantInfo>,
    /// Whether depth or node bounds stopped traversal early.
    pub truncated: bool,
    /// Whether a cycle was encountered.
    pub cycle_detected: bool,
    /// Epistemic status label for the root entry.
    pub label: Label,
}

/// Provenance of a stored paradigm form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormOrigin {
    /// Generated by Morphology.
    Generated,
    /// Produced by a curated override.
    Overridden,
    /// Imported from Wiktionary.
    Wiktionary,
    /// Supplied by curated data.
    Curated,
}
map_enum!(LexFormOrigin => FormOrigin { Generated, Overridden, Wiktionary, Curated });

/// How well a spelling in the text identifies the form it is shown with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TextFit {
    /// The spelling belongs to one word and one cell of its table.
    Exact,
    /// The spelling belongs to one word, but to several cells: the text does not show which one.
    SeveralCells,
    /// The spelling belongs to several words, so it does not attest any of them.
    SeveralWords,
}

/// Places where a text such as the Gothic Bible has a spelling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextOccurrence {
    /// Name of the text.
    pub text: String,
    /// The first verses with the spelling, in the order of the text (for example `Luke 2:35`).
    pub verses: Vec<String>,
    /// Number of verses with the spelling.
    pub places: u32,
    /// How well the spelling identifies the form.
    pub fit: TextFit,
}

/// The text behind the `in_text` fields of a response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextSource {
    /// Name of the text.
    pub name: String,
    /// Edition the spellings were taken from.
    pub edition: String,
    /// Address of the digital text.
    pub url: String,
}

/// Single inflected form inside a paradigm row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParadigmForm {
    /// Inflected form text.
    pub form: String,
    /// Optional spelling to write runes from when it differs from `form` (for example `ulfʀ`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runic_text: Option<String>,
    /// Origin of this form row.
    pub origin: FormOrigin,
    /// Precomputed rune keys for this form.
    pub rune_keys: Vec<String>,
    /// Epistemic status label.
    pub label: Label,
    /// Places in an attesting text with this spelling, for a language that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_text: Option<TextOccurrence>,
}

/// One inflectional slot row in a paradigm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParadigmRow {
    /// Canonical slot tag string (for example `Case=Dat|Number=Plur`).
    pub slot: String,
    /// Forms for this slot in display order.
    pub forms: Vec<ParadigmForm>,
}

/// Full paradigm response returned by [`crate::Core::paradigm`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParadigmResponse {
    /// Stable entry identifier.
    pub entry_id: String,
    /// Language code.
    pub language: String,
    /// Headword lemma.
    pub lemma: String,
    /// Part of speech.
    pub pos: Pos,
    /// Optional grammatical gender.
    pub gender: Option<Gender>,
    /// Optional inflection class identifier.
    pub class: Option<String>,
    /// Optional plain-English reason when no safe inflection table can be generated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_table_reason: Option<String>,
    /// Paradigm rows in canonical slot order.
    pub rows: Vec<ParadigmRow>,
    /// Where the forms stand, for entries from edited texts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_evidence: Option<TextEvidence>,
    /// Epistemic status label.
    pub label: Label,
    /// Inflected forms that the source lists without their place in the table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_forms: Vec<ParadigmForm>,
    /// The text behind the `in_text` fields, if any form has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<TextSource>,
}

/// Request for [`crate::Core::analyse`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyseRequest {
    /// Inflected surface form to analyse (at most 48 characters).
    pub form: String,
    /// Optional language code (defaults to `gem-pro`).
    pub language: Option<String>,
}

/// Where an analysis candidate came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisSource {
    /// Exact match from the lexicon pack's form index.
    Pack,
    /// Morphology analyser candidate whose lemma exists in the loaded pack.
    Analyser,
    /// Morphology analyser candidate with no matching lemma in the loaded pack.
    Guess,
}

/// Single morphological analysis candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisHit {
    /// Matched entry ID if known in the loaded pack.
    pub entry_id: Option<String>,
    /// Headword lemma without leading asterisk.
    pub lemma: String,
    /// Optional inflection class identifier.
    pub class: Option<String>,
    /// Universal Dependencies morphological slot string.
    pub slot: String,
    /// Provenance of this analysis.
    pub source: AnalysisSource,
    /// Deterministic integer ranking score.
    pub score: u32,
    /// Junction rule IDs undone by the analyser.
    pub undone_rules: Vec<String>,
    /// Epistemic status label.
    pub label: Label,
    /// Places in an attesting text with this spelling, for a language that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_text: Option<TextOccurrence>,
}

/// Morphological analysis response returned by [`crate::Core::analyse`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyseResponse {
    /// Requested surface form.
    pub form: String,
    /// Ranked candidate analyses.
    pub analyses: Vec<AnalysisHit>,
}

/// Request for [`crate::Core::write`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteRequest {
    /// Input text or stable entry ID (`lang/slug-n`).
    pub text_or_id: String,
    /// Optional morphological slot tag when `text_or_id` is an entry ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    /// Optional pairing identifier.
    pub pairing: Option<String>,
    /// Optional word separator override.
    pub separator: Option<Separator>,
    /// Optional writing direction override.
    pub direction: Option<Direction>,
    /// Maximum alternative renderings (`0..=16`).
    pub max_alternatives: u8,
    /// Whether to populate rewrite trace steps.
    pub trace: bool,
    /// Whether to join eligible adjacent rune pairs with U+200D.
    #[serde(default)]
    pub bindrunes: bool,
}

/// Rendered glyph tracing back to a script letter and input byte span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlyphInfo {
    /// Script letter identifier.
    pub letter: String,
    /// Primary Unicode character, if encoded.
    pub char: Option<char>,
    /// Optional variant shape identifier.
    pub variant: Option<String>,
    /// Input byte span.
    pub input_span: ErrorSpan,
}

/// Rule toggle distinguishing an alternative rendering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleToggleInfo {
    /// Toggled rule identifier.
    pub rule: String,
    /// Whether the rule was active.
    pub active: bool,
}

/// Alternative spelling produced by toggling optional rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlternativeInfo {
    /// Rendered Unicode runes.
    pub text: String,
    /// Standard Latin transliteration.
    pub transliteration: String,
    /// Rule toggles applied.
    pub toggled: Vec<RuleToggleInfo>,
}

/// Pipeline stage for a trace step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceStage {
    /// Normalisation stage.
    Normalise,
    /// Segmentation stage.
    Segment,
    /// Phonology rule stage.
    Phonology,
    /// Orthographic feature stage.
    Feature,
    /// Orthographic cluster stage.
    Cluster,
    /// Orthographic letter table stage.
    Letter,
    /// Orthographic separator stage.
    Separator,
}
map_enum!(AlphaStage => TraceStage { Normalise, Segment, Phonology, Feature, Cluster, Letter, Separator });

/// Single step in a deterministic write trace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceStepInfo {
    /// Pipeline stage.
    pub stage: TraceStage,
    /// Rule identifier.
    pub rule: String,
    /// Plain-English explanation.
    pub note: String,
    /// Representation before the rule fired.
    pub before: String,
    /// Representation after the rule fired.
    pub after: String,
    /// Input byte span.
    pub span: ErrorSpan,
}

/// Diagnostic warning classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningKind {
    /// Letter first attested later than the start of the profile period.
    UnattestedInPeriod,
    /// Letter has a disputed historical sound value.
    DisputedSoundValue,
    /// Input triggered a normalisation substitution.
    InputSubstitution,
    /// Rendered script shares Unicode code points with another variant and needs a font.
    FontRequired,
    /// Orthography rule fired with an explanatory note.
    RuleNote,
}
map_enum!(AlphaWarningKind => WarningKind { UnattestedInPeriod, DisputedSoundValue, InputSubstitution, FontRequired, RuleNote });

/// Non-fatal diagnostic warning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarningInfo {
    /// Warning classification.
    pub kind: WarningKind,
    /// Plain-English message.
    pub message: String,
    /// Related letter or rule ID, if any.
    pub subject: Option<String>,
    /// Related byte span, if any.
    pub span: Option<ErrorSpan>,
}

/// Profile ID and semantic version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileRefInfo {
    /// Profile identifier.
    pub id: String,
    /// Semantic version string.
    pub version: String,
}

/// Resolved pairing and profile versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingRefInfo {
    /// Pairing identifier.
    pub id: String,
    /// Phonology profile reference.
    pub phonology: ProfileRefInfo,
    /// Orthography profile reference.
    pub orthography: ProfileRefInfo,
    /// Transliteration profile reference.
    pub transliteration: ProfileRefInfo,
}

/// Explanatory basis metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BasisInfo {
    /// Basis classification.
    pub kind: BasisKind,
    /// Basis entry identifier.
    pub text_id: String,
    /// Plain-English basis text.
    pub text: String,
}

/// Additional runic script variant rendering (for example Younger Futhark variants).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantRendering {
    /// Pairing identifier (for example `non.younger-futhark.short-twig`).
    pub pairing_id: String,
    /// Script identifier (for example `younger-futhark.short-twig`).
    pub script_id: String,
    /// Display name of the script variant.
    pub script_name: String,
    /// Rendered Unicode runes.
    pub text: String,
    /// Standard Latin transliteration.
    pub transliteration: String,
}

/// Complete rune rendering response returned by [`crate::Core::write`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteResponse {
    /// Rendered Unicode runes.
    pub text: String,
    /// Standard Latin transliteration.
    pub transliteration: String,
    /// Resolved entry ID when `text_or_id` named a lexicon entry.
    pub entry_id: Option<String>,
    /// Rendered glyphs.
    pub glyphs: Vec<GlyphInfo>,
    /// Alternative spellings.
    pub alternatives: Vec<AlternativeInfo>,
    /// Script variants when writing an Old Norse entry ID without an explicit pairing override.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<VariantRendering>,
    /// Trace steps when requested.
    pub trace: Vec<TraceStepInfo>,
    /// Non-fatal warnings.
    pub warnings: Vec<WarningInfo>,
    /// Resolved pairing metadata.
    pub pairing: PairingRefInfo,
    /// Loaded Alphabet rule pack content version.
    pub rule_pack_version: String,
    /// Basis explanation.
    pub basis: BasisInfo,
    /// Writing direction hint.
    pub direction: Direction,
    /// Epistemic status label.
    pub label: Label,
}

/// Request for [`crate::Core::read`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadRequest {
    /// Runic input text.
    pub runes: String,
    /// Optional pairing identifier (defaults to `gem-pro.elder-futhark`).
    pub pairing: Option<String>,
    /// Maximum candidates per word (`0` uses default 20; maximum 50).
    pub max_candidates: u8,
}

/// Provenance tier of a candidate reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CandidateSourceKind {
    /// Exact inscription reading hit via rune key.
    RuneKeyInscription,
    /// Exact lemma hit via rune key.
    RuneKeyLemma,
    /// Exact inflected form hit via rune key.
    RuneKeyForm,
    /// Expanded candidate verified in the lexicon.
    Known,
    /// Unverified expansion candidate.
    Unknown,
}

/// Ranked candidate reading for a runic word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadCandidate {
    /// Candidate spelling in canonical notation.
    pub text: String,
    /// Matched lexicon entry ID, if any.
    pub entry_id: Option<String>,
    /// Optional gloss or morphological slot detail.
    pub detail: Option<String>,
    /// Provenance tier.
    pub source: CandidateSourceKind,
    /// Deterministic integer ranking score.
    pub score: u32,
    /// Rule IDs inverted to reach this candidate.
    pub assumptions: Vec<String>,
    /// Epistemic status label.
    pub label: Label,
    /// Places in an attesting text with this spelling, for a language that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_text: Option<TextOccurrence>,
}

/// Reading output for one word of runic input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadWord {
    /// Original runic slice.
    pub runes: String,
    /// Standard Latin transliteration.
    pub transliteration: String,
    /// Canonical rune key.
    pub rune_key: String,
    /// Ranked candidate readings.
    pub candidates: Vec<ReadCandidate>,
    /// Whether search budgets or `max_candidates` truncated results.
    pub truncated: bool,
}

/// Runic reading response returned by [`crate::Core::read`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadResponse {
    /// Full Latin transliteration.
    pub transliteration: String,
    /// Per-word ranked readings.
    pub words: Vec<ReadWord>,
    /// Non-fatal warnings.
    pub warnings: Vec<WarningInfo>,
    /// Resolved pairing metadata, if any.
    pub pairing: Option<PairingRefInfo>,
    /// Loaded Alphabet rule pack content version.
    pub rule_pack_version: String,
    /// Epistemic status label.
    pub label: Label,
}

/// Request for [`crate::Core::transliterate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslitRequest {
    /// Input runes or Latin transliteration text.
    pub text: String,
    /// Optional script identifier (defaults to `elder-futhark`).
    pub script: Option<String>,
    /// `false` maps runes to Latin; `true` maps Latin to runes.
    pub reverse: bool,
}

/// Transliteration response returned by [`crate::Core::transliterate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslitResponse {
    /// Target script identifier.
    pub script: String,
    /// Transliterated output text.
    pub output: String,
    /// Whether reverse transliteration was performed.
    pub reverse: bool,
    /// Loaded Alphabet rule pack content version.
    pub rule_pack_version: String,
}

/// Name record for a script letter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LetterNameSummary {
    /// Reconstructed, attested, or descriptive name string.
    pub name: String,
    /// Language tag (for example `gem-pro`, `non`, `ang`).
    pub language: String,
    /// Cited source key.
    pub source: String,
    /// Whether the name is uncertain.
    #[serde(default)]
    pub uncertain: bool,
    /// Whether this entry is a modern description rather than a historical rune name.
    #[serde(default)]
    pub description: bool,
}

/// Summary of a script letter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LetterSummary {
    /// Stable letter identifier.
    pub id: String,
    /// Primary Unicode character, if encoded.
    pub char: Option<String>,
    /// Standard Latin transliteration.
    pub translit: String,
    /// Sound IDs represented by this letter.
    pub sounds: Vec<String>,
    /// Optional aett group index.
    pub aett: Option<u8>,
    /// Whether the historical sound value is disputed.
    pub disputed: bool,
    /// Historical names and optional modern descriptions for this letter.
    #[serde(default)]
    pub names: Vec<LetterNameSummary>,
}

/// Summary of an available historical script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptSummary {
    /// Script identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Letters defined for the script.
    pub letters: Vec<LetterSummary>,
    /// Named historical row orders.
    pub row_orders: BTreeMap<String, Vec<String>>,
    /// Rule pack content version.
    pub rule_pack_version: String,
    /// Optional font notice for scripts without dedicated Unicode code points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_note: Option<String>,
}

/// Summary of a language-to-script pairing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingSummary {
    /// Pairing identifier.
    pub id: String,
    /// Phonology profile reference.
    pub phonology: ProfileRefInfo,
    /// Orthography profile reference.
    pub orthography: ProfileRefInfo,
    /// Transliteration profile reference.
    pub transliteration: ProfileRefInfo,
    /// Explanatory basis metadata.
    pub basis: BasisInfo,
    /// Default separator.
    pub default_separator: Separator,
    /// Default writing direction.
    pub default_direction: Direction,
    /// Default maximum alternatives.
    pub default_max_alternatives: u8,
}

/// Summary of an individual phonology, orthography, or transliteration profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileSummary {
    /// Profile identifier.
    pub id: String,
    /// Semantic version string.
    pub version: String,
    /// Target language or script identifier.
    pub target: String,
    /// Cited source keys.
    pub sources: Vec<String>,
    /// Optional shared rune-key namespace across orthography variants.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_family: Option<String>,
}

/// Combined pairings and profile summaries returned by [`crate::Core::profiles`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilesResponse {
    /// Loaded Alphabet rule pack content version.
    pub rule_pack_version: String,
    /// Language-to-script pairings.
    pub pairings: Vec<PairingSummary>,
    /// Phonology profiles.
    pub phonology: Vec<ProfileSummary>,
    /// Orthography profiles.
    pub orthography: Vec<ProfileSummary>,
    /// Transliteration profiles.
    pub transliteration: Vec<ProfileSummary>,
}

/// Whether an accepted attestation matches a whole word or an element of a compound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttestationKind {
    /// The attested token is the entry itself.
    Direct,
    /// The entry appears as an element inside a longer compound or name.
    Compound,
}

/// Source attribution block for inscription responses and pack metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionSourceInfo {
    /// Upstream database name.
    pub database: String,
    /// Upstream database version.
    pub version: String,
    /// Official archive filename.
    pub archive: String,
    /// Archive SHA-256 hex digest.
    pub sha256: String,
    /// Download date (`YYYY-MM-DD`).
    pub downloaded: String,
    /// Official upstream URL.
    pub url: String,
    /// Licence identifier string.
    pub licence: String,
    /// Required human-readable attribution line.
    pub attribution: String,
}

/// Source citation attached to an accepted inscription link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AttestationSource {
    /// Scandinavian Runic-text Database record.
    Rundata {
        /// Database label.
        database: String,
        /// Source file name.
        file: String,
        /// Rundata signum.
        signum: String,
    },
    /// English Wiktionary citation via Wiktextract and a Wurda lexicon release.
    Wiktionary {
        /// Page title.
        page: String,
        /// Canonical HTTPS URL.
        url: String,
        /// Dump date (`YYYY-MM-DD`).
        dump_date: String,
        /// Lexicon release version.
        lexicon_pack: String,
        /// Optional descendant term cited.
        term: Option<String>,
    },
    /// General external inscription corpus record (for example RunesDB.de).
    Corpus {
        /// Source database label.
        database: String,
        /// Optional source file or sub-dataset name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file: Option<String>,
        /// Scholarly signum.
        signum: String,
        /// Optional upstream record identifier.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Optional canonical upstream record URL.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
}

/// Geographic coordinates in decimal degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Coordinates {
    /// Latitude in decimal degrees.
    pub lat: f64,
    /// Longitude in decimal degrees.
    pub lon: f64,
}

impl Eq for Coordinates {}

/// Structured damage span on a line of transliteration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamageSpan {
    /// Damage category (`uncertain`, `supplied`, `lacuna`, `unreadable`).
    pub kind: String,
    /// Inclusive UTF-8 start byte offset in line text.
    pub start: usize,
    /// Exclusive UTF-8 end byte offset in line text.
    pub end: usize,
}

/// Line metadata inside an inscription section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionLineInfo {
    /// Zero-based line index within its section.
    pub index: u32,
    /// Verbatim transliteration line text.
    pub text: String,
    /// Optional cleaned reading string preserving uncertainty markers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleaned: Option<String>,
    /// Optional rendered runic line string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runes: Option<String>,
    /// Optional basis for `runes` (`rendering_of_reading`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runes_basis: Option<String>,
    /// Optional reason why `runes` is omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runes_reason: Option<String>,
    /// Structured damage spans on `text`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damage: Vec<DamageSpan>,
}

/// Section metadata inside an inscription detail response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionSectionInfo {
    /// Section label.
    pub label: String,
    /// Optional variant group identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_group: Option<String>,
    /// Period classification tag.
    pub period: String,
    /// Lines inside the section.
    pub lines: Vec<InscriptionLineInfo>,
}

/// One accepted runic attestation linking an inscription token to a lexicon entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attestation {
    /// Stable inscription identifier (slug of the signum).
    pub inscription_id: String,
    /// Display signum (for example `DR 207`).
    pub signum: String,
    /// Object type verbatim from the source database, if present.
    pub object_type: Option<String>,
    /// Object type verbatim in Swedish from Rundata, if present.
    pub object_type_sv: Option<String>,
    /// Plain-English object type translation, if present.
    pub object_type_en: Option<String>,
    /// Compact find place label (place, district, country).
    pub find_place: Option<String>,
    /// Dating string verbatim from the source database.
    pub dating: String,
    /// Token text as carved/transliterated verbatim in the source.
    pub token_raw: String,
    /// Normalised lowercase transliteration token, if available.
    pub token_normalised: Option<String>,
    /// Whether this hit is a whole word (`direct`) or inside a compound (`compound`).
    pub kind: AttestationKind,
    /// Full matched inscription word form.
    pub matched_form: String,
    /// Verbatim normalisation (`FORNSPR`), if available.
    pub reading: Option<String>,
    /// Verbatim English translation, if available.
    pub translation: Option<String>,
    /// Acceptance basis (`sources_agree` or `reviewed`).
    pub basis: String,
    /// Source citations backing this accepted link.
    pub sources: Vec<AttestationSource>,
    /// Corpus identifier of the pack owning this inscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus: Option<String>,
    /// Human-readable corpus label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus_label: Option<String>,
    /// Optional region/family label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region_label: Option<String>,
    /// Optional upstream record URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    /// Optional coarse period (`proto-norse`, `viking-age`, or `medieval`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
    /// Source and licence attribution of the pack owning this inscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<InscriptionSourceInfo>,
}

/// Response returned by `wurda attests`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttestsResponse {
    /// Stable entry ID.
    pub entry_id: String,
    /// Headword lemma without leading asterisk.
    pub lemma: String,
    /// Part of speech.
    pub pos: Pos,
    /// Short English gloss preview.
    pub gloss_preview: String,
    /// Epistemic status label.
    pub label: Label,
    /// Accepted attestations (direct hits first, then compounds).
    pub attestations: Vec<Attestation>,
    /// First loaded inscriptions source and required attribution block.
    pub source: InscriptionSourceInfo,
    /// All loaded inscriptions sources in deterministic order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<InscriptionSourceInfo>,
    /// Total distinct matching inscriptions (after filtering, before pagination).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_inscriptions: Option<u32>,
    /// Distinct matching Viking Age inscriptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viking_age_inscriptions: Option<u32>,
    /// Distinct matching medieval inscriptions (including Gotland medieval when loaded).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medieval_inscriptions: Option<u32>,
    /// Whether more inscriptions remain after this page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_more: Option<bool>,
    /// Offset to pass for the next page when `has_more` is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
    /// Plain-English note clarifying that counts reflect linked inscriptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count_note: Option<String>,
    /// Carved transliteration spellings with counts (`origin = "carved"`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carved_spellings: Vec<CarvedSpellingCount>,
    /// Rule-computed spelling and runes (`origin = "computed"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub computed_spelling: Option<ComputedSpelling>,
}

/// Optional filter and pagination parameters for `attests`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttestsQuery {
    /// Optional ISO-like country code filter (for example `SE`, `DK`, `NO`).
    #[serde(default)]
    pub country: Option<String>,
    /// Optional case-insensitive substring filter on district, municipality, parish, place, or region label.
    #[serde(default)]
    pub region: Option<String>,
    /// Optional period filter (`viking-age`, `medieval`, or exact corpus ID).
    #[serde(default)]
    pub period: Option<String>,
    /// Maximum number of distinct inscriptions to return.
    #[serde(default)]
    pub limit: Option<usize>,
    /// Zero-based offset into the deterministically sorted inscription list.
    #[serde(default)]
    pub offset: Option<usize>,
}

/// Frequency of one carved transliteration spelling in linked inscriptions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarvedSpellingCount {
    /// Lowercased carved spelling (normalised transliteration, falling back to raw token).
    pub spelling: String,
    /// Number of linked token occurrences with this carved spelling.
    pub count: u32,
    /// Always `"carved"`.
    pub origin: String,
}

/// Rule-computed spelling and runes for comparison against carved spellings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComputedSpelling {
    /// Dictionary headword or runic-key spelling used for rendering.
    pub text: String,
    /// Runes produced by the default pairing rules.
    pub runes: String,
    /// Pairing identifier used to compute `runes`.
    pub pairing: String,
    /// Always `"computed"`.
    pub origin: String,
}

/// Compact preview of one inscription linked to a dictionary-attested entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarvedOnSample {
    /// Stable inscription identifier.
    pub inscription_id: String,
    /// Display signum.
    pub signum: String,
    /// Compact find place label, if present.
    pub find_place: Option<String>,
    /// Country code, if present.
    pub country: Option<String>,
    /// Source dating string.
    pub dating: String,
    /// Carved token text.
    pub token_raw: String,
    /// Coarse historical period (`proto-norse`, `viking-age`, or `medieval`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
}

/// Summary of carved inscriptions shown on dictionary-attested entries, separate from the dictionary label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarvedOnSummary {
    /// Count of distinct linked inscriptions.
    pub count: u32,
    /// Distinct linked Viking Age inscriptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viking_age_count: Option<u32>,
    /// Distinct linked medieval inscriptions (including Gotland medieval when loaded).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medieval_count: Option<u32>,
    /// Plain-English note stating that the count reflects our links.
    pub count_note: String,
    /// First few linked inscriptions in deterministic order.
    pub sample: Vec<CarvedOnSample>,
    /// Top carved spellings with counts (`origin = "carved"`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carved_spellings: Vec<CarvedSpellingCount>,
    /// Rule-computed spelling and runes (`origin = "computed"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub computed_spelling: Option<ComputedSpelling>,
}

/// Find-place metadata for an inscription detail response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionFindPlace {
    /// Place name.
    pub place: Option<String>,
    /// Parish (*socken*).
    pub parish: Option<String>,
    /// District (*härad* or *fylke*).
    pub district: Option<String>,
    /// Municipality (*kommun*).
    pub municipality: Option<String>,
    /// Country code (`DK`, `NO`, `SE`, `DE`) or `None`.
    pub country: Option<String>,
    /// Optional geographic coordinates of the find spot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinates: Option<Coordinates>,
    /// `true` when provenance is unknown or bought on the art market.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_provenance: Option<bool>,
}

/// Object metadata for an inscription detail response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionObjectInfo {
    /// Object type verbatim from Rundata.
    pub object_type: Option<String>,
    /// Object type verbatim in Swedish from Rundata.
    pub object_type_sv: Option<String>,
    /// Plain-English object type translation.
    pub object_type_en: Option<String>,
    /// Material category verbatim from Rundata.
    pub material_type: Option<String>,
    /// Material category verbatim in Swedish from Rundata.
    pub material_type_sv: Option<String>,
    /// Plain-English material category translation.
    pub material_type_en: Option<String>,
    /// Specific material verbatim from Rundata.
    pub material: Option<String>,
    /// Specific material verbatim in Swedish from Rundata.
    pub material_sv: Option<String>,
    /// Plain-English material translation.
    pub material_en: Option<String>,
    /// Find place details.
    pub find_place: InscriptionFindPlace,
    /// Current museum or location.
    pub current_location: Option<String>,
    /// Whether the object is lost.
    pub lost: bool,
}

/// Dating metadata for an inscription detail response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionDatingInfo {
    /// Verbatim Rundata dating text.
    pub text: String,
    /// Period classification tag.
    pub period: String,
    /// Earliest stated year, if numeric.
    pub year_from: Option<i32>,
    /// Latest stated year, if numeric.
    pub year_to: Option<i32>,
}

/// Reading or translation entry for an inscription detail response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionReadingInfo {
    /// Reading kind (`fornspr`, `fvn`, `english`).
    pub kind: String,
    /// Language label.
    pub language_label: String,
    /// Verbatim reading or translation text.
    pub text: String,
    /// Rundata source file (`FORNSPR`, `FVN`, `ENGLISH`).
    pub source_file: String,
    /// Rundata signum.
    pub source_signum: String,
}

/// Accepted link attached to a token in an inscription detail response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionTokenLinkInfo {
    /// Stable lexicon entry ID.
    pub entry: String,
    /// Direct or compound link kind.
    pub kind: AttestationKind,
    /// Acceptance basis (`sources_agree` or `reviewed`).
    pub basis: String,
    /// Matched inscription word form.
    pub matched_form: String,
    /// Source citations.
    pub sources: Vec<AttestationSource>,
}

/// Token inside an inscription detail response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionTokenInfo {
    /// Zero-based token index.
    pub index: u32,
    /// Parent section label.
    pub section: String,
    /// Raw transliteration token text.
    pub raw: String,
    /// Normalised lowercase transliteration string, if convertible.
    pub normalised: Option<String>,
    /// Runes rendered via Alphabet from `normalised`, if convertible.
    pub runes: Option<String>,
    /// Accepted links only.
    pub links: Vec<InscriptionTokenLinkInfo>,
}

/// Full inscription record returned by [`crate::Core::inscription`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionDetail {
    /// Stable slug identifier (for example `dr-207`).
    pub id: String,
    /// Display signum (for example `DR 207`).
    pub signum: String,
    /// Full Rundata signum with flags (empty string for non-Rundata corpora).
    pub rundata_signum: String,
    /// Alternate signa listed by the source database.
    pub other_signa: Vec<String>,
    /// Object metadata.
    pub object: InscriptionObjectInfo,
    /// Dating metadata.
    pub dating: InscriptionDatingInfo,
    /// Full verbatim source transliteration.
    pub transliteration: String,
    /// Runes rendered via Alphabet for convertible sections, if available.
    pub runes: Option<String>,
    /// Verbatim normalisations, translations, and notes.
    pub readings: Vec<InscriptionReadingInfo>,
    /// Tokens with accepted links only.
    pub tokens: Vec<InscriptionTokenInfo>,
    /// Source and required attribution block for this inscription.
    pub source: InscriptionSourceInfo,
    /// Corpus identifier of the pack owning this inscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus: Option<String>,
    /// Human-readable corpus label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus_label: Option<String>,
    /// Optional region/family label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region_label: Option<String>,
    /// Optional upstream record identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    /// Optional canonical upstream record URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    /// Optional English object title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_en: Option<String>,
    /// Optional German object title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_de: Option<String>,
    /// Optional certainty note when zero or very few runes are certain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certainty_note: Option<String>,
    /// Parsed sections and lines with damage and rune metadata.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<InscriptionSectionInfo>,
    /// Additional objects sharing the queried scholarly signum.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_matches: Vec<InscriptionDetail>,
    /// Explicit rune variants named by the source (empty when unnamed; never inferred).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rune_variant: Vec<String>,
    /// Raw source rune-type text verbatim, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rune_types_raw: Option<String>,
    /// Note explaining how runes are rendered from the transliteration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runes_note: Option<String>,
    /// Optional reason why `runes` is omitted (for example `no_certain_runes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runes_reason: Option<String>,
}

/// One accepted runic attestation paired with full inscription context and highlight spans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AttestationContext {
    /// Core attestation metadata (flattened directly into JSON).
    #[serde(flatten)]
    pub attestation: Attestation,
    /// Full verbatim Rundata transliteration of the inscription.
    pub transliteration: String,
    /// Full runes rendered from the transliteration, if any rune can be read.
    pub runes: Option<String>,
    /// Optional reason why `runes` is omitted (for example `no_certain_runes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runes_reason: Option<String>,
    /// UTF-8 byte offset span of the attesting token inside `transliteration`.
    pub token_span: ErrorSpan,
    /// UTF-8 byte offset span of the attesting token inside `runes`, when convertible.
    pub token_runes_span: Option<ErrorSpan>,
}

/// Response returned by [`crate::Core::attests_full`] and `wurda attests --json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AttestsDetailResponse {
    /// Stable entry ID.
    pub entry_id: String,
    /// Headword lemma without leading asterisk.
    pub lemma: String,
    /// Part of speech.
    pub pos: Pos,
    /// Short English gloss preview.
    pub gloss_preview: String,
    /// Epistemic status label.
    pub label: Label,
    /// Accepted attestations with full inscription context (direct hits first, then compounds).
    pub attestations: Vec<AttestationContext>,
    /// First loaded inscriptions source and required attribution block.
    pub source: InscriptionSourceInfo,
    /// All loaded inscriptions sources in deterministic order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<InscriptionSourceInfo>,
    /// Total distinct matching inscriptions (after filtering, before pagination).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_inscriptions: Option<u32>,
    /// Distinct matching Viking Age inscriptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viking_age_inscriptions: Option<u32>,
    /// Distinct matching medieval inscriptions (including Gotland medieval when loaded).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medieval_inscriptions: Option<u32>,
    /// Whether more inscriptions remain after this page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_more: Option<bool>,
    /// Offset to pass for the next page when `has_more` is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
    /// Plain-English note clarifying that counts reflect linked inscriptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count_note: Option<String>,
    /// Carved transliteration spellings with counts (`origin = "carved"`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carved_spellings: Vec<CarvedSpellingCount>,
    /// Rule-computed spelling and runes (`origin = "computed"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub computed_spelling: Option<ComputedSpelling>,
}

/// Full entry record with inscription context on each attestation, returned by [`crate::Core::entry_full`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EntryDetailWithContext {
    /// Stable entry identifier.
    pub id: String,
    /// Language code.
    pub language: String,
    /// Headword lemma without leading asterisk.
    pub lemma: String,
    /// Other spellings that find the entry in a search, in letters or in runes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_spellings: Vec<String>,
    /// Part of speech.
    pub pos: Pos,
    /// Optional affix classification.
    pub affix: Option<String>,
    /// Optional grammatical gender.
    pub gender: Option<Gender>,
    /// Optional inflection class identifier.
    pub class: Option<String>,
    /// Optional plain-English reason when no safe inflection table can be generated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_table_reason: Option<String>,
    /// Ordered senses.
    pub senses: Vec<EntrySense>,
    /// Etymology summary.
    pub etymology: EntryEtymologySummary,
    /// Resolved bidirectional links to entries in other loaded language packs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cross_links: Vec<CrossLinkInfo>,
    /// Evidence from a place with its own texts, such as Gotland, when such a pack is loaded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regional: Vec<RegionalEvidence>,
    /// Where the word stands, for entries from edited texts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_evidence: Option<TextEvidence>,
    /// Optional main rune rendering when `with_runes` is true.
    pub runes: Option<WriteResponse>,
    /// Runic spellings folded from separate Wiktionary entries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runic_spellings: Vec<RunicSpellingInfo>,
    /// Entry-level sources.
    pub sources: Vec<SourceInfo>,
    /// Entry-level review metadata.
    pub review: ReviewInfo,
    /// Epistemic status label.
    pub label: Label,
    /// Accepted inscription attestations with full inscription context.
    #[serde(default)]
    pub attestations: Vec<AttestationContext>,
    /// Places in an attesting text with this spelling, for a language that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_text: Option<TextOccurrence>,
    /// Summary of carved Viking Age inscriptions for dictionary-attested entries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carved_on: Option<CarvedOnSummary>,
}

/// Response returned by [`crate::Core::entry_full`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum EntryResponseWithContext {
    /// Exact entry found.
    Found(Box<EntryDetailWithContext>),
    /// Multiple entries match the supplied lemma.
    Ambiguous(Vec<EntrySummary>),
}

/// Token inside an inscription detail response, paired with exact UTF-8 byte spans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct InscriptionTokenWithSpan {
    /// Base token fields (flattened directly into JSON).
    #[serde(flatten)]
    pub token: InscriptionTokenInfo,
    /// UTF-8 byte offset span inside the inscription's `transliteration`.
    pub span: ErrorSpan,
    /// UTF-8 byte offset span inside the inscription's `runes`, when convertible.
    pub runes_span: Option<ErrorSpan>,
}

/// Full inscription record with token spans, returned by [`crate::Core::inscription_full`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct InscriptionDetailWithSpans {
    /// Stable slug identifier (for example `dr-207`).
    pub id: String,
    /// Display signum (for example `DR 207`).
    pub signum: String,
    /// Full Rundata signum with flags (empty string for non-Rundata corpora).
    pub rundata_signum: String,
    /// Alternate signa listed by the source database.
    pub other_signa: Vec<String>,
    /// Object metadata.
    pub object: InscriptionObjectInfo,
    /// Dating metadata.
    pub dating: InscriptionDatingInfo,
    /// Full verbatim source transliteration.
    pub transliteration: String,
    /// Runes rendered via Alphabet for convertible sections, if available.
    pub runes: Option<String>,
    /// Verbatim normalisations, translations, and notes.
    pub readings: Vec<InscriptionReadingInfo>,
    /// Tokens with accepted links only and exact highlight spans.
    pub tokens: Vec<InscriptionTokenWithSpan>,
    /// Source and required attribution block for this inscription.
    pub source: InscriptionSourceInfo,
    /// Corpus identifier of the pack owning this inscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus: Option<String>,
    /// Human-readable corpus label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus_label: Option<String>,
    /// Optional region/family label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region_label: Option<String>,
    /// Optional upstream record identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    /// Optional canonical upstream record URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    /// Optional English object title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_en: Option<String>,
    /// Optional German object title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_de: Option<String>,
    /// Optional certainty note when zero or very few runes are certain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certainty_note: Option<String>,
    /// Parsed sections and lines with damage and rune metadata.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<InscriptionSectionInfo>,
    /// Additional objects sharing the queried scholarly signum.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_matches: Vec<InscriptionDetailWithSpans>,
    /// Explicit rune variants named by the source (empty when unnamed; never inferred).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rune_variant: Vec<String>,
    /// Raw source rune-type text verbatim, if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rune_types_raw: Option<String>,
    /// Note explaining how runes are rendered from the transliteration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runes_note: Option<String>,
    /// Optional reason why `runes` is omitted (for example `no_certain_runes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runes_reason: Option<String>,
}

/// Summary row for one inscription returned by [`crate::Core::inscriptions`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct InscriptionSummary {
    /// Stable slug identifier (for example `dr-207`).
    pub id: String,
    /// Display signum (for example `DR 207`).
    pub signum: String,
    /// Find place details.
    pub find_place: InscriptionFindPlace,
    /// Object type verbatim in Swedish from Rundata, if present.
    pub object_type_sv: Option<String>,
    /// Plain-English object type translation, if present.
    pub object_type_en: Option<String>,
    /// Dating metadata.
    pub dating: InscriptionDatingInfo,
    /// Full verbatim source transliteration.
    pub transliteration: String,
    /// Runes rendered from the transliteration, if any rune can be read.
    pub runes: Option<String>,
    /// Optional reason why `runes` is omitted (for example `no_certain_runes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runes_reason: Option<String>,
    /// Number of distinct dictionary entries linked by accepted token links.
    pub attests_count: u32,
    /// Explicit rune variants named by the source (empty when unnamed; never inferred).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rune_variant: Vec<String>,
    /// Corpus identifier of the pack owning this inscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus: Option<String>,
    /// Human-readable corpus label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus_label: Option<String>,
    /// Optional region/family label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region_label: Option<String>,
    /// Optional canonical upstream record URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    /// Optional English object title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_en: Option<String>,
    /// Optional German object title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_de: Option<String>,
    /// Source and licence attribution of the pack owning this inscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<InscriptionSourceInfo>,
}

/// Response returned by [`crate::Core::inscriptions`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct InscriptionsListResponse {
    /// All inscriptions stored across all loaded packs in deterministic order.
    pub inscriptions: Vec<InscriptionSummary>,
    /// First loaded inscriptions source and required attribution block.
    pub source: InscriptionSourceInfo,
    /// All loaded inscriptions sources in deterministic order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<InscriptionSourceInfo>,
}

/// Request for [`crate::Core::build_name`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameRequest {
    /// First element (stable entry ID, lemma with or without `*`, or bare attested form like `hlewa`).
    pub first: String,
    /// Second element (stable entry ID, lemma with or without `*`, or name-ending form).
    pub second: String,
    /// When `true`, produce a feminine name ending using attested forms or the female rule table.
    #[serde(default)]
    pub female: bool,
    /// Optional target language code (defaults to `gem-pro`).
    #[serde(default)]
    pub language: Option<String>,
    /// Optional orthography pairing ID used to spell the rebuilt name in runes.
    #[serde(default)]
    pub pairing: Option<String>,
}

impl NameRequest {
    /// Creates a new masculine name-building request with default language and pairing.
    pub fn new(first: impl Into<String>, second: impl Into<String>) -> Self {
        Self {
            first: first.into(),
            second: second.into(),
            female: false,
            language: None,
            pairing: None,
        }
    }
}

/// Epistemic label for a built dithematic personal name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameLabelKind {
    /// Attested in at least one runic inscription in the corpus.
    Attested,
    /// Reconstructed, with an existing Wiktionary given-name entry.
    Known,
    /// Reconstructed from attested elements only, with no recorded name entry.
    New,
    /// Reconstructed with at least one rule-guessed part (first-part form or female switch).
    Guessed,
}

/// Provenance of one part (first or second element) of a built name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NamePartOrigin {
    /// Derived from attested name data (Wiktionary given-name entry or inscription).
    Attested,
    /// Guessed by a data-driven rule in the Morphology table pack.
    Rule {
        /// Rule identifier applied.
        rule_id: String,
        /// Whether the rule carries weak empirical evidence.
        weak_evidence: bool,
    },
}

/// Evidence pointer justifying an attested name element form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NameEvidenceInfo {
    /// Wiktionary given-name entry ID.
    Entry {
        /// Stable lexicon entry ID.
        entry_id: String,
    },
    /// Runic inscription ID and token index.
    Inscription {
        /// Stable inscription ID.
        inscription_id: String,
        /// Human-readable signum (for example `DR 12`) when an inscriptions pack is loaded.
        signum: Option<String>,
        /// Zero-based token index in the inscription.
        token_index: u32,
    },
}

/// Metadata for one element used in a built name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameElementPartInfo {
    /// Stable lexicon entry ID.
    pub entry_id: String,
    /// Headword lemma without leading asterisk.
    pub lemma: String,
    /// Lowercase compounding stem (first) or name-ending lemma (second) used in the built name.
    pub form: String,
    /// Optional rule-derived stem variants (for example `hari` for `harjaz`).
    pub variants: Vec<String>,
    /// Preview of the element's first English gloss.
    pub gloss_preview: String,
    /// Whether this part came from attested data or a guessing rule.
    pub origin: NamePartOrigin,
    /// Evidence items supporting this attested element (empty for rule-guessed first elements).
    pub evidence: Vec<NameEvidenceInfo>,
}

/// Warning emitted when a rule-based first-part or female-ending form was used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameWarningInfo {
    /// Part that emitted the warning (`"first"` or `"second"`).
    pub part: String,
    /// Rule identifier responsible for the warning.
    pub rule_id: String,
    /// Plain-English warning naming the rule, supporting counts, and counter-examples.
    pub message: String,
}

/// Runic inscription citation for an attested personal name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttestedNameCitation {
    /// Stable inscription ID (for example `dr-12`).
    pub inscription_id: String,
    /// Display signum (for example `DR 12`).
    pub signum: String,
    /// Zero-based token index in the inscription.
    pub token_index: u32,
    /// Concise object description (type and material), if available.
    pub object: Option<String>,
    /// Concise find-place label, if available.
    pub find_place: Option<String>,
    /// Dating summary, if available.
    pub dating: Option<String>,
    /// Carved/normalised form from the inscription token (or `agreed_form` if no inscriptions pack).
    pub carved_form: String,
    /// Carved runic text from the inscription token (or Wiktionary runic form if no inscriptions pack).
    pub carved_runes: String,
    /// Runic `gmq-pro` descendant form recorded from Wiktionary.
    pub wiktionary_runic: String,
    /// Matching Wiktionary compound given-name entry ID, if any.
    pub wiktionary_entry_id: Option<String>,
}

/// Runic spelling and trace for a built name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameRunesInfo {
    /// Rendered Unicode runes.
    pub text: String,
    /// Standard Latin transliteration.
    pub transliteration: String,
    /// Resolved pairing and profile versions.
    pub pairing: PairingRefInfo,
    /// Loaded Alphabet rule pack content version.
    pub rule_pack_version: String,
    /// Pipeline trace steps.
    pub trace: Vec<TraceStepInfo>,
    /// Non-fatal Alphabet spelling warnings.
    pub warnings: Vec<WarningInfo>,
}

/// Complete response returned by [`crate::Core::build_name`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameResponse {
    /// Display form with initial capital (for example `Hlewagastiz`).
    pub name: String,
    /// Lowercase NFC nominative singular form.
    pub nominative: String,
    /// Target language code (for example `gem-pro`).
    pub language: String,
    /// Morphology inflection class ID (for example `noun.i.m`).
    pub class: String,
    /// Human-readable class label (for example `i-stem (like *gastiz)`).
    pub class_label: String,
    /// Grammatical gender of the built name.
    pub gender: Gender,
    /// Name label (`attested`, `known`, `new`, or `guessed`).
    pub label: NameLabelKind,
    /// Matching Wiktionary given-name entry ID, if known.
    pub wiktionary_entry_id: Option<String>,
    /// Attesting inscription citations (non-empty for `attested` names).
    pub inscriptions: Vec<AttestedNameCitation>,
    /// Carved form from the primary attesting inscription, if attested.
    pub carved_form: Option<String>,
    /// Carved runes from the primary attesting inscription, if attested.
    pub carved_runes: Option<String>,
    /// First element (prototheme) breakdown.
    pub first: NameElementPartInfo,
    /// Second element (deuterotheme) breakdown.
    pub second: NameElementPartInfo,
    /// Rule warnings for guessed first-part or female forms.
    pub warnings: Vec<NameWarningInfo>,
    /// Elder Futhark spelling and Alphabet trace for the built name.
    pub runes: NameRunesInfo,
    /// Full generated inflectional paradigm in canonical slot order.
    pub paradigm: Vec<ParadigmRow>,
    /// Required Rundata attribution line when inscription citations are present.
    pub inscriptions_attribution: Option<String>,
}

/// Attested first-element summary returned by [`crate::Core::name_elements`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameElementListItem {
    /// Stable lexicon entry ID.
    pub entry_id: String,
    /// Headword lemma without leading asterisk.
    pub lemma: String,
    /// Attested first-part compounding forms.
    pub forms: Vec<String>,
    /// Preview of the element's first English gloss.
    pub gloss_preview: String,
    /// Evidence items supporting this first element.
    pub evidence: Vec<NameEvidenceInfo>,
}

/// Attested second-element summary returned by [`crate::Core::name_elements`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameSecondElementListItem {
    /// Stable lexicon entry ID of the common noun or adjective.
    pub entry_id: String,
    /// Headword lemma of the common noun or adjective.
    pub lemma: String,
    /// Lowercase name-ending form used in dithematic names.
    pub ending_form: String,
    /// Morphology inflection class ID of the name ending.
    pub class: String,
    /// Grammatical gender of the name ending.
    pub gender: Gender,
    /// Optional attested feminine ending form.
    pub female_ending: Option<String>,
    /// Preview of the element's first English gloss.
    pub gloss_preview: String,
    /// Evidence items supporting this second element.
    pub evidence: Vec<NameEvidenceInfo>,
}

/// Response returned by [`crate::Core::name_elements`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameElementsResponse {
    /// Language tag (for example `gem-pro`).
    pub language: String,
    /// Pinned Wiktionary dump date (`YYYY-MM-DD`).
    pub dump_date: String,
    /// Inscriptions corpus release version referenced by attested names.
    pub inscriptions_release: String,
    /// Attested first elements sorted by lemma then entry ID.
    pub first_elements: Vec<NameElementListItem>,
    /// Attested second elements sorted by ending form then entry ID.
    pub second_elements: Vec<NameSecondElementListItem>,
    /// Required Rundata attribution line when inscription evidence is cited.
    pub inscriptions_attribution: Option<String>,
}

/// Pack update plan placeholder (arrives in MS3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatePlan {
    /// Release data version.
    pub data_version: String,
}

/// Installed pack confirmation placeholder (arrives in MS3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledPack {
    /// Installed pack data version.
    pub data_version: String,
}

/// Request for [`crate::Core::alliterate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlliterateRequest {
    /// Query word (does not need to exist in the lexicon).
    pub word: String,
    /// Optional target language code (defaults to `gem-pro`).
    pub language: Option<String>,
    /// Optional UD part-of-speech filter (empty matches all parts of speech).
    pub pos: Vec<Pos>,
    /// Maximum hits returned (`0` uses default `50`; max `1000`).
    pub limit: u16,
    /// Whether unstressed prefixes are skipped on query and candidates.
    pub prefix_skip: bool,
    /// Whether vowel staves must match the same base vowel or diphthong.
    pub same_vowel: bool,
    /// Whether Old Norse initial-`j` loss applies before vowels.
    pub norse: bool,
    /// Whether to include hits that share the query's root key (default `false`).
    #[serde(default)]
    pub same_root: bool,
}

impl AlliterateRequest {
    /// Creates a default alliteration request for `word`.
    pub fn new(word: impl Into<String>) -> Self {
        Self {
            word: word.into(),
            language: None,
            pos: Vec::new(),
            limit: crate::limits::DEFAULT_PROSODY_LIMIT,
            prefix_skip: true,
            same_vowel: false,
            norse: false,
            same_root: false,
        }
    }
}

/// Request for [`crate::Core::rhyme`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RhymeRequest {
    /// Query word (does not need to exist in the lexicon).
    pub word: String,
    /// Optional target language code (defaults to `gem-pro`).
    pub language: Option<String>,
    /// Optional UD part-of-speech filter (empty matches all parts of speech).
    pub pos: Vec<Pos>,
    /// Maximum hits returned (`0` uses default `50`; max `1000`).
    pub limit: u16,
    /// Whether unstressed prefixes are skipped on query and candidates.
    pub prefix_skip: bool,
    /// Whether to match *skothending* (half rhyme) instead of *aðalhending* (full rhyme).
    pub half: bool,
    /// Whether to ignore vowel length/circumflex and compare only the first coda consonant.
    pub loose: bool,
    /// Whether to include hits that share the query's root key (default `false`).
    #[serde(default)]
    pub same_root: bool,
}

impl RhymeRequest {
    /// Creates a default full-rhyme request for `word`.
    pub fn new(word: impl Into<String>) -> Self {
        Self {
            word: word.into(),
            language: None,
            pos: Vec::new(),
            limit: crate::limits::DEFAULT_PROSODY_LIMIT,
            prefix_skip: true,
            half: false,
            loose: false,
            same_root: false,
        }
    }
}

/// Extracted alliteration stave descriptor returned by [`crate::Core::alliterate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum StaveInfo {
    /// Vowel or diphthong stave with diacritics stripped.
    Vowel(String),
    /// Single consonant, mapped cluster stave, or self-alliterating cluster.
    Consonant(String),
}

/// Extracted rhyme nucleus and coda returned by [`crate::Core::rhyme`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RimeInfo {
    /// Stressed vowel or diphthong nucleus.
    pub nucleus: String,
    /// Post-vocalic consonant coda.
    pub coda: String,
}

/// Skaldic internal rhyme (*hending*) mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RhymeKindInfo {
    /// *Aðalhending*: same nucleus and same coda.
    Full,
    /// *Skothending*: same non-empty coda and different nucleus.
    Half,
}

/// One lexicon hit returned by [`crate::Core::alliterate`] or [`crate::Core::rhyme`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProsodyHit {
    /// Stable entry identifier.
    pub entry_id: String,
    /// Language code of the entry.
    pub language: String,
    /// Headword lemma string.
    pub lemma: String,
    /// Universal Dependencies part of speech.
    pub pos: Pos,
    /// Grammatical gender, if recorded.
    pub gender: Option<Gender>,
    /// Inflection class identifier, if recorded.
    pub class: Option<String>,
    /// Unstressed prefix skipped on this candidate, if any.
    pub skipped_prefix: Option<String>,
    /// Preview of the first English gloss.
    pub gloss_preview: String,
    /// Epistemic status label.
    pub label: Label,
}

/// Response returned by [`crate::Core::alliterate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlliterateResponse {
    /// Language code searched.
    pub language: String,
    /// Normalised stressed remainder of the query word.
    pub stressed: String,
    /// Unstressed prefix skipped on the query word, if any.
    pub skipped_prefix: Option<String>,
    /// Extracted stave used for matching.
    pub stave: StaveInfo,
    /// Matched lexicon entries sorted by folded lemma then entry ID.
    pub hits: Vec<ProsodyHit>,
    /// Total matching entries before limit truncation.
    pub total: usize,
    /// Whether `hits` was truncated by `limit`.
    pub truncated: bool,
    /// Number of matching same-root hits hidden when `same_root` is `false`.
    pub same_root_hidden: usize,
}

/// Response returned by [`crate::Core::rhyme`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RhymeResponse {
    /// Language code searched.
    pub language: String,
    /// Normalised stressed remainder of the query word.
    pub stressed: String,
    /// Unstressed prefix skipped on the query word, if any.
    pub skipped_prefix: Option<String>,
    /// Extracted rime used for matching.
    pub rime: RimeInfo,
    /// Rhyme mode (`full` or `half`).
    pub kind: RhymeKindInfo,
    /// Whether loose matching was enabled.
    pub loose: bool,
    /// Matched lexicon entries sorted by folded lemma then entry ID.
    pub hits: Vec<ProsodyHit>,
    /// Total matching entries before limit truncation.
    pub total: usize,
    /// Whether `hits` was truncated by `limit`.
    pub truncated: bool,
    /// Number of matching same-root hits hidden when `same_root` is `false`.
    pub same_root_hidden: usize,
}

/// Request payload for [`crate::Core::compare`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareRequest {
    /// Two to eight words (lemmas or stable entry IDs) to compare side by side.
    pub words: Vec<String>,
    /// Optional language filter applied when resolving lemmas.
    pub language: Option<String>,
}

/// Which subset of paradigm forms a compared word's case rows show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompareCaseScope {
    /// Singular noun, proper noun, or pronoun forms.
    Singular,
    /// Strong masculine singular adjective forms.
    StrongMasculineSingular,
}

/// Singular case forms for a compared word.
///
/// Forms carry no epistemic label because packs do not record per-form inscription links.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CompareCases {
    /// Which subset of forms is shown, or `None` when the word has no such forms.
    pub scope: Option<CompareCaseScope>,
    /// Nominative variants stored in the pack.
    pub nominative: Vec<String>,
    /// Accusative variants stored in the pack.
    pub accusative: Vec<String>,
    /// Genitive variants stored in the pack.
    pub genitive: Vec<String>,
    /// Dative variants stored in the pack.
    pub dative: Vec<String>,
}

/// Rhyme nucleus, coda, and lexicon rhyme count for a compared word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareRime {
    /// Stressed vowel or diphthong nucleus.
    pub nucleus: String,
    /// Post-vocalic consonant coda.
    pub coda: String,
    /// Total number of other lexicon entries that share this full rhyme.
    pub total: usize,
}

/// One accepted inscription attestation summary for a compared word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareAttestation {
    /// Stable inscription identifier.
    pub inscription_id: String,
    /// Human-readable Rundata signum.
    pub signum: String,
    /// Form as inscribed (or full compound text for compound links).
    pub form: String,
    /// Whether the link is direct or part of a compound.
    pub kind: AttestationKind,
}

/// Side-by-side comparison data for one resolved word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareWord {
    /// Stable entry identifier.
    pub entry_id: String,
    /// Language code of the entry.
    pub language: String,
    /// Headword lemma string.
    pub lemma: String,
    /// Epistemic status label for the word as a whole.
    pub label: Label,
    /// Runic rendering of the lemma, if a pairing exists for the language.
    pub runes: Option<String>,
    /// Number of rune glyphs in `runes` (excluding separators and spaces).
    pub rune_count: usize,
    /// First English meaning, or the first meaning named by its language when none is English.
    pub meaning: String,
    /// Universal Dependencies part of speech.
    pub pos: Pos,
    /// Grammatical gender, if recorded.
    pub gender: Option<Gender>,
    /// Inflection class identifier, if recorded.
    pub class: Option<String>,
    /// Extracted alliteration stave, if available. Empty for a language without verse rules.
    pub stave: Option<StaveInfo>,
    /// Extracted full rhyme rime and lexicon total, if available.
    pub rime: Option<CompareRime>,
    /// Accepted inscription attestations for this entry.
    pub attestations: Vec<CompareAttestation>,
    /// Singular case forms (or empty when the word has none).
    pub cases: CompareCases,
}

/// Group of two or more compared words that alliterate with each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareAlliterationGroup {
    /// Shared consonant stave, or `"vowel"` for any vowel group.
    pub stave: String,
    /// Whether the group alliterates on vowels.
    pub is_vowel: bool,
    /// Entry IDs in input order.
    pub entry_ids: Vec<String>,
}

/// Group of two or more compared words that share a full rhyme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareRhymeGroup {
    /// Shared rhyme nucleus and coda.
    pub rime: RimeInfo,
    /// Entry IDs in input order.
    pub entry_ids: Vec<String>,
}

/// Ambiguity details returned when a compared lemma matches multiple entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareAmbiguous {
    /// The input word that matched more than one entry.
    pub word: String,
    /// Candidate entry summaries matching `word`.
    pub candidates: Vec<EntrySummary>,
}

/// Comparison table payload returned when every word resolved uniquely.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareResult {
    /// Compared words in the exact order requested.
    pub words: Vec<CompareWord>,
    /// Groups of two or more compared words that alliterate together.
    pub alliteration_groups: Vec<CompareAlliterationGroup>,
    /// Groups of two or more compared words that rhyme together.
    pub rhyme_groups: Vec<CompareRhymeGroup>,
    /// First loaded inscriptions source metadata and attribution, when loaded.
    pub inscriptions_source: Option<InscriptionSourceInfo>,
    /// All loaded inscriptions sources in deterministic order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inscriptions_sources: Vec<InscriptionSourceInfo>,
}

/// Response returned by [`crate::Core::compare`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompareResponse {
    /// Every requested word resolved to a unique entry.
    Compared(Box<CompareResult>),
    /// One input lemma matched multiple entries.
    Ambiguous(CompareAmbiguous),
}

/// Optional explicit stress override supplied for a verse word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetreStressMark {
    /// Force the word to be treated as stressed.
    Stressed,
    /// Force the word to be treated as unstressed.
    Unstressed,
}

/// One word supplied in the structured `words` input to [`crate::Core::metre`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreWordInput {
    /// Surface word form in normalised spelling.
    pub form: String,
    /// Optional stable lexicon entry ID (kept empty for names or unknown words).
    #[serde(default)]
    pub entry_id: Option<String>,
    /// Optional manual stress override.
    #[serde(default)]
    pub stress: Option<MetreStressMark>,
    /// Insert an explicit line break after this word.
    #[serde(default)]
    pub line_break_after: bool,
}

/// Request payload for [`crate::Core::metre`].
///
/// Provide exactly one of `text`, `words`, or `inscription`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MetreRequest {
    /// Language code (`gem-pro`, `non` or `ang`; defaults to `gem-pro`).
    #[serde(default)]
    pub language: Option<String>,
    /// Optional single metre ID to check; omitted checks every loaded metre.
    #[serde(default)]
    pub metre: Option<String>,
    /// Plain text input with optional newline or ` / ` line breaks.
    #[serde(default)]
    pub text: Option<String>,
    /// Ordered word forms with optional entry IDs and line breaks.
    #[serde(default)]
    pub words: Option<Vec<MetreWordInput>>,
    /// Released inscription ID or signum (requires a loaded inscriptions pack).
    #[serde(default)]
    pub inscription: Option<String>,
    /// Optional section label (for example `§AP` or `§C`) when checking an inscription.
    #[serde(default)]
    pub section: Option<String>,
}

/// Whether checked text is a user composition or a released inscription reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetreSourceKind {
    /// User-supplied text or word list (never called attested).
    Composition,
    /// Reading taken from a released inscription record.
    Inscription,
}

/// Citation metadata when checking a released inscription record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreInscriptionCitation {
    /// Stable inscription ID.
    pub id: String,
    /// Display signum (for example `DR 12`).
    pub signum: String,
    /// Full Rundata signum with flags.
    pub rundata_signum: String,
    /// Selected section label, if applicable.
    #[serde(default)]
    pub section: Option<String>,
    /// Reading kind (`fornspr`, `fvn`, or `transliteration`).
    pub reading_kind: String,
    /// Required Rundata attribution line.
    pub attribution: String,
}

/// Provenance label for a verse metre check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreSource {
    /// Source category (`composition` or `inscription`).
    pub kind: MetreSourceKind,
    /// Human-readable source label.
    pub label: String,
    /// Inscription citation details when `kind == MetreSourceKind::Inscription`.
    #[serde(default)]
    pub inscription: Option<MetreInscriptionCitation>,
}

/// Four-valued metre verdict (no single numeric score is returned anywhere).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetreVerdict {
    /// All required rules pass (assumptions may still be listed).
    Fits,
    /// Minor or historically attested deviations only.
    Close,
    /// Core required rules fail.
    DoesNotFit,
    /// Insufficient input or exhausted search budget prevents a verdict.
    CannotTell,
}

/// Whether a metre belongs to the checked language's historical period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetreUsage {
    /// Native to the language's historical period.
    PeriodForm,
    /// Later Norse metre applied to an earlier language.
    ModernUse,
}

/// Source of line breaks used during checking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetreDivision {
    /// Line breaks were supplied by the caller.
    Given,
    /// Line breaks were selected automatically within the search budget.
    ChosenByWurda,
}

/// Structural role of one line in a checked stanza.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetreLineRole {
    /// First half-line or odd line.
    OnVerse,
    /// Second half-line or even line carrying the head stave.
    OffVerse,
    /// Independent self-alliterating full line.
    FullLine,
}

/// Outcome status of one rule check on a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetreRuleStatus {
    /// Rule passed.
    Pass,
    /// Rule failed.
    Miss,
    /// Rule was not judged (for example rhythm on early runic texts).
    Unknown,
}

/// Explicit assumption or note recorded during checking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreAssumption {
    /// Optional 0-based line index where the note applies.
    #[serde(default)]
    pub line_index: Option<usize>,
    /// Stable machine-readable code.
    pub code: String,
    /// Plain-English explanation.
    pub detail: String,
}

/// One alliterating stave occurrence inside a checked line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreStave {
    /// 0-based word index within the line.
    pub word_index: usize,
    /// Surface word text.
    pub word: String,
    /// Normalised stave value (for example `h`, `st`, `vowel:a`).
    pub stave: String,
    /// True if this word carries the head stave (*höfuðstafr*).
    pub is_head_stave: bool,
    /// True if a normally unstressed word was promoted to carry this stave.
    pub promoted: bool,
}

/// One internal rhyme (*hending*) pair inside a checked line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreRhyme {
    /// Full or half rhyme.
    pub kind: RhymeKindInfo,
    /// 0-based index of the first word.
    pub first_word_index: usize,
    /// First word text.
    pub first_word: String,
    /// First rhyming syllable index inside the word.
    pub first_syllable: usize,
    /// Matched vowel+coda snippet for the first syllable.
    pub first_segment: String,
    /// 0-based index of the second word.
    pub second_word_index: usize,
    /// Second word text.
    pub second_word: String,
    /// Second rhyming syllable index inside the word.
    pub second_syllable: usize,
    /// Matched vowel+coda snippet for the second syllable.
    pub second_segment: String,
    /// Whether the second rhyming syllable sits on the penultimate syllable.
    pub second_is_penultimate: bool,
    /// True when matched using an early skaldic vowel equivalence (such as `a` : `ǫ`).
    pub used_vowel_equivalence: bool,
}

/// Individual rule check outcome for a line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreRuleOutcome {
    /// Rule category (`alliteration`, `positions`, `stresses`, `cadence`, or `rhyme`).
    pub rule: String,
    /// Pass, miss, or unknown.
    pub status: MetreRuleStatus,
    /// Stable reason code.
    pub reason_code: String,
    /// Plain-English explanation.
    pub detail: String,
    /// Scholarly source citation.
    pub source: String,
}

/// Detailed metre analysis for one line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreLine {
    /// 0-based line index.
    pub index: usize,
    /// Structural role assigned to the line.
    pub role: MetreLineRole,
    /// Words assigned to the line.
    pub words: Vec<String>,
    /// Raw syllable count before resolution or enclitic merging.
    pub raw_syllables: usize,
    /// Position count after resolution and enclitic merging.
    pub resolved_syllables: usize,
    /// Indices of words treated as stressed.
    pub stressed_words: Vec<usize>,
    /// Alliterating staves participating in this line.
    pub staves: Vec<MetreStave>,
    /// Head stave of this line, if off-verse.
    #[serde(default)]
    pub head_stave: Option<String>,
    /// Internal rhyme pairs found on this line.
    pub rhymes: Vec<MetreRhyme>,
    /// Individual rule outcomes for this line.
    pub rules: Vec<MetreRuleOutcome>,
}

/// Result for one metre checked against the input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreCheckItem {
    /// Metre ID (for example `drottkvaett`).
    pub metre_id: String,
    /// Display name.
    pub metre_name: String,
    /// Period classification label.
    pub usage: MetreUsage,
    /// Human-readable usage note when `usage == MetreUsage::ModernUse`.
    #[serde(default)]
    pub usage_note: Option<String>,
    /// Four-valued verdict.
    pub verdict: MetreVerdict,
    /// True when the input is shorter than a complete stanza.
    pub fragment: bool,
    /// Whether line breaks were supplied or chosen automatically.
    pub division: MetreDivision,
    /// Number of equally good divisions found when chosen automatically.
    pub equally_good_divisions: usize,
    /// Explicit assumptions and notes recorded during checking.
    pub assumptions: Vec<MetreAssumption>,
    /// Per-line analysis results.
    pub lines: Vec<MetreLine>,
}

/// Suggested CLI command to repair a failed stave or rhyme in a Proto-Germanic line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreSuggestion {
    /// 0-based line index where the rule failed.
    pub line_index: usize,
    /// Missing stave value, if applicable.
    #[serde(default)]
    pub stave: Option<String>,
    /// Rule kind (`alliteration` or `rhyme`).
    pub missing_kind: String,
    /// Seed word used in the suggested command.
    #[serde(default)]
    pub word: Option<String>,
    /// Ready-to-run `wurda alliterate` or `wurda rhyme` command.
    pub command: String,
    /// Plain-English explanation.
    pub reason: String,
}

/// Complete response returned by [`crate::Core::metre`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreResponse {
    /// Provenance metadata (`composition` or `inscription`).
    pub source: MetreSource,
    /// Language code checked.
    pub language: String,
    /// Prosody rule pack content version used.
    pub rule_pack_version: String,
    /// Proto-Germanic words not found during lexicon lookup.
    pub not_found_words: Vec<String>,
    /// Actionable `wurda alliterate` / `wurda rhyme` hints for failed `gem-pro` lines.
    pub suggestions: Vec<MetreSuggestion>,
    /// Metre results ordered with period forms first, then modern-use later Norse metres.
    pub metres: Vec<MetreCheckItem>,
}

/// Summary metadata for one loaded metre definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreListItem {
    /// Metre ID.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Plain-English description.
    pub description: String,
    /// Historical period string (`proto_germanic` or `old_norse`).
    pub period: String,
    /// Native language codes.
    pub native_languages: Vec<String>,
    /// Expected stanza line count.
    pub stanza_lines: u16,
    /// Rule sources.
    pub sources: Vec<String>,
}

/// Response returned by [`crate::Core::metres`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetreListResponse {
    /// Prosody rule pack content version used.
    pub rule_pack_version: String,
    /// Loaded metre definitions sorted by ID.
    pub metres: Vec<MetreListItem>,
}

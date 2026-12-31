//! Core immutable SDK facade and pack/engine lifecycle.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use wurda_alphabet::{Alphabet, PairingInfo, ScriptInfo};
use wurda_lexicon::Pack;
use wurda_morphology::Morphology;
use wurda_prosody::{BUILTIN_RULE_PACK, Prosody, decode_rule_pack};

use crate::adapter::LoadedPack;
use crate::compare_ops;
use crate::errors::{ErrorCode, ErrorDetails, WurdaError};
use crate::inscriptions::{
    InscriptionsPack, InscriptionsSourceMeta, PackedInscription, PackedToken, PackedTokenLink,
};
use crate::languages::language_settings;
use crate::limits::{DEFAULT_PAIRING, DEFAULT_SCRIPT};
use crate::metre_ops;
use crate::names_ops;
use crate::ops;
use crate::prosody_ops;
use crate::types::{
    AlliterateRequest, AlliterateResponse, AnalyseRequest, AnalyseResponse, Attestation,
    AttestsDetailResponse, AttestsQuery, AttestsResponse, BasisInfo, CompareRequest,
    CompareResponse, CoreConfig, CoreInfo, EntryRequest, EntryResponse, EntryResponseWithContext,
    EtymologyResponse, InscriptionDetail, InscriptionDetailWithSpans, InscriptionSourceInfo,
    InscriptionsCountsSummary, InscriptionsListResponse, InscriptionsPackSummary, InstalledPack,
    LetterSummary, MetreListResponse, MetreRequest, MetreResponse, NameElementsResponse,
    NameRequest, NameResponse, PackCountsSummary, PackSourceSummary, PackSummary, PairingRefInfo,
    PairingSummary, ParadigmResponse, ProfileRefInfo, ProfileSummary, ProfilesResponse,
    ReadRequest, ReadResponse, RhymeRequest, RhymeResponse, ScriptSummary, SearchRequest,
    SearchResponse, TranslitRequest, TranslitResponse, UpdatePlan, WriteRequest, WriteResponse,
};

type UnstressedWordsMap = BTreeMap<String, BTreeSet<String>>;

static BUILTIN_UNSTRESSED_WORDS: OnceLock<Arc<UnstressedWordsMap>> = OnceLock::new();

fn extract_unstressed_words(bytes: &[u8]) -> Result<UnstressedWordsMap, WurdaError> {
    let decoded = decode_rule_pack(bytes)?;
    let mut out = UnstressedWordsMap::new();
    for lang in decoded.payload.languages {
        let mut words = BTreeSet::new();
        for group in lang.unstressed_word_groups {
            for word in group.words {
                words.insert(word);
            }
        }
        out.insert(lang.language, words);
    }
    Ok(out)
}

#[derive(Debug)]
pub(crate) struct CoreInner {
    pub(crate) alphabet: Alphabet,
    pub(crate) morphology: Morphology,
    pub(crate) prosody: Prosody,
    pub(crate) unstressed_words: Arc<UnstressedWordsMap>,
    pub(crate) packs: Vec<LoadedPack>,
    pub(crate) inscriptions: Vec<InscriptionsPack>,
    pub(crate) rune_lore: Option<crate::rune_lore::RuneLorePack>,
    pub(crate) lang_to_pack: BTreeMap<String, usize>,
    pub(crate) warnings: Vec<String>,
}

impl CoreInner {
    pub(crate) fn primary_inscriptions_version(&self) -> Option<&str> {
        self.inscriptions
            .first()
            .map(|ip| ip.meta().data_version.as_str())
    }

    pub(crate) fn all_inscription_sources(&self) -> Vec<InscriptionSourceInfo> {
        self.inscriptions
            .iter()
            .map(|ip| map_inscription_source(&ip.meta().source))
            .collect()
    }

    pub(crate) fn find_inscriptions_all(
        &self,
        query: &str,
    ) -> Vec<(&InscriptionsPack, &PackedInscription)> {
        let mut exact_id_hits = Vec::new();
        let mut signum_hits = Vec::new();
        let norm = query
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        for ip in &self.inscriptions {
            for ins in ip.find_all(query) {
                if ins.id.eq_ignore_ascii_case(&norm) {
                    exact_id_hits.push((ip, ins));
                } else {
                    signum_hits.push((ip, ins));
                }
            }
        }
        if !exact_id_hits.is_empty() {
            exact_id_hits
        } else {
            signum_hits
        }
    }

    pub(crate) fn find_inscription_first(
        &self,
        query: &str,
    ) -> Option<(&InscriptionsPack, &PackedInscription)> {
        self.find_inscriptions_all(query).into_iter().next()
    }

    pub(crate) fn links_for_entry_all(
        &self,
        entry_id: &str,
    ) -> Vec<(
        &InscriptionsPack,
        &PackedInscription,
        &PackedToken,
        &PackedTokenLink,
    )> {
        let mut out = Vec::new();
        for ip in &self.inscriptions {
            for (ins, tok, link) in ip.links_for_entry(entry_id) {
                out.push((ip, ins, tok, link));
            }
        }
        // Keep direct hits before compound hits across all loaded packs, then order deterministically.
        out.sort_by(|(_, ia, ta, la), (_, ib, tb, lb)| {
            let rank = |k: &str| if k == "direct" { 0u8 } else { 1u8 };
            rank(&la.kind)
                .cmp(&rank(&lb.kind))
                .then_with(|| ia.corpus.cmp(&ib.corpus))
                .then_with(|| ia.signum.cmp(&ib.signum))
                .then_with(|| ia.id.cmp(&ib.id))
                .then_with(|| ta.index.cmp(&tb.index))
        });
        out
    }

    pub(crate) fn is_entry_attested_any(&self, entry_id: &str) -> bool {
        self.inscriptions.iter().any(|ip| ip.is_attested(entry_id))
    }

    pub(crate) fn by_rune_key_all(
        &self,
        rune_key: &str,
    ) -> Vec<(&InscriptionsPack, &PackedInscription, &PackedToken)> {
        let mut out = Vec::new();
        for ip in &self.inscriptions {
            for (ins, tok) in ip.by_rune_key(rune_key) {
                out.push((ip, ins, tok));
            }
        }
        out
    }
}

/// Immutable, cheap-to-clone, thread-safe SDK entry point.
#[derive(Debug, Clone)]
pub struct Core {
    inner: Arc<CoreInner>,
}

impl Core {
    /// Opens a `Core` from lexicon packs and optional custom rule/table packs.
    pub fn open(config: CoreConfig) -> Result<Self, WurdaError> {
        let alphabet = match config.alphabet_rules {
            Some(bytes) => Alphabet::from_rule_pack(&bytes)?,
            None => Alphabet::builtin().clone(),
        };
        let morphology = match config.morphology_tables {
            Some(bytes) => Morphology::from_table_pack(&bytes)?,
            None => Morphology::builtin().clone(),
        };
        let (prosody, unstressed_words) = match config.prosody_rules {
            Some(bytes) => {
                let prosody = Prosody::from_rule_pack(&bytes)?;
                let words = Arc::new(extract_unstressed_words(&bytes)?);
                (prosody, words)
            }
            None => {
                let words = Arc::clone(BUILTIN_UNSTRESSED_WORDS.get_or_init(|| {
                    Arc::new(
                        extract_unstressed_words(BUILTIN_RULE_PACK)
                            .expect("valid built-in prosody rule pack"),
                    )
                }));
                (Prosody::builtin().clone(), words)
            }
        };

        let mut packs = Vec::with_capacity(config.packs.len());
        let mut lang_to_pack = BTreeMap::new();
        let mut warnings = Vec::new();

        for bytes in config.packs {
            if config.verify_packs {
                Pack::verify_bytes(&bytes)?;
            }
            let pack = Pack::open(bytes)?;

            let pack_idx = packs.len();
            let meta = pack.meta();
            for lang in &meta.languages {
                if lang_to_pack.insert(lang.clone(), pack_idx).is_some() {
                    return Err(WurdaError::duplicate_language(lang));
                }
            }

            let mut disabled_runekeys = BTreeSet::new();
            for (pairing_id, &pack_major) in &meta.orthography_majors {
                let Some(pairing) = alphabet.pairings().iter().find(|p| &p.id == pairing_id) else {
                    warnings.push(format!(
                        "pack '{}' rune keys reference unknown pairing '{}' (orthography major {}); reading will fall back to expansion",
                        meta.data_version, pairing_id, pack_major
                    ));
                    continue;
                };
                let loaded_major = pairing
                    .orthography
                    .version
                    .split('.')
                    .next()
                    .and_then(|s| s.parse::<u16>().ok());
                if loaded_major != Some(pack_major) {
                    let loaded_str = loaded_major
                        .map(|m| m.to_string())
                        .unwrap_or_else(|| pairing.orthography.version.clone());
                    warnings.push(format!(
                        "pack '{}' rune keys for '{}' used orthography major {}, but loaded rule pack has {}; reading will fall back to expansion",
                        meta.data_version, pairing_id, pack_major, loaded_str
                    ));
                    let key_ns = alphabet
                        .orthography_profiles()
                        .iter()
                        .find(|o| o.id == pairing.orthography.id)
                        .map_or(pairing.orthography.id.as_str(), |o| o.key_namespace());
                    disabled_runekeys.insert((key_ns.to_owned(), loaded_str));
                }
            }

            packs.push(LoadedPack {
                pack,
                disabled_runekeys,
            });
        }

        let mut raw_inscriptions = Vec::new();
        if let Some(bytes) = config.inscriptions_pack {
            raw_inscriptions.push(bytes);
        }
        raw_inscriptions.extend(config.inscriptions_packs);

        let mut inscriptions = Vec::with_capacity(raw_inscriptions.len());
        let mut seen_corpora = BTreeSet::new();
        for bytes in raw_inscriptions {
            if config.verify_packs {
                InscriptionsPack::verify_bytes(&bytes)?;
            }
            let ip = InscriptionsPack::open(bytes)?;
            let corpus_id = ip.meta().corpus_id.clone();
            if !seen_corpora.insert(corpus_id.clone()) {
                return Err(WurdaError::new(
                    ErrorCode::Pack,
                    format!("duplicate inscriptions corpus '{corpus_id}' loaded"),
                    ErrorDetails {
                        pack_code: Some("pack_duplicate_corpus".to_owned()),
                        ..ErrorDetails::default()
                    },
                ));
            }
            inscriptions.push(ip);
        }
        // Order deterministically with Scandinavia first so pack load order never changes output.
        let order = crate::ops::sort_indices(inscriptions.len(), &|ia, ib| {
            let (a, b) = (inscriptions[ia].meta(), inscriptions[ib].meta());
            (a.corpus_id != crate::inscriptions::DEFAULT_V1_CORPUS_ID)
                .cmp(&(b.corpus_id != crate::inscriptions::DEFAULT_V1_CORPUS_ID))
                .then_with(|| a.corpus_id.cmp(&b.corpus_id))
                .then_with(|| a.data_version.cmp(&b.data_version))
                .then_with(|| a.source.database.cmp(&b.source.database))
        });
        let inscriptions = crate::ops::reorder_by_indices(inscriptions, &order);

        let rune_lore = match config.rune_lore_pack {
            Some(bytes) => Some(crate::rune_lore::RuneLorePack::open(bytes)?),
            None => None,
        };

        Ok(Self {
            inner: Arc::new(CoreInner {
                alphabet,
                morphology,
                prosody,
                unstressed_words,
                packs,
                inscriptions,
                rune_lore,
                lang_to_pack,
                warnings,
            }),
        })
    }

    /// Opens a `Core` using the built-in Alphabet, Morphology, and Prosody packs.
    pub fn open_builtin(packs: Vec<Arc<[u8]>>, verify_packs: bool) -> Result<Self, WurdaError> {
        Self::open(CoreConfig {
            packs,
            alphabet_rules: None,
            morphology_tables: None,
            prosody_rules: None,
            inscriptions_pack: None,
            inscriptions_packs: Vec::new(),
            rune_lore_pack: None,
            verify_packs,
        })
    }

    /// Reports engine versions, loaded packs, licences, attribution, and warnings.
    pub fn info(&self) -> CoreInfo {
        let mut pack_summaries = Vec::with_capacity(self.inner.packs.len());
        let mut licence_set = BTreeSet::new();
        let mut attribution_set = BTreeSet::new();
        let mut attribution = Vec::new();

        for loaded in &self.inner.packs {
            let meta = loaded.pack.meta();
            let header = loaded.pack.header();
            if !meta.licence.is_empty() {
                licence_set.insert(meta.licence.clone());
            }
            if !meta.attribution.is_empty() && attribution_set.insert(meta.attribution.clone()) {
                attribution.push(meta.attribution.clone());
            }
            let sources = meta
                .sources
                .iter()
                .map(|s| {
                    if !s.licence.is_empty() {
                        licence_set.insert(s.licence.clone());
                    }
                    PackSourceSummary {
                        id: s.id.clone(),
                        name: s.name.clone(),
                        licence: s.licence.clone(),
                        url: s.url.clone(),
                        attribution: s.attribution.clone(),
                    }
                })
                .collect();

            pack_summaries.push(PackSummary {
                data_version: meta.data_version.clone(),
                format_major: header.major,
                format_minor: header.minor,
                languages: meta.languages.clone(),
                licence: meta.licence.clone(),
                attribution: meta.attribution.clone(),
                builder_version: meta.builder_version.clone(),
                alphabet_rule_pack: meta.alphabet_rule_pack.clone(),
                morphology_table_pack: meta.morphology_table_pack.clone(),
                orthography_majors: meta.orthography_majors.clone(),
                counts: PackCountsSummary {
                    entries: meta.counts.entries,
                    senses: meta.counts.senses,
                    forms: meta.counts.forms,
                    names: meta.counts.names,
                    redirects: meta.counts.redirects,
                    etymology_links: meta.counts.etymology_links,
                    descendants: meta.counts.descendants,
                },
                sources,
            });
        }

        let mut inscriptions_packs = Vec::with_capacity(self.inner.inscriptions.len());
        for ip in &self.inner.inscriptions {
            let meta = ip.meta();
            if !meta.source.licence.is_empty() {
                licence_set.insert(meta.source.licence.clone());
            }
            if !meta.source.attribution.is_empty()
                && attribution_set.insert(meta.source.attribution.clone())
            {
                attribution.push(meta.source.attribution.clone());
            }
            inscriptions_packs.push(InscriptionsPackSummary {
                corpus_id: Some(meta.corpus_id.clone()),
                corpus_label: Some(meta.corpus_label.clone()),
                data_version: meta.data_version.clone(),
                format_major: ip.format_major(),
                format_minor: ip.format_minor(),
                lexicon_version: meta.lexicon_version.clone(),
                alphabet_rule_pack: meta.alphabet_rule_pack.clone(),
                builder_version: meta.builder_version.clone(),
                source: map_inscription_source(&meta.source),
                counts: InscriptionsCountsSummary {
                    inscriptions: meta.counts.inscriptions,
                    tokens: meta.counts.tokens,
                    accepted_direct: meta.counts.accepted_direct,
                    accepted_compound: meta.counts.accepted_compound,
                    attested_entries: meta.counts.attested_entries,
                },
            });
        }
        let inscriptions_pack = inscriptions_packs.first().cloned();

        let rune_lore_pack = self.inner.rune_lore.as_ref().map(|rl| {
            let meta = rl.meta();
            if !meta.licence.is_empty() {
                licence_set.insert(meta.licence.clone());
            }
            if !meta.attribution.is_empty() && attribution_set.insert(meta.attribution.clone()) {
                attribution.push(meta.attribution.clone());
            }
            meta.clone()
        });

        CoreInfo {
            sdk_version: crate::version().to_owned(),
            alphabet_version: wurda_alphabet::version().to_owned(),
            alphabet_rule_pack_version: self.inner.alphabet.rule_pack_version().to_owned(),
            morphology_version: wurda_morphology::version().to_owned(),
            morphology_table_pack_version: self.inner.morphology.table_pack_version().to_owned(),
            prosody_version: wurda_prosody::version().to_owned(),
            prosody_rule_pack_version: self.inner.prosody.rule_pack_version().to_owned(),
            lexicon_version: wurda_lexicon::version().to_owned(),
            packs: pack_summaries,
            inscriptions_pack,
            inscriptions_packs,
            rune_lore_pack,
            licences: licence_set.into_iter().collect(),
            attribution,
            warnings: self.inner.warnings.clone(),
        }
    }

    /// Searches headwords, inflected forms, and English glosses.
    pub fn search(&self, req: &SearchRequest) -> Result<SearchResponse, WurdaError> {
        ops::search(&self.inner, req)
    }

    /// Looks up an entry by stable ID (following redirects) or headword lemma.
    pub fn entry(&self, req: &EntryRequest) -> Result<EntryResponse, WurdaError> {
        ops::entry(&self.inner, req)
    }

    /// Walks bounded etymology, cognate, and descendant links from an entry ID.
    pub fn etymology(&self, id: &str, max_depth: u8) -> Result<EtymologyResponse, WurdaError> {
        ops::etymology(&self.inner, id, max_depth)
    }

    /// Returns the merged descendant tree, full language names, and counts for an entry ID.
    pub fn descendants(
        &self,
        id: &str,
    ) -> Result<crate::descendants::DescendantsResponse, WurdaError> {
        ops::descendants(&self.inner, id)
    }

    #[cfg(feature = "bindings")]
    pub(crate) fn inner_ref(&self) -> &CoreInner {
        &self.inner
    }

    /// Returns stored paradigm forms in slot order for an entry ID.
    pub fn paradigm(&self, id: &str) -> Result<ParadigmResponse, WurdaError> {
        ops::paradigm(&self.inner, id)
    }

    /// Analyses an inflected form using the pack form index first, then Morphology.
    pub fn analyse(&self, req: &AnalyseRequest) -> Result<AnalyseResponse, WurdaError> {
        ops::analyse(&self.inner, req)
    }

    /// Renders text or a lexicon entry ID into runes with alternatives and trace.
    pub fn write(&self, req: &WriteRequest) -> Result<WriteResponse, WurdaError> {
        ops::write(&self.inner, req)
    }

    /// Reads runes into transliteration and ranked candidate readings.
    pub fn read(&self, req: &ReadRequest) -> Result<ReadResponse, WurdaError> {
        ops::read(&self.inner, req)
    }

    /// Transliterates between runes and Latin script notation.
    pub fn transliterate(&self, req: &TranslitRequest) -> Result<TranslitResponse, WurdaError> {
        ops::transliterate(&self.inner, req)
    }

    /// Finds lexicon lemmas that alliterate with `req.word`.
    pub fn alliterate(&self, req: &AlliterateRequest) -> Result<AlliterateResponse, WurdaError> {
        prosody_ops::alliterate(&self.inner, req)
    }

    /// Finds lexicon lemmas that rhyme (*aðalhending* or *skothending*) with `req.word`.
    pub fn rhyme(&self, req: &RhymeRequest) -> Result<RhymeResponse, WurdaError> {
        prosody_ops::rhyme(&self.inner, req)
    }

    /// Compares 2 to 8 words side by side using existing entry, paradigm, runes,
    /// attestation, and prosody operations.
    pub fn compare(&self, req: &CompareRequest) -> Result<CompareResponse, WurdaError> {
        compare_ops::compare(&self.inner, req)
    }

    /// Lists all scripts in the loaded Alphabet rule pack.
    pub fn scripts(&self) -> Vec<ScriptSummary> {
        let ver = self.inner.alphabet.rule_pack_version().to_owned();
        self.inner
            .alphabet
            .scripts()
            .iter()
            .map(|s| map_script_summary(s, &ver))
            .collect()
    }

    /// Returns the attested bindrune combination list for `script` (empty when a known script has no data).
    pub fn bindrunes(
        &self,
        script: &str,
    ) -> Result<crate::bindrunes::BindrunesResponse, WurdaError> {
        crate::bindrunes::bindrunes_for_script(&self.inner.alphabet, script)
    }

    /// Returns the pairing of `language` whose script `text` is written in. Text in no script of the
    /// language gets the default pairing, and so does any text of a language without letters of its
    /// own as input, such as Old Norse.
    pub fn pairing_for_text(&self, language: &str, text: &str) -> Option<String> {
        pairing_for_text(&self.inner.alphabet, language, text)
    }

    /// Lists all language-to-script pairings in the loaded Alphabet rule pack.
    pub fn pairings(&self) -> Vec<PairingSummary> {
        self.inner
            .alphabet
            .pairings()
            .iter()
            .map(map_pairing_summary)
            .collect()
    }

    /// Lists pairings alongside phonology, orthography, and transliteration profiles.
    pub fn profiles(&self) -> ProfilesResponse {
        let alpha = &self.inner.alphabet;
        ProfilesResponse {
            rule_pack_version: alpha.rule_pack_version().to_owned(),
            pairings: self.pairings(),
            phonology: alpha
                .phonology_profiles()
                .iter()
                .map(|p| ProfileSummary {
                    id: p.id.clone(),
                    version: p.version.clone(),
                    target: p.language.clone(),
                    sources: p.sources.clone(),
                    key_family: None,
                })
                .collect(),
            orthography: alpha
                .orthography_profiles()
                .iter()
                .map(|o| ProfileSummary {
                    id: o.id.clone(),
                    version: o.version.clone(),
                    target: o.script.clone(),
                    sources: o.sources.clone(),
                    key_family: o.key_family.clone(),
                })
                .collect(),
            transliteration: alpha
                .transliteration_profiles()
                .iter()
                .map(|t| ProfileSummary {
                    id: t.id.clone(),
                    version: t.version.clone(),
                    target: t.script.clone(),
                    sources: Vec::new(),
                    key_family: None,
                })
                .collect(),
        }
    }

    /// Returns accepted attesting inscriptions for an entry ID (direct hits first, then compounds).
    ///
    /// Returns [`ErrorCode::NotAvailable`](crate::ErrorCode::NotAvailable) when no inscriptions pack is loaded.
    pub fn attestations(&self, id: &str) -> Result<Vec<Attestation>, WurdaError> {
        ops::attestations(&self.inner, id)
    }

    /// Resolves an entry ID or headword lemma and returns the full attestation response
    /// including entry metadata, label, accepted attestations, and attribution source.
    ///
    /// Returns [`ErrorCode::NotAvailable`](crate::ErrorCode::NotAvailable) when no inscriptions pack is loaded.
    pub fn attests(
        &self,
        id_or_lemma: &str,
        language: Option<&str>,
    ) -> Result<AttestsResponse, WurdaError> {
        ops::attests(&self.inner, id_or_lemma, language)
    }

    /// Returns a full inscription record by stable ID, signum, Rundata signum, or alternate signum.
    ///
    /// Returns [`ErrorCode::NotAvailable`](crate::ErrorCode::NotAvailable) when no inscriptions pack is loaded.
    pub fn inscription(&self, id_or_signum: &str) -> Result<InscriptionDetail, WurdaError> {
        ops::inscription(&self.inner, id_or_signum)
    }

    /// Looks up an entry by stable ID or headword lemma, attaching full inscription context
    /// (runes, full transliteration, translation, and token spans) to each attestation.
    pub fn entry_full(&self, req: &EntryRequest) -> Result<EntryResponseWithContext, WurdaError> {
        ops::entry_full(&self.inner, req)
    }

    /// Resolves an entry ID or headword lemma and returns the full attestation response
    /// including runes, full transliteration, translation, and highlight spans.
    ///
    /// Returns [`ErrorCode::NotAvailable`](crate::ErrorCode::NotAvailable) when no inscriptions pack is loaded.
    pub fn attests_full(
        &self,
        id_or_lemma: &str,
        language: Option<&str>,
    ) -> Result<AttestsDetailResponse, WurdaError> {
        ops::attests_full(&self.inner, id_or_lemma, language)
    }

    /// Resolves an entry ID or headword lemma with optional country/region filters and pagination.
    pub fn attests_full_query(
        &self,
        id_or_lemma: &str,
        language: Option<&str>,
        query: &AttestsQuery,
    ) -> Result<AttestsDetailResponse, WurdaError> {
        ops::attests_full_query(&self.inner, id_or_lemma, language, query)
    }

    /// Returns a full inscription record with exact UTF-8 byte spans for every token.
    ///
    /// Returns [`ErrorCode::NotAvailable`](crate::ErrorCode::NotAvailable) when no inscriptions pack is loaded.
    pub fn inscription_full(
        &self,
        id_or_signum: &str,
    ) -> Result<InscriptionDetailWithSpans, WurdaError> {
        ops::inscription_full(&self.inner, id_or_signum)
    }

    /// Lists summary metadata for every inscription in the loaded inscriptions pack.
    ///
    /// Returns [`ErrorCode::NotAvailable`](crate::ErrorCode::NotAvailable) when no inscriptions pack is loaded.
    pub fn inscriptions(&self) -> Result<InscriptionsListResponse, WurdaError> {
        ops::inscriptions(&self.inner)
    }

    /// Builds a dithematic Proto-Germanic personal name from two elements.
    pub fn build_name(&self, req: &NameRequest) -> Result<NameResponse, WurdaError> {
        names_ops::build_name(&self.inner, req)
    }

    /// Lists attested first and second name elements loaded from the lexicon pack.
    pub fn name_elements(
        &self,
        language: Option<&str>,
    ) -> Result<NameElementsResponse, WurdaError> {
        names_ops::name_elements(&self.inner, language)
    }

    /// Checks plain text, a word list, or a released inscription reading against one or all loaded metres.
    pub fn metre(&self, req: &MetreRequest) -> Result<MetreResponse, WurdaError> {
        metre_ops::check_metre(&self.inner, req)
    }

    /// Lists all poetic metres in the loaded prosody rule pack.
    pub fn metres(&self) -> MetreListResponse {
        metre_ops::list_metres(&self.inner)
    }

    /// Verifies a release manifest and returns an update plan (arrives in MS3).
    pub fn check_manifest(
        &self,
        _manifest: &[u8],
        _signature: &[u8],
    ) -> Result<UpdatePlan, WurdaError> {
        Err(WurdaError::not_available("check_manifest", "MS3"))
    }

    /// Verifies and prepares a downloaded pack for installation (arrives in MS3).
    pub fn install_pack(
        &self,
        _plan: &UpdatePlan,
        _pack: &[u8],
    ) -> Result<InstalledPack, WurdaError> {
        Err(WurdaError::not_available("install_pack", "MS3"))
    }
}

/// Returns the pairing of `language` whose script `text` is written in, or the default pairing.
///
/// Only a language with an `input_script` has its script detected. The scripts of other languages
/// share letters (short-twig and medieval runes), so one letter does not tell them apart.
pub(crate) fn pairing_for_text(alphabet: &Alphabet, language: &str, text: &str) -> Option<String> {
    let default = default_pairing_for_language(alphabet, language)?;
    if language_settings(language).input_script.is_none() {
        return Some(default.to_owned());
    }
    let writes_text = |pairing: &PairingInfo| {
        let script = pairing.id.split_once('.').map(|(_, s)| s);
        alphabet
            .scripts()
            .iter()
            .filter(|s| Some(s.id.as_str()) == script)
            .flat_map(|s| &s.letters)
            .any(|l| {
                l.char
                    .as_ref()
                    .and_then(|c| c.chars().next())
                    .is_some_and(|c| text.contains(c))
            })
    };
    let prefix = format!("{language}.");
    let of_language = || {
        alphabet
            .pairings()
            .iter()
            .filter(|p| p.id.starts_with(&prefix))
    };
    let default_fits = of_language()
        .find(|p| p.id == default)
        .is_some_and(writes_text);
    if default_fits {
        return Some(default.to_owned());
    }
    of_language()
        .find(|p| writes_text(p))
        .map(|p| p.id.clone())
        .or_else(|| Some(default.to_owned()))
}

pub(crate) fn default_pairing_for_language<'a>(
    alphabet: &'a Alphabet,
    language: &str,
) -> Option<&'a str> {
    let preferred = language_settings(language).default_pairing;
    if let Some(pref) = preferred
        && let Some(found) = alphabet
            .pairings()
            .iter()
            .find(|p| p.id == pref)
            .map(|p| p.id.as_str())
    {
        return Some(found);
    }
    let phon_ids: BTreeSet<&str> = alphabet
        .phonology_profiles()
        .iter()
        .filter(|p| p.language == language)
        .map(|p| p.id.as_str())
        .collect();
    alphabet
        .pairings()
        .iter()
        .find(|p| phon_ids.contains(p.phonology.id.as_str()))
        .map(|p| p.id.as_str())
}

pub(crate) fn default_pairing(alphabet: &Alphabet) -> Option<&str> {
    alphabet
        .pairings()
        .iter()
        .find(|p| p.id == DEFAULT_PAIRING)
        .or_else(|| alphabet.pairings().first())
        .map(|p| p.id.as_str())
}

pub(crate) fn default_script(alphabet: &Alphabet) -> Option<&str> {
    alphabet
        .scripts()
        .iter()
        .find(|s| s.id == DEFAULT_SCRIPT)
        .or_else(|| alphabet.scripts().first())
        .map(|s| s.id.as_str())
}

pub(crate) fn map_pairing_ref(r: &wurda_alphabet::PairingRef) -> PairingRefInfo {
    PairingRefInfo {
        id: r.id.clone(),
        phonology: ProfileRefInfo {
            id: r.phonology.id.clone(),
            version: r.phonology.version.clone(),
        },
        orthography: ProfileRefInfo {
            id: r.orthography.id.clone(),
            version: r.orthography.version.clone(),
        },
        transliteration: ProfileRefInfo {
            id: r.transliteration.id.clone(),
            version: r.transliteration.version.clone(),
        },
    }
}

pub(crate) fn map_inscription_source(src: &InscriptionsSourceMeta) -> InscriptionSourceInfo {
    InscriptionSourceInfo {
        database: src.database.clone(),
        version: src.version.clone(),
        archive: src.archive.clone(),
        sha256: src.sha256.clone(),
        downloaded: src.downloaded.clone(),
        url: src.url.clone(),
        licence: src.licence.clone(),
        attribution: src.attribution.clone(),
    }
}

pub(crate) fn map_basis(b: &wurda_alphabet::Basis) -> BasisInfo {
    BasisInfo {
        kind: b.kind,
        text_id: b.text_id.clone(),
        text: b.text.clone(),
    }
}

fn map_script_summary(s: &ScriptInfo, rule_pack_version: &str) -> ScriptSummary {
    ScriptSummary {
        id: s.id.clone(),
        name: s.name.clone(),
        letters: s
            .letters
            .iter()
            .map(|l| LetterSummary {
                id: l.id.clone(),
                char: l.char.clone(),
                translit: l.translit.clone(),
                sounds: l.sounds.clone(),
                aett: l.aett,
                disputed: l.disputed,
                names: l
                    .names
                    .iter()
                    .map(|n| crate::types::LetterNameSummary {
                        name: n.name.clone(),
                        language: n.language.clone(),
                        source: n.source.clone(),
                        uncertain: n.uncertain,
                        description: n.description,
                    })
                    .collect(),
            })
            .collect(),
        row_orders: s.row_orders.clone(),
        rule_pack_version: rule_pack_version.to_owned(),
        font_note: s.font_note.clone(),
    }
}

fn map_pairing_summary(p: &PairingInfo) -> PairingSummary {
    PairingSummary {
        id: p.id.clone(),
        phonology: ProfileRefInfo {
            id: p.phonology.id.clone(),
            version: p.phonology.version.clone(),
        },
        orthography: ProfileRefInfo {
            id: p.orthography.id.clone(),
            version: p.orthography.version.clone(),
        },
        transliteration: ProfileRefInfo {
            id: p.transliteration.id.clone(),
            version: p.transliteration.version.clone(),
        },
        basis: map_basis(&p.basis),
        default_separator: p.defaults.separator,
        default_direction: p.defaults.direction,
        default_max_alternatives: p.defaults.max_alternatives,
    }
}

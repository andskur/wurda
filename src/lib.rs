#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! Wurda SDK facade crate.

mod adapter;
#[cfg(feature = "bindings")]
pub mod bindings;
mod bindrunes;
mod compare_ops;
mod core;
pub mod descendants;
pub mod envelope;
pub mod errors;
#[doc(hidden)]
pub mod inscriptions;
pub mod labels;
#[doc(hidden)]
pub mod languages;
pub mod limits;
mod metre_ops;
mod names_ops;
mod ops;
mod prosody_ops;
mod regional;
pub mod release;
#[doc(hidden)]
pub mod rundata_fmt;
mod rundata_runes;
pub mod rune_lore;
#[cfg(feature = "bindings")]
mod rune_lore_ops;
mod text_ops;
pub mod types;

pub use crate::bindrunes::{
    BindruneCombination, BindrunesResponse, BindrunesSource, expand_span_to_bindrunes,
};
pub use crate::core::Core;
pub use crate::descendants::{
    DescendantTerm, DescendantsResponse, MergedDescendant, count_merged_languages,
    count_merged_nodes, language_name, language_names, merge_descendants,
};
pub use crate::envelope::{ENVELOPE_FORMAT, JsonEnvelope};
pub use crate::errors::{ErrorCode, ErrorDetails, ErrorSpan, WurdaError};
pub use crate::labels::{InscriptionRef, Label, LabelKind};
pub use crate::release::{
    BUILTIN_RELEASE_PUBKEY, PackVerification, ReleaseVerification, verify_pack_signature,
    verify_pack_signature_with_key, verify_release_pack,
};
#[cfg(feature = "bindings")]
pub use crate::rune_lore_ops::{KenningsRequest, PoemRequest, RuneRequest};
pub use crate::types::{
    AlliterateRequest, AlliterateResponse, AlternativeInfo, AnalyseRequest, AnalyseResponse,
    AnalysisHit, AnalysisSource, Attestation, AttestationContext, AttestationKind,
    AttestationSource, AttestsDetailResponse, AttestsQuery, AttestsResponse, BasisInfo, BasisKind,
    CandidateSourceKind, CarvedOnSample, CarvedOnSummary, CarvedSpellingCount,
    CompareAlliterationGroup, CompareAmbiguous, CompareAttestation, CompareCaseScope, CompareCases,
    CompareRequest, CompareResponse, CompareResult, CompareRhymeGroup, CompareRime, CompareWord,
    ComputedSpelling, CoreConfig, CoreInfo, CrossLinkDirection, CrossLinkInfo, DescendantInfo,
    Direction, EntryDetail, EntryDetailWithContext, EntryEtymologySummary, EntryGloss,
    EntryRequest, EntryResponse, EntryResponseWithContext, EntrySense, EntrySummary,
    EtymologyLinkInfo, EtymologyRelation, EtymologyResponse, EtymologyStepInfo, FormOrigin, Gender,
    GlyphInfo, InscriptionDatingInfo, InscriptionDetail, InscriptionDetailWithSpans,
    InscriptionFindPlace, InscriptionObjectInfo, InscriptionReadingInfo, InscriptionSourceInfo,
    InscriptionSummary, InscriptionTokenInfo, InscriptionTokenLinkInfo, InscriptionTokenWithSpan,
    InscriptionsCountsSummary, InscriptionsListResponse, InscriptionsPackSummary, InstalledPack,
    LetterNameSummary, LetterSummary, MetreAssumption, MetreCheckItem, MetreDivision,
    MetreInscriptionCitation, MetreLine, MetreLineRole, MetreListItem, MetreListResponse,
    MetreRequest, MetreResponse, MetreRhyme, MetreRuleOutcome, MetreRuleStatus, MetreSource,
    MetreSourceKind, MetreStave, MetreStressMark, MetreSuggestion, MetreUsage, MetreVerdict,
    MetreWordInput, NameElementListItem, NameElementPartInfo, NameElementsResponse,
    NameEvidenceInfo, NameLabelKind, NamePartOrigin, NameRequest, NameResponse, NameRunesInfo,
    NameSecondElementListItem, NameWarningInfo, PackCountsSummary, PackSourceSummary, PackSummary,
    PairingRefInfo, PairingSummary, ParadigmForm, ParadigmResponse, ParadigmRow, Pos,
    ProfileRefInfo, ProfileSummary, ProfilesResponse, ProsodyHit, ReadCandidate, ReadRequest,
    ReadResponse, ReadWord, RegionalEvidence, RegionalWord, ReviewInfo, ReviewStatus,
    RhymeKindInfo, RhymeRequest, RhymeResponse, RimeInfo, RuleToggleInfo, RunicSpellingInfo,
    ScriptSummary, SearchHit, SearchMatchKind, SearchMode, SearchRequest, SearchResponse,
    Separator, SourceInfo, StaveInfo, TextEvidence, TextFit, TextForm, TextInfo, TextOccurrence,
    TextSource, TextWordRef, TraceStage, TraceStepInfo, TranslitRequest, TranslitResponse,
    UpdatePlan, VariantRendering, WarningInfo, WarningKind, WriteRequest, WriteResponse,
};

/// Returns the crate version string.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::{Core, version};

    #[test]
    fn version_is_non_empty() {
        assert!(!version().is_empty());
    }

    #[test]
    fn core_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Core>();
    }
}

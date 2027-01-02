// GENERATED FILE - DO NOT EDIT.
// Run `node wasm/scripts/generate-types.mjs` after editing schemas/cli/*.schema.json.

export type WurdaCommand = "search" | "entry" | "forms" | "analyse" | "attests" | "inscription" | "inscriptions" | "name" | "name_elements" | "compare" | "alliterate" | "rhyme" | "metre" | "metres" | "write" | "read" | "translit" | "pronounce" | "speak" | "scripts" | "pairings" | "profiles" | "info" | "etymology" | "descendants" | "language_names" | "verify_release" | "verify_pack" | "data" | "data extract" | "data install" | "data install-voice" | "data verify-voice" | "data clear-voice-cache" | "build" | "build lexicon" | "build inscriptions" | "validate" | "diff" | "sign" | "verify" | "vectors" | "vectors generate" | "vectors check" | "wurda" | "rune" | "poem" | "kennings" | "bindrunes" | "build rune-lore";

export interface EnvelopeOk<T, C extends WurdaCommand = WurdaCommand> {
  format: 1;
  wurda: string;
  command: C;
  ok: true;
  result: T;
  error: null;
}

export interface EnvelopeErr<C extends WurdaCommand = WurdaCommand> {
  format: 1;
  wurda: string;
  command: C;
  ok: false;
  result: null;
  error: WurdaError;
}

export type Envelope<T, C extends WurdaCommand = WurdaCommand> = EnvelopeOk<T, C> | EnvelopeErr<C>;

// --- Response types from schemas/cli/envelope.schema.json ---

export type ErrorCode = "invalid_input" | "input_too_long" | "not_found" | "retired" | "unknown_language" | "unknown_pairing" | "unknown_script" | "unmapped_input" | "unmapped_sound" | "unknown_character" | "lemma_class_mismatch" | "missing_stems" | "pack" | "rule_pack" | "table_pack" | "duplicate_language" | "not_available" | "signature" | "manifest" | "incompatible" | "pack_hash" | "build_failed" | "validation_failed";

export interface Span {
  start: number;
  end: number;
}

export interface ErrorDetails {
  pack_code: string | null;
  field: string | null;
  limit: number | null;
  id: string | null;
  character: string | null;
  sound: string | null;
  profile: string | null;
  span: null | Span;
  candidates: null | string[];
  detail: string | null;
}

export interface WurdaError {
  code: ErrorCode;
  message: string;
  details: ErrorDetails;
}

export interface InscriptionRef {
  id: string;
  reading_id: string | null;
}

export interface Label {
  kind: "reconstructed" | "attested" | "mixed";
  inscriptions: (string | InscriptionRef)[];
  checked_against: string | null;
  dictionary_sources?: string[];
}

export interface SourceInfo {
  kind: string;
  page?: string | null;
  url?: string | null;
  dump_date?: string | null;
  work?: string | null;
  locator?: string | null;
  citation?: string | null;
  inscription?: string | null;
}

export interface ReviewInfo {
  status: string;
  by: string | null;
  date: string | null;
}

export interface SearchMatchKind {
  kind: "headword" | "headword_exact" | "headword_variant" | "headword_prefix" | "headword_typo" | "gloss" | "form";
  edits?: number;
  sense?: string;
  slot?: string;
}

export interface SearchHit {
  entry_id: string;
  language: string;
  lemma: string;
  pos: string;
  gender: string | null;
  class: string | null;
  gloss_preview: string;
  matched: SearchMatchKind;
  score: number;
  label: Label;
}

export interface SearchResult {
  hits: SearchHit[];
  truncated: boolean;
}

export interface StaveInfo {
  kind: "vowel" | "consonant";
  value: string;
}

export interface RimeInfo {
  nucleus: string;
  coda: string;
}

export type RhymeKindInfo = "full" | "half";

export interface ProsodyHit {
  entry_id: string;
  language: string;
  lemma: string;
  pos: string;
  gender: string | null;
  class: string | null;
  skipped_prefix: string | null;
  gloss_preview: string;
  label: Label;
}

export interface AlliterateResult {
  language: string;
  stressed: string;
  skipped_prefix: string | null;
  stave: StaveInfo;
  hits: ProsodyHit[];
  total: number;
  truncated: boolean;
  same_root_hidden: number;
}

export interface RhymeResult {
  language: string;
  stressed: string;
  skipped_prefix: string | null;
  rime: RimeInfo;
  kind: RhymeKindInfo;
  loose: boolean;
  hits: ProsodyHit[];
  total: number;
  truncated: boolean;
  same_root_hidden: number;
}

export interface EntrySummary {
  id: string;
  language: string;
  lemma: string;
  pos: string;
  gender: string | null;
  class: string | null;
  gloss_preview: string;
  label: Label;
}

export interface GlossItem {
  lang: string;
  text: string;
  source: SourceInfo;
  review: ReviewInfo;
}

export interface SenseItem {
  id: string;
  glosses: GlossItem[];
  tags: string[];
  label?: Label;
}

export interface EtymologyLink {
  relation: string;
  lang: string;
  term: string | null;
  gloss: string | null;
  target_id: string | null;
  source: SourceInfo;
  review: ReviewInfo;
}

export interface DescendantNode {
  lang: string;
  term: string;
  roman?: string | null;
  target_id: string | null;
  uncertain: boolean;
  source: SourceInfo;
  review: ReviewInfo;
  children: DescendantNode[];
}

export interface DescendantTerm {
  term: string;
  roman?: string | null;
}

export interface MergedDescendant {
  lang: string;
  lang_name?: string | null;
  terms: DescendantTerm[];
  uncertain: boolean;
  children: MergedDescendant[];
}

export interface DescendantsResult {
  entry_id: string;
  nodes: MergedDescendant[];
  total_nodes: number;
  language_count: number;
}

export type LanguageNamesResult = Record<string, string>;

export interface EntryEtymology {
  text: string | null;
  links: EtymologyLink[];
  descendants: DescendantNode[];
}

export interface TextInfo {
  id: string;
  name: string;
  description: string;
  source: string;
}

export interface TextForm {
  form: string;
  text: string;
  places: string[];
  count: number;
  slot?: string | null;
  note?: string | null;
}

export interface TextWordRef {
  entry_id: string;
  lemma: string;
}

export interface TextEvidence {
  language_name: string;
  headword_attested: boolean;
  uncertain: boolean;
  forms: TextForm[];
  texts: TextInfo[];
  printed?: string | null;
  other_headwords?: string[];
  grammar?: string | null;
  places_under?: TextWordRef[];
}

export interface RegionalWord {
  entry: EntrySummary;
  senses: SenseItem[];
  evidence: TextEvidence;
  reason?: string | null;
  runes?: null | WriteResult;
}

export interface RegionalEvidence {
  language: string;
  language_name: string;
  place_label: string;
  words: RegionalWord[];
  carved_on?: null | CarvedOnSummary;
}

export interface RunicSpellingInfo {
  runes: string;
  source: SourceInfo;
}

export interface EntryDetail {
  id: string;
  language: string;
  lemma: string;
  pos: string;
  affix: string | null;
  gender: string | null;
  class: string | null;
  senses: SenseItem[];
  sources: SourceInfo[];
  review: ReviewInfo;
  etymology: EntryEtymology;
  runes: null | WriteResult;
  label: Label;
  attestations?: Attestation[];
  carved_on?: null | CarvedOnSummary;
  no_table_reason?: string | null;
  other_spellings?: string[];
  cross_links?: CrossLinkInfo[];
  in_text?: TextOccurrence;
  regional?: RegionalEvidence[];
  text_evidence?: TextEvidence;
  runic_spellings?: RunicSpellingInfo[];
}

export type EntryResult = {
  found: EntryDetail;
} | {
  ambiguous: EntrySummary[];
};

export interface ParadigmForm {
  form: string;
  origin: string;
  rune_keys: string[];
  label: Label;
  in_text?: TextOccurrence;
  runic_text?: string | null;
}

export interface ParadigmRow {
  slot: string;
  forms: ParadigmForm[];
}

export interface ParadigmResult {
  entry_id: string;
  language: string;
  lemma: string;
  pos: string;
  gender: string | null;
  class: string | null;
  rows: ParadigmRow[];
  label: Label;
  no_table_reason?: string | null;
  other_forms?: ParadigmForm[];
  text?: TextSource;
  text_evidence?: TextEvidence;
}

export interface AnalysisHit {
  entry_id: string | null;
  lemma: string;
  class: string | null;
  slot: string;
  source: string;
  score: number;
  undone_rules: string[];
  label: Label;
  in_text?: TextOccurrence;
}

export interface AnalyseResult {
  form: string;
  analyses: AnalysisHit[];
}

export interface GlyphItem {
  char: string | null;
  letter: string | null;
  variant: string | null;
  input_span: Span;
}

export interface TraceStep {
  stage: string;
  rule: string;
  before: string;
  after: string;
  span: Span;
  note: string | null;
}

export interface RuleToggle {
  rule: string;
  active: boolean;
}

export interface WriteAlternative {
  text: string;
  transliteration: string;
  toggled: RuleToggle[];
}

export interface WarningInfo {
  kind: string;
  message: string;
  subject: string | null;
  span: null | Span;
}

export interface ProfileRef {
  id: string;
  version: string;
}

export interface PairingRef {
  id: string;
  phonology: ProfileRef;
  orthography: ProfileRef;
  transliteration: ProfileRef;
}

export interface BasisRef {
  kind: string;
  text_id: string;
  text: string;
}

export interface WriteResult {
  text: string;
  transliteration: string;
  direction: string;
  glyphs: GlyphItem[];
  trace: TraceStep[];
  alternatives: WriteAlternative[];
  warnings: WarningInfo[];
  pairing: PairingRef;
  basis: BasisRef;
  rule_pack_version: string;
  entry_id: string | null;
  label: Label;
  variants?: VariantRendering[];
}

export interface ReadCandidate {
  text: string;
  entry_id: string | null;
  detail: string | null;
  source: string;
  score: number;
  assumptions: string[];
  label: Label;
  in_text?: TextOccurrence;
}

export interface ReadWord {
  runes: string;
  transliteration: string;
  rune_key: string;
  candidates: ReadCandidate[];
  truncated: boolean;
}

export interface ReadResult {
  transliteration: string;
  words: ReadWord[];
  warnings: WarningInfo[];
  pairing: null | PairingRef;
  rule_pack_version: string;
  label: Label;
}

export interface TranslitResult {
  script: string;
  output: string;
  reverse: boolean;
  rule_pack_version: string;
}

export interface ScriptLetter {
  id: string;
  char: string | null;
  translit: string;
  aett: number | null;
  sounds: string[];
  disputed: boolean;
  names?: ScriptLetterName[];
}

export interface ScriptSummary {
  id: string;
  name: string;
  rule_pack_version: string;
  letters: ScriptLetter[];
  row_orders: Record<string, string[]>;
  font_note?: string;
}

export interface ProfileSummary {
  id: string;
  version: string;
  target: string;
  sources: string[];
  key_family?: string;
}

export interface PairingSummary {
  id: string;
  phonology: ProfileRef;
  orthography: ProfileRef;
  transliteration: ProfileRef;
  default_separator: string;
  default_direction: string;
  default_max_alternatives: number;
  basis: BasisRef;
}

export interface ProfilesResult {
  rule_pack_version: string;
  phonology: ProfileSummary[];
  orthography: ProfileSummary[];
  transliteration: ProfileSummary[];
  pairings: PairingSummary[];
}

export interface PackCountsSummary {
  entries: number;
  senses: number;
  forms: number;
  names: number;
  redirects: number;
  etymology_links: number;
  descendants: number;
}

export interface PackSourceSummary {
  id: string;
  name: string;
  licence: string;
  url: string;
  attribution: string;
}

export interface PackSummary {
  data_version: string;
  format_major: number;
  format_minor: number;
  languages: string[];
  licence: string;
  attribution: string;
  builder_version: string;
  alphabet_rule_pack: string | null;
  morphology_table_pack: string | null;
  orthography_majors: Record<string, number>;
  counts: PackCountsSummary;
  sources: PackSourceSummary[];
  corpus_id?: string;
  corpus_label?: string;
}

export interface InfoResult {
  sdk_version: string;
  alphabet_version: string;
  morphology_version: string;
  prosody_version: string;
  lexicon_version: string;
  alphabet_rule_pack_version: string;
  morphology_table_pack_version: string;
  prosody_rule_pack_version: string;
  packs: PackSummary[];
  inscriptions_pack?: null | InscriptionsPackSummary;
  warnings: string[];
  licences: string[];
  attribution: string[];
  inscriptions_packs?: InscriptionsPackSummary[];
  rune_lore_pack?: null | RuneLoreMeta;
}

export interface DataExtractResult {
  language: string;
  output: string;
  total_read: number;
  matched_records: number;
  extract_sha256: string;
  extract_content_sha256: string;
}

export interface DataInstallResult {
  data_version: string;
  languages: string[];
  path: string;
  sha256: string;
  signed: boolean;
  replaced: string[];
  corpus_id?: string;
  corpus_label?: string;
}

export interface BuildLexiconResult {
  mode: string;
  data_version: string;
  language: string;
  pack_path: string;
  pack_sha256: string;
  manifest_path: string;
  sha256sums_path: string;
  id_map_path: string | null;
  report_json_path: string;
  report_md_path: string;
  entries: number;
  senses: number;
  forms: number;
  blocking_errors: number;
}

export interface ValidateResult {
  path: string;
  checked: string[];
}

export interface BuildInscriptionsResult {
  data_version: string;
  lexicon_version: string;
  format: string;
  pack_path: string;
  pack_sha256: string;
  manifest_path?: string | null;
  report_json_path: string;
  report_md_path: string;
  sha256sums_path: string;
  inscriptions: number;
  tokens: number;
  accepted_direct: number;
  accepted_compound: number;
  stripped_proposed: number;
  attested_entries: number;
  exempt_tokens_by_reason: Record<string, number>;
  unconvertible_tokens: number;
  corpus_id?: string;
  corpus_label?: string;
}

export interface DiffCounts {
  entries: number;
  senses: number;
  forms: number;
  names: number;
  redirects: number;
  added_entries: number;
  removed_entries: number;
  changed_entries: number;
}

export interface DiffResult {
  data_version: string;
  previous_data_version?: string | null;
  alphabet_rule_pack?: string | null;
  counts: DiffCounts;
  new_ids: string[];
  removed_ids: string[];
  retired_ids: string[];
  redirected_ids?: string[][];
  unmatched_ids?: string[];
  pending_records?: string[];
  ambiguous_records?: string[];
  unmapped_records?: Record<string, unknown>[];
  without_class?: string[];
  unmapped_classes?: string[][];
  needs_override_review?: string[];
  stale_changes?: string[];
  unreviewed_changes?: string[];
  unsourced_changes?: string[];
  accepted_form_differences?: number;
  form_differences?: Record<string, unknown>[];
  spelling_changes?: Record<string, unknown>[];
  changed_fields?: Record<string, unknown>[];
  diagnostics?: Record<string, unknown>[];
  diagnostic_counts?: Record<string, number>;
  errors?: Record<string, unknown>[];
  error_counts?: Record<string, number>;
  skipped_wiktionary_cells?: {
    entry_id: string;
    form: string;
    reason: string;
  }[];
  source_date_updates?: Record<string, unknown>[];
  suffix_only_wiktionary_cells?: string[];
  uncompared_verb_slots?: string[];
  unmapped_wiktionary_tags?: Record<string, number>;
  wiktionary_morphology_notes?: {
    code: string;
    entry_id: string;
    detail: string;
  }[];
  corpus_id?: string;
  corpus_label?: string;
}

export interface SignItem {
  file: string;
  signature: string;
}

export interface SignResult {
  signed: SignItem[];
}

export interface VerifyResult {
  file: string;
  signature: string | null;
  kind: string;
  unsigned: boolean;
  trusted_comment: string | null;
  verified_packs: string[];
  skipped_packs: string[];
}

export interface VectorsSummaryResult {
  suites: number;
  cases: number;
  files: string[];
}

export interface EtymologyStep {
  entry: EntrySummary;
  depth: number;
  via_relation: string | null;
  text: string | null;
  links: EtymologyLink[];
  descendants: DescendantNode[];
}

export interface EtymologyResult {
  root: EntrySummary;
  steps: EtymologyStep[];
  cognates: EtymologyLink[];
  descendants: DescendantNode[];
  truncated: boolean;
  cycle_detected: boolean;
  label: Label;
}

export interface VerifyReleaseResult {
  data_version: string;
  min_sdk: string;
  pack_name: string;
  language: string;
  format: string;
  size: number;
  sha256: string;
  manifest_trusted_comment: string;
  pack_trusted_comment: string;
  public_key: string;
  corpus_id?: string;
  corpus_label?: string;
}

export interface VerifyPackResult {
  size: number;
  sha256: string;
  trusted_comment: string;
  public_key: string;
}

export type AttestationKind = "direct" | "compound";

export interface InscriptionSourceInfo {
  database: string;
  version: string;
  archive: string;
  sha256: string;
  downloaded: string;
  url: string;
  licence: string;
  attribution: string;
}

export interface InscriptionsCountsSummary {
  inscriptions: number;
  tokens: number;
  accepted_direct: number;
  accepted_compound: number;
  attested_entries: number;
}

export interface InscriptionsPackSummary {
  data_version: string;
  format_major: number;
  format_minor: number;
  lexicon_version: string;
  alphabet_rule_pack: string;
  builder_version: string;
  source: InscriptionSourceInfo;
  counts: InscriptionsCountsSummary;
  corpus_id?: string;
  corpus_label?: string;
}

export type AttestationSource = {
  kind: "rundata";
  database: string;
  file: string;
  signum: string;
} | {
  kind: "wiktionary";
  page: string;
  url: string;
  dump_date: string;
  lexicon_pack: string;
  term: string | null;
} | {
  kind: "corpus";
  database: string;
  file?: string | null;
  signum: string;
  id?: string | null;
  url?: string | null;
};

export interface Attestation {
  inscription_id: string;
  signum: string;
  object_type: string | null;
  object_type_sv?: string | null;
  object_type_en?: string | null;
  find_place: string | null;
  dating: string;
  token_raw: string;
  token_normalised: string | null;
  kind: AttestationKind;
  matched_form: string;
  reading: string | null;
  translation: string | null;
  basis: string;
  sources: AttestationSource[];
  transliteration?: string;
  runes?: string | null;
  runes_reason?: string | null;
  token_span?: Span;
  token_runes_span?: null | Span;
  corpus?: string | null;
  corpus_label?: string | null;
  region_label?: string | null;
  source_url?: string | null;
  source?: InscriptionSourceInfo;
  period?: string | null;
}

export interface CarvedSpellingCount {
  spelling: string;
  count: number;
  origin: string;
}

export interface ComputedSpelling {
  text: string;
  runes: string;
  pairing: string;
  origin: string;
}

export interface CarvedOnSample {
  inscription_id: string;
  signum: string;
  find_place: string | null;
  country: string | null;
  dating: string;
  token_raw: string;
  period?: string | null;
}

export interface CarvedOnSummary {
  count: number;
  count_note: string;
  sample: CarvedOnSample[];
  carved_spellings?: CarvedSpellingCount[];
  computed_spelling?: null | ComputedSpelling;
  viking_age_count?: number | null;
  medieval_count?: number | null;
}

export interface AttestsResult {
  entry_id: string;
  lemma: string;
  pos: string;
  gloss_preview: string;
  label: Label;
  attestations: Attestation[];
  source: InscriptionSourceInfo;
  sources?: InscriptionSourceInfo[];
  total_inscriptions?: number | null;
  has_more?: boolean | null;
  next_offset?: number | null;
  count_note?: string | null;
  carved_spellings?: CarvedSpellingCount[];
  computed_spelling?: null | ComputedSpelling;
  viking_age_inscriptions?: number | null;
  medieval_inscriptions?: number | null;
}

export interface InscriptionFindPlace {
  place: string | null;
  parish: string | null;
  district: string | null;
  municipality: string | null;
  country: string | null;
  coordinates?: Coordinates;
  unknown_provenance?: boolean;
}

export interface InscriptionObjectInfo {
  object_type: string | null;
  object_type_sv?: string | null;
  object_type_en?: string | null;
  material_type: string | null;
  material_type_sv?: string | null;
  material_type_en?: string | null;
  material: string | null;
  material_sv?: string | null;
  material_en?: string | null;
  find_place: InscriptionFindPlace;
  current_location: string | null;
  lost: boolean;
}

export interface InscriptionDatingInfo {
  text: string;
  period: string;
  year_from: number | null;
  year_to: number | null;
}

export interface InscriptionReadingInfo {
  kind: string;
  language_label: string;
  text: string;
  source_file: string;
  source_signum: string;
}

export interface InscriptionTokenLinkInfo {
  entry: string;
  kind: AttestationKind;
  basis: string;
  matched_form: string;
  sources: AttestationSource[];
}

export interface InscriptionTokenInfo {
  index: number;
  section: string;
  raw: string;
  normalised: string | null;
  runes: string | null;
  links: InscriptionTokenLinkInfo[];
  span?: Span;
  runes_span?: null | Span;
}

export interface InscriptionResult {
  id: string;
  signum: string;
  rundata_signum: string;
  other_signa: string[];
  object: InscriptionObjectInfo;
  dating: InscriptionDatingInfo;
  transliteration: string;
  runes: string | null;
  readings: InscriptionReadingInfo[];
  tokens: InscriptionTokenInfo[];
  source: InscriptionSourceInfo;
  corpus?: string | null;
  corpus_label?: string | null;
  region_label?: string | null;
  source_id?: string | null;
  source_url?: string | null;
  title_en?: string | null;
  title_de?: string | null;
  certainty_note?: string | null;
  sections?: InscriptionSectionInfo[];
  additional_matches?: InscriptionResult[];
  rune_variant?: string[];
  rune_types_raw?: string | null;
  runes_note?: string | null;
  runes_reason?: string | null;
  photos?: Record<string, InscriptionPhotoEntry>;
}

export interface InscriptionPhotoEntry {
  photos: InscriptionPhotoCredit[];
  link: null | InscriptionPhotoLink;
}

export interface InscriptionPhotoCredit {
  file: string | null;
  remote_url: string | null;
  kind: "photo" | "drawing" | "copy";
  creator: string | null;
  institution: string | null;
  licence: string;
  licence_url: string;
  source_name: string;
  source_url: string;
  also_shows: string[];
}

export interface InscriptionPhotoLink {
  label: string;
  url: string;
}

export interface InscriptionSummary {
  id: string;
  signum: string;
  find_place: InscriptionFindPlace;
  object_type_sv: string | null;
  object_type_en: string | null;
  dating: InscriptionDatingInfo;
  transliteration: string;
  runes: string | null;
  runes_reason?: string | null;
  attests_count: number;
  rune_variant?: string[];
  corpus?: string | null;
  corpus_label?: string | null;
  region_label?: string | null;
  source_url?: string | null;
  title_en?: string | null;
  title_de?: string | null;
  source?: InscriptionSourceInfo;
}

export interface InscriptionsListResult {
  inscriptions: InscriptionSummary[];
  source: InscriptionSourceInfo;
  sources?: InscriptionSourceInfo[];
}

export type NameLabelKind = "attested" | "known" | "new" | "guessed";

export type NamePartOrigin = {
  kind: "attested";
} | {
  kind: "rule";
  rule_id: string;
  weak_evidence: boolean;
};

export type NameEvidenceInfo = {
  kind: "entry";
  entry_id: string;
} | {
  kind: "inscription";
  inscription_id: string;
  signum: string | null;
  token_index: number;
};

export type Gender = "masc" | "fem" | "neut";

export interface NameElementPartInfo {
  entry_id: string;
  lemma: string;
  form: string;
  variants: string[];
  gloss_preview: string;
  origin: NamePartOrigin;
  evidence: NameEvidenceInfo[];
}

export interface NameWarningInfo {
  part: string;
  rule_id: string;
  message: string;
}

export interface AttestedNameCitation {
  inscription_id: string;
  signum: string;
  token_index: number;
  object: string | null;
  find_place: string | null;
  dating: string | null;
  carved_form: string;
  carved_runes: string;
  wiktionary_runic: string;
  wiktionary_entry_id: string | null;
}

export interface NameRunesInfo {
  text: string;
  transliteration: string;
  pairing: PairingRef;
  rule_pack_version: string;
  trace: TraceStep[];
  warnings: WarningInfo[];
}

export interface NameResult {
  name: string;
  nominative: string;
  language: string;
  class: string;
  class_label: string;
  gender: Gender;
  label: NameLabelKind;
  wiktionary_entry_id: string | null;
  inscriptions: AttestedNameCitation[];
  carved_form: string | null;
  carved_runes: string | null;
  first: NameElementPartInfo;
  second: NameElementPartInfo;
  warnings: NameWarningInfo[];
  runes: NameRunesInfo;
  paradigm: ParadigmRow[];
  inscriptions_attribution: string | null;
}

export interface NameElementListItem {
  entry_id: string;
  lemma: string;
  forms: string[];
  gloss_preview: string;
  evidence: NameEvidenceInfo[];
}

export interface NameSecondElementListItem {
  entry_id: string;
  lemma: string;
  ending_form: string;
  class: string;
  gender: Gender;
  female_ending: string | null;
  gloss_preview: string;
  evidence: NameEvidenceInfo[];
}

export interface NameElementsResult {
  language: string;
  dump_date: string;
  inscriptions_release: string;
  first_elements: NameElementListItem[];
  second_elements: NameSecondElementListItem[];
  inscriptions_attribution: string | null;
}

export type CompareCaseScope = "singular" | "strong_masculine_singular";

export interface CompareCases {
  scope: null | CompareCaseScope;
  nominative: string[];
  accusative: string[];
  genitive: string[];
  dative: string[];
}

export interface CompareRime {
  nucleus: string;
  coda: string;
  total: number;
}

export interface CompareAttestation {
  inscription_id: string;
  signum: string;
  form: string;
  kind: "direct" | "compound";
}

export interface CompareWord {
  entry_id: string;
  language: string;
  lemma: string;
  label: Label;
  runes: string | null;
  rune_count: number;
  meaning: string;
  pos: string;
  gender: null | Gender;
  class: string | null;
  stave: null | StaveInfo;
  rime: null | CompareRime;
  attestations: CompareAttestation[];
  cases: CompareCases;
}

export interface CompareAlliterationGroup {
  stave: string;
  is_vowel: boolean;
  entry_ids: string[];
}

export interface CompareRhymeGroup {
  rime: RimeInfo;
  entry_ids: string[];
}

export interface CompareAmbiguous {
  word: string;
  candidates: EntrySummary[];
}

export interface ComparePayload {
  words: CompareWord[];
  alliteration_groups: CompareAlliterationGroup[];
  rhyme_groups: CompareRhymeGroup[];
  inscriptions_source: null | InscriptionSourceInfo;
  inscriptions_sources?: InscriptionSourceInfo[];
}

export type CompareResult = {
  compared: ComparePayload;
} | {
  ambiguous: CompareAmbiguous;
};

export type MetreSourceKind = "composition" | "inscription";

export interface MetreInscriptionCitation {
  id: string;
  signum: string;
  rundata_signum: string;
  section: string | null;
  reading_kind: string;
  attribution: string;
}

export interface MetreSource {
  kind: MetreSourceKind;
  label: string;
  inscription: null | MetreInscriptionCitation;
}

export type MetreVerdict = "fits" | "close" | "does_not_fit" | "cannot_tell";

export type MetreUsage = "period_form" | "modern_use";

export type MetreDivision = "given" | "chosen_by_wurda";

export type MetreLineRole = "on_verse" | "off_verse" | "full_line";

export type MetreRuleStatus = "pass" | "miss" | "unknown";

export interface MetreAssumption {
  line_index: number | null;
  code: string;
  detail: string;
}

export interface MetreStave {
  word_index: number;
  word: string;
  stave: string;
  is_head_stave: boolean;
  promoted: boolean;
}

export interface MetreRhyme {
  kind: "full" | "half";
  first_word_index: number;
  first_word: string;
  first_syllable: number;
  first_segment: string;
  second_word_index: number;
  second_word: string;
  second_syllable: number;
  second_segment: string;
  second_is_penultimate: boolean;
  used_vowel_equivalence: boolean;
}

export interface MetreRuleOutcome {
  rule: string;
  status: MetreRuleStatus;
  reason_code: string;
  detail: string;
  source: string;
}

export interface MetreLine {
  index: number;
  role: MetreLineRole;
  words: string[];
  raw_syllables: number;
  resolved_syllables: number;
  stressed_words: number[];
  staves: MetreStave[];
  head_stave: string | null;
  rhymes: MetreRhyme[];
  rules: MetreRuleOutcome[];
}

export interface MetreCheckItem {
  metre_id: string;
  metre_name: string;
  usage: MetreUsage;
  usage_note: string | null;
  verdict: MetreVerdict;
  fragment: boolean;
  division: MetreDivision;
  equally_good_divisions: number;
  assumptions: MetreAssumption[];
  lines: MetreLine[];
}

export interface MetreSuggestion {
  line_index: number;
  stave: string | null;
  missing_kind: string;
  word: string | null;
  command: string;
  reason: string;
}

export interface MetreResult {
  source: MetreSource;
  language: string;
  rule_pack_version: string;
  not_found_words: string[];
  suggestions: MetreSuggestion[];
  metres: MetreCheckItem[];
}

export interface MetreListItem {
  id: string;
  name: string;
  description: string;
  period: string;
  native_languages: string[];
  stanza_lines: number;
  sources: string[];
}

export interface MetreListResult {
  rule_pack_version: string;
  metres: MetreListItem[];
}

export type CrossLinkDirection = "outgoing" | "incoming";

export interface CrossLinkInfo {
  entry_id: string;
  language: string;
  lemma: string;
  pos: string;
  gloss_preview: string;
  direction: CrossLinkDirection;
  relation?: string | null;
}

export interface VariantRendering {
  pairing_id: string;
  script_id: string;
  script_name: string;
  text: string;
  transliteration: string;
}

export interface Coordinates {
  lat: number;
  lon: number;
}

export interface DamageSpan {
  kind: string;
  start: number;
  end: number;
}

export interface InscriptionLineInfo {
  index: number;
  text: string;
  cleaned?: string | null;
  runes?: string | null;
  runes_basis?: string | null;
  runes_reason?: string | null;
  damage?: DamageSpan[];
}

export interface InscriptionSectionInfo {
  label: string;
  variant_group?: string | null;
  period: string;
  lines: InscriptionLineInfo[];
}

export interface TextOccurrence {
  text: string;
  verses: string[];
  places: number;
  fit: "exact" | "several_cells" | "several_words";
}

export interface TextSource {
  name: string;
  edition: string;
  url: string;
}

export interface ScriptLetterName {
  name: string;
  language: string;
  source: string;
  uncertain?: boolean;
  description?: boolean;
}

export interface RuneLoreMeta {
  data_version: string;
  licence: string;
  attribution: string;
  poems: number;
  kennings: number;
  meanings: number;
  works: number;
}

export interface LoreWork {
  id: string;
  title: string;
  author: string;
  year: string;
  publication: string;
  url: string | null;
  licence: string;
  opened: boolean;
  notes: string | null;
}

export interface LoreSourceRef {
  work_id: string;
  locator: string | null;
  cited_via: string | null;
  note: string | null;
}

export interface LoreManuscript {
  id: string;
  name: string;
  date: string | null;
  repository: string | null;
  url: string | null;
  status: string;
  notes: string | null;
}

export interface LoreEdition {
  work_id: string;
  locator: string;
  url: string | null;
  licence: string;
  notes: string | null;
}

export interface LoreTranslation {
  text: string | null;
  note_translation: string | null;
  status: string;
  uncertain: boolean;
  credit: string | null;
  rights: string | null;
  source_url: string | null;
  archive_url: string | null;
  open_licence: boolean | null;
  reviewed_by: string | null;
  reviewed_date: string | null;
  note: string | null;
  wurda_notes: string | null;
}

export interface LoreStanzaRune {
  letter_id: string | null;
  rune_in_source: string | null;
  rune_name_in_source: string | null;
  unmapped_reason: string | null;
  note: string | null;
}

export interface LoreStanzaNote {
  kind: string;
  text: string;
  normalised: string | null;
  manuscript: string | null;
  translations: Record<string, LoreTranslation>;
  note: string | null;
  sources: LoreSourceRef[];
}

export interface LoreVariant {
  reading: string;
  manuscript: string | null;
  changes_meaning: boolean;
  note: string | null;
  sources: LoreSourceRef[];
}

export interface LoreStanza {
  id: string;
  order: number;
  runes: LoreStanzaRune[];
  edition_text: string;
  edition_label: string;
  edition_verbatim_punctuation: boolean;
  normalised_text: string | null;
  normalised_basis: string | null;
  translations: Record<string, LoreTranslation>;
  uncertain: boolean;
  notes: string | null;
  manuscript_basis: string | null;
  stanza_notes: LoreStanzaNote[];
  variants: LoreVariant[];
  sources: LoreSourceRef[];
}

export interface LorePoemSummary {
  id: string;
  name: string;
  native_name: string | null;
  language: string;
  date: string;
  script_id: string;
  stanza_count: number;
}

export interface LorePoem {
  id: string;
  name: string;
  native_name: string | null;
  language: string;
  language_code: string | null;
  date: string;
  place: string;
  script_id: string;
  script_choice_note: string | null;
  manuscripts: LoreManuscript[];
  edition: LoreEdition;
  sources: LoreSourceRef[];
  notes: string | null;
  stanzas: LoreStanza[];
}

export interface LoreStanzaMatch {
  poem_id: string;
  poem_name: string;
  script_id: string;
  stanza: LoreStanza;
}

export interface LoreGloss {
  gloss: string | null;
  note: string | null;
}

export interface LoreLexiconRef {
  source_id: string;
  ref: string;
  gloss_excerpt: string | null;
}

export interface LoreExplanation {
  proposal: string;
  proposed_by: string;
  note: string | null;
  sources: LoreSourceRef[];
}

export interface LoreMeaning {
  letter_id: string;
  script_id: string;
  status: string;
  meanings: Record<string, LoreGloss>;
  lexicon_refs: LoreLexiconRef[];
  poem_refs: string[];
  competing_explanations: LoreExplanation[];
  unknown_reason: string | null;
  sources: LoreSourceRef[];
}

export interface LoreKenningTranslation {
  literal: string;
  status: string;
  reviewed_by: string | null;
  reviewed_date: string | null;
  note: string | null;
}

export interface LoreKenningWord {
  surface: string;
  role: string | null;
  accepted_entry_ids: string[];
  note: string | null;
}

export interface LoreKenning {
  id: string;
  source_kind: string;
  stanza_id: string | null;
  inscription_id: string | null;
  inscription_signum: string | null;
  letter_id: string | null;
  unmapped_reason: string | null;
  rune_value_note: string | null;
  edition: string | null;
  normalised: string;
  manuscript: string | null;
  kind: string;
  kind_doubtful: boolean;
  kind_note: string | null;
  reading_uncertain: boolean;
  uncertainty_note: string | null;
  translations: Record<string, LoreKenningTranslation>;
  words: LoreKenningWord[];
  sources: LoreSourceRef[];
}

export interface RuneInscriptionRef {
  inscription_id: string;
  inscription_signum: string | null;
  kenning_id: string;
  expression: string;
  rune_value_note: string | null;
  sources: LoreSourceRef[];
}

export interface RuneFormSummary {
  id: string;
  char: string | null;
  description: string | null;
  region: string | null;
  period: string | null;
  source: string;
}

export interface RuneLinkSummary {
  letter_id: string;
  script_id: string;
  char: string | null;
  name: string | null;
  kind: "same" | "name" | "sign" | "derived";
  direction: "outgoing" | "incoming";
  sources: string[];
  note: string | null;
}

export interface RuneBlock {
  script_id: string;
  script_name: string;
  letter_id: string;
  char: string | null;
  forms: RuneFormSummary[];
  translit: string;
  sounds: string[];
  names: ScriptLetterName[];
  meaning: null | LoreMeaning;
  meaning_script_id: string | null;
  stanzas: LoreStanzaMatch[];
  kennings: LoreKenning[];
  inscriptions: RuneInscriptionRef[];
  related_runes: RuneLinkSummary[];
}

export interface RuneResult {
  query: string;
  pack_installed: boolean;
  pack_missing_notice: string | null;
  licence: string | null;
  blocks: RuneBlock[];
  sources: LoreWork[];
}

export interface PoemResult {
  poems: LorePoemSummary[];
  poem: null | LorePoem;
  licence: string;
  sources: LoreWork[];
}

export interface KenningsResult {
  query: string;
  include_all: boolean;
  licence: string;
  matched_letters: string[];
  items: LoreKenning[];
  sources: LoreWork[];
}

export interface BuildRuneLoreResult {
  path: string;
  size_bytes: number;
  sha256: string;
  poems: number;
  kennings: number;
  meanings: number;
  works: number;
}

export interface PronounceWord {
  word: string;
  status: "pronounced" | "undecided";
  ipa: string | null;
  spoken_ipa: string | null;
  label: "reconstructed";
  origin: "wiktionary" | "rule" | "undecided";
  notes: string[];
  sources: string[];
  refusal_rule?: string;
  reason?: string;
  resolved_lemma?: string;
  resolved_entry_id?: string;
  resolved_slot?: string;
}

export interface VoiceSpeaker {
  name: string;
  source_dataset: string;
  source_licence: string;
  endorsed: boolean;
}

export interface PronounceResult {
  input: string;
  language: string;
  label: "reconstructed";
  ipa: string | null;
  spoken_ipa: string | null;
  origin: "wiktionary" | "rule" | "mixed" | "undecided";
  licence?: string;
  attribution?: string;
  words: PronounceWord[];
  undecided: PronounceWord[];
}

export interface SpeakResult {
  input: string;
  spoken_ipa: string;
  label: "reconstructed";
  out: string | null;
  sample_rate: number;
  samples: number;
  duration_sec: number;
  notice: string;
  speaker: VoiceSpeaker;
}

export interface DataVerifyVoiceResult {
  voice_id: string;
  pack_version: string;
  path: string;
  files: number;
  signed: boolean;
  manifest_sha256: string;
}

export interface DataClearVoiceCacheResult {
  path: string;
  removed_files: number;
  removed_bytes: number;
}

export interface DataInstallVoiceResult {
  voice_id: string;
  pack_version: string;
  path: string;
  files: string[];
  manifest_sha256: string;
  notice: string;
  speaker: VoiceSpeaker;
}

export interface BindruneCombination {
  runes: string;
  letters: string;
  finds: number;
  drawn: boolean;
}

export interface BindrunesSource {
  database: string;
  institution: string;
  licence: string;
  note: string;
}

export interface BindrunesResult {
  script: string;
  combinations: BindruneCombination[];
  source: BindrunesSource;
}

// --- Request types from schemas/cli/requests.schema.json ---

export type SearchMode = "auto" | "headword" | "gloss";

export type Pos = "noun" | "propn" | "verb" | "adj" | "adv" | "pron" | "det" | "num" | "adp" | "cconj" | "part" | "intj" | "x";

export type Separator = "none" | "space" | "single-dot" | "double-dot" | "cross";

export type Direction = "ltr" | "rtl" | "boustrophedon";

export interface SearchRequest {
  query: string;
  language?: string | null;
  mode?: SearchMode;
  limit?: number;
  typos?: boolean;
  attested_only?: boolean;
}

export interface EntryRequest {
  id_or_lemma: string;
  language?: string | null;
  with_runes?: boolean;
}

export interface EtymologyRequest {
  id: string;
  max_depth?: number;
}

export interface DescendantsRequest {
  id: string;
}

export interface ParadigmRequest {
  id: string;
}

export interface AnalyseRequest {
  form: string;
  language?: string | null;
}

export interface AttestsRequest {
  id_or_lemma: string;
  language?: string | null;
  country?: string | null;
  region?: string | null;
  period?: string | null;
  limit?: number | null;
  offset?: number | null;
}

export interface WriteRequest {
  text_or_id: string;
  slot?: string | null;
  pairing?: string | null;
  separator?: null | Separator;
  direction?: null | Direction;
  max_alternatives?: number;
  trace?: boolean;
  bindrunes?: boolean;
}

export interface ReadRequest {
  runes: string;
  pairing?: string | null;
  max_candidates?: number;
}

export interface TranslitRequest {
  text: string;
  script?: string | null;
  reverse?: boolean;
}

export interface CompareRequest {
  words: string[];
  language?: string | null;
}

export interface AlliterateRequest {
  word: string;
  language?: string | null;
  pos?: Pos[];
  limit?: number;
  prefix_skip?: boolean;
  same_vowel?: boolean;
  norse?: boolean;
  same_root?: boolean;
}

export interface RhymeRequest {
  word: string;
  language?: string | null;
  pos?: Pos[];
  limit?: number;
  prefix_skip?: boolean;
  half?: boolean;
  loose?: boolean;
  same_root?: boolean;
}

export interface NameRequest {
  first: string;
  second: string;
  female?: boolean;
  language?: string | null;
  pairing?: string | null;
}

export type MetreStressMark = "stressed" | "unstressed";

export interface MetreWordInput {
  form: string;
  entry_id?: string | null;
  stress?: null | MetreStressMark;
  line_break_after?: boolean;
}

export interface MetreRequest {
  language?: string | null;
  metre?: string | null;
  text?: string | null;
  words?: null | MetreWordInput[];
  inscription?: string | null;
  section?: string | null;
}

export interface RuneRequest {
  query: string;
  script?: string | null;
}

export interface PoemRequest {
  id?: string | null;
}

export interface BindrunesRequest {
  script: string;
}

export interface KenningsRequest {
  query: string;
  script?: string | null;
  all?: boolean;
}

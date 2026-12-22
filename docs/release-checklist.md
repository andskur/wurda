# Release Checklist

Use the reusable checklist below for patch and minor releases of `wurda`. The initial `v0.1.0` launch record is kept at the bottom for reference.

## Reusable Checklist (Patch and Minor Releases)

### 1. Pre-flight

- Confirm CI and Budgets are green on `main`.
- Confirm no release PRs are already open (leave Dependabot PRs alone unless explicitly scoped).
- Confirm engine repos (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-prosody`) have published versions for any new APIs, and publish a signed lexicon pack when the pack format changes. Note: `wurda` currently pins `wurda-prosody` by git revision (`359533f5a025d317ee7adf008be3a4176045e4dc`) with a matching `allow-git` entry in `deny.toml`; replace both with a published crates.io version before releasing `wurda`, and do not release `drottkvaett` until it has been verified against Gade (1995) and Myrvoll (2016).
- Confirm the maintainer's crates.io login still works (`cargo owner --list wurda` and `cargo publish --dry-run --locked`). Never print or copy credentials.

### 2. Version and API Compatibility Check

1. Run `cargo semver-checks check-release -p wurda --baseline-version <PREV>` with default features and with `--features cli`.
   - Zero breaking changes: bump patch (`X.Y.(Z+1)`).
   - Any breaking change: bump minor (`X.(Y+1).0`) and document each break under `Breaking changes` in `docs/release-notes-vX.Y.Z.md`.
2. Confirm the JSON envelope (`format: 1`) and schemas stay backwards-compatible:
   - Run `wurda vectors check` and schema validation tests.
   - Install the previous version into a temporary directory and confirm `--json` output matches byte-for-byte (ignoring only the `"wurda"` version string after bumping) on the released pack for representative entries and paradigms (`entry`, `forms`).

### 3. Release PR

1. Create a branch off `main` (for example `chore/release-vX.Y.Z`).
2. Bump `version` in `Cargo.toml` (and path-dep versions in `wasm/Cargo.toml` and `benches/wasm-probe/Cargo.toml` on minor bumps).
3. Refresh all three lockfiles:
   - `cargo update -p wurda`
   - `cargo update --manifest-path wasm/Cargo.toml -p wurda`
   - `cargo update --manifest-path benches/wasm-probe/Cargo.toml -p wurda`
4. Move `[Unreleased]` in `CHANGELOG.md` to `[X.Y.Z] - <YYYY-MM-DD>`, list all shipped changes, and add comparison links (`[Unreleased]`, `[X.Y.Z]`, and previous releases).
5. Add `docs/release-notes-vX.Y.Z.md` in plain English (no em dashes) with real example output captured from the released `.wpk` pack.
6. Update version strings in `docs/book/src/cli-guide.md` (`wurda info` and JSON example) and any hardcoded version checks in tests so `tests/docs_examples.rs`, `tests/cli_dict.rs`, and `tests/cli_runes.rs` pass.
7. Regenerate conformance vectors (`cargo test --all-features --test conformance_vectors regenerate_vectors -- --ignored`) and confirm `git diff tests/vectors/` only updates version fields.
8. Verify release packaging: `dist plan --output-format=json` still plans all five targets and both installers (`shell` and `powershell`).
9. Verify locally before opening the PR:
   - No tracker IDs or personal names in tracked files.
   - `cargo fmt --all -- --check` (plus `wasm/` and `benches/wasm-probe/`).
   - `cargo clippy --workspace --all-targets --all-features -- -D warnings` (plus `wasm/` and `benches/wasm-probe/` on `wasm32-unknown-unknown`).
   - `cargo test --workspace --all-features`.
   - `cargo check --target wasm32-unknown-unknown` and `node wasm/scripts/generate-types.mjs --check`.
   - `cargo publish --dry-run --locked`.
10. Open the PR, wait for green CI and reviewer approval, and squash-merge with the PR title, deleting the branch.

### 4. Tag and GitHub Release

1. Pull clean up-to-date `main` and confirm CI and Budgets are green.
2. Create an annotated tag and push only that tag:
   ```sh
   git tag -a vX.Y.Z -m "wurda vX.Y.Z"
   git push origin vX.Y.Z
   ```
3. Wait for `.github/workflows/release.yml` to succeed.
4. Confirm the GitHub Release contains all 16 assets:
   - `dist-manifest.json`, `sha256.sum`, `source.tar.gz`, `source.tar.gz.sha256`
   - `wurda-installer.sh`, `wurda-installer.ps1`
   - All 5 target archives and `.sha256` files (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`)
5. Replace the generated release body with `docs/release-notes-vX.Y.Z.md`:
   ```sh
   gh release edit vX.Y.Z --notes-file docs/release-notes-vX.Y.Z.md
   ```

### 5. Publish to crates.io

1. Confirm `X.Y.Z` is not already published on crates.io.
2. From the tagged commit with a clean tree, run:
   ```sh
   cargo publish --locked
   ```
3. Confirm `https://crates.io/api/v1/crates/wurda/X.Y.Z` is live.

### 6. Post-Release Verification and Follow-Ups

1. Verify `cargo install wurda --version X.Y.Z --features cli --locked` into a clean temp dir (and `--features authoring` for `data install`), install the signed data pack with its `.minisig`, and smoke-test `wurda --version`, `wurda entry`, and `wurda forms`.
2. Verify the shell installer from the GitHub Release on Linux with the same commands.
3. Verify docs.rs finishes building `wurda X.Y.Z`.
4. The docs deploy runs from the tag, check that the site shows the new version (`https://andskur.com/wurda/`).
5. If `wurda-web` pins a `wurda` git SHA in `wurda.config.json`, open a PR there bumping it to the release tag commit and run its CI/E2E suite.

---

## Historical Record: v0.1.0

This section records the verification, signing, publishing, and tagging steps completed for `v0.1.0` in `wurda`.

### Release Automation Audit (`v0.1.0`)

Verified on `main`:

- `release-plz.toml`: `changelog_update = true`, `publish = false`, `git_tag_enable = false`, `git_release_enable = false`.
- `.github/workflows/release-pr.yml`: `workflow_dispatch` only, invokes `andskur/wurda-ci/.github/workflows/rust-release.yml` (pinned by commit SHA) running `release-plz release-pr` with `GITHUB_TOKEN` only (zero `crates.io` publish secrets).
- `dist-workspace.toml` and `.github/workflows/release.yml`: `cargo-dist-version = "0.34.0"`, `pr-run-mode = "skip"`, `publish-jobs = []`, `features = ["cli", "authoring"]`, and all 5 targets (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`) plus `shell` and `powershell` installers. `dist plan --output-format=json` passes cleanly locally.

### Step 1: Retire Sibling Checkout After Publishing (No Deploy Key Rotation)

The maintainer decided **not** to rotate the temporary read-only Ed25519 SSH deploy keys (`WURDA_ALPHABET_READ_KEY`, `WURDA_MORPHOLOGY_READ_KEY`, `WURDA_LEXICON_READ_KEY`, `WURDA_PROSODY_READ_KEY`). After engine crates were published to `crates.io` (Step 4), `checkout-siblings`, `*-ref`, and `WURDA_*_READ_KEY` were removed from `.github/workflows/ci.yml`, `.github/workflows/budgets.yml`, and `.github/workflows/integration-heads.yml`, and unused deploy keys and secrets were revoked (leaving only `wurda-lexicon-data`'s read key until `wurda-lexicon` becomes public).

### Step 2: Generate Production Signing Key Pair and Embed Public Key

1. On the release signer's offline/personal machine (never on CI or in git), generate the Ed25519 minisign key pair per [docs/signing.md](signing.md) (pass `-E` on `minisign 2.x` so Ed25519 is selected instead of SLH-DSA):
   ```sh
   minisign -G -E -p wurda-release.pub -s wurda-release.key
   ```
2. Store `wurda-release.key` encrypted with a strong passphrase offline (never commit it or upload it to GitHub Secrets). Record the key ID, public key, fingerprint, and date in the key log.
3. Copy the base64 public key line from `wurda-release.pub` into `BUILTIN_RELEASE_PUBKEY` in `src/cli/loader.rs` (completed for v0.1 with Key ID `92C302CDDA0F3753`, public key committed at [docs/wurda-release.pub](wurda-release.pub)):
   - Note: `src/cli/signing.rs` and `src/cli/authoring.rs` both read `BUILTIN_RELEASE_PUBKEY` from `src/cli/loader.rs`.
4. Merge the PR updating `BUILTIN_RELEASE_PUBKEY` and re-run `cargo test --all-features` (verify `tests/cli_dict.rs` and `tests/cli_sign.rs` pass with a real embedded key).

### Step 3: Finalize and Sign `wurda-lexicon-data` `2026.10.01-1` (Completed)

Completed via `wurda-lexicon-data` release [`2026.10.01-1`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1) (`5,764` entries, `7,790` senses, `178,431` forms, `0` blocking errors, `4,713,081 B` format `2.0` `.wpk`, SHA-256 `e4ff0775b23ceda51c94b91dab7eab7529e8d8de1663b1b1e57e858ba71f0765`, signed offline with key ID `92C302CDDA0F3753`, unsigned draft deleted, `gem-pro-2026-10-01.jsonl.zst` attached).

### Step 4: Publish Engine Crates and Switch `wurda/Cargo.toml` Off Path Deps (Completed)

All five engine crates (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-lexicon-builder`, `wurda-prosody`) are published at `0.1.0` on `crates.io`. Relative `path` overrides were removed in `wurda-lexicon` and `wurda`, `deps-update.yml` was deleted, root `cargo` Dependabot updates were restored, and `dist plan --output-format=json` passes.

### Step 5: Push `v0.1.0` Tag, Publish `wurda` Crate, and Verify Installation (Completed)

1. Tagged `v0.1.0` on clean up-to-date `main` and pushed `origin v0.1.0`.
2. `.github/workflows/release.yml` built all 5 target archives, `wurda-installer.sh`, `wurda-installer.ps1`, `sha256.sum`, and `source.tar.gz`, and published the GitHub Release.
3. Verified CLI installation end-to-end (`wurda --version`, `wurda write hildiz`, `wurda data install <signed.wpk>`, `wurda search sword`, `wurda forms swerdą`, `wurda read ᚺᛁᛚᛞᛁᛉ`).
4. Published `wurda` `0.1.0` to `crates.io` (`cargo publish --locked`).
5. Published `docs/book/` to `gh-pages`.

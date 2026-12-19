# v0.1.0 Release Checklist (Maintainer Only for Keys, Crates, and Tags)

This checklist lists the exact manual and pre-tag verification steps required before the maintainer tags `v0.1.0` in `wurda`. No git tag, `crates.io` publish, or public release has been executed by automated agents.

## Current Release Automation Audit

Verified on `main`:

- `release-plz.toml`: `changelog_update = true`, `publish = false`, `git_tag_enable = false`, `git_release_enable = false`.
- `.github/workflows/release-pr.yml`: `workflow_dispatch` only, invokes `andskur/wurda-ci/.github/workflows/rust-release.yml` (pinned by commit SHA) running `release-plz release-pr` with `GITHUB_TOKEN` only (zero `crates.io` publish secrets).
- `dist-workspace.toml` and `.github/workflows/release.yml`: `cargo-dist-version = "0.34.0"`, `pr-run-mode = "skip"`, `publish-jobs = []`, `features = ["cli", "authoring"]`, and all 5 targets (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`) plus `shell` and `powershell` installers. `dist plan --output-format=json` passes cleanly locally.

## Step 1: Rotate Exposed Deploy Keys Now and Retire Sibling Checkout Later

1. **Immediate action (now, before any release work):** The initial `wurda-ci-readonly` read-only Ed25519 SSH deploy keys (`WURDA_ALPHABET_READ_KEY`, `WURDA_MORPHOLOGY_READ_KEY`, `WURDA_LEXICON_READ_KEY`) were generated during an automated session, so they should be rotated before public release:
   - Generate three fresh Ed25519 SSH key pairs locally on the maintainer's machine (`ssh-keygen -t ed25519`).
   - Replace the `wurda-ci-readonly` / `wurda-lexicon-data-ci-readonly` deploy keys on `andskur/wurda-alphabet`, `andskur/wurda-morphology`, and `andskur/wurda-lexicon`.
   - Replace the `WURDA_ALPHABET_READ_KEY`, `WURDA_MORPHOLOGY_READ_KEY`, and `WURDA_LEXICON_READ_KEY` Actions secrets on `andskur/wurda-lexicon`, `andskur/wurda-lexicon-data` (`WURDA_LEXICON_READ_KEY`), and `andskur/wurda`.
2. **Later cleanup (once crates are published or repos are made public):** Remove `checkout-siblings`, `*-ref`, and `WURDA_*_READ_KEY` from `.github/workflows/ci.yml` and `.github/workflows/budgets.yml`, and revoke the temporary deploy keys and secrets on GitHub.

## Step 2: Generate Production Signing Key Pair and Embed Public Key

1. On the release signer's offline/personal machine (never on CI or in git), generate the Ed25519 minisign key pair per [docs/signing.md](signing.md):
   ```sh
   minisign -G -p wurda-release.pub -s wurda-release.key
   ```
2. Store `wurda-release.key` encrypted with a strong passphrase offline (never commit it or upload it to GitHub Secrets). Record the fingerprint and date in the maintainer's offline key log.
3. Copy the base64 public key line from `wurda-release.pub` into `BUILTIN_RELEASE_PUBKEY` in `src/cli/loader.rs` (line `14`, currently `pub(crate) const BUILTIN_RELEASE_PUBKEY: Option<&str> = None;`):
   - Note: `src/cli/signing.rs` (line `366`) and `src/cli/authoring.rs` (line `220`) both read `BUILTIN_RELEASE_PUBKEY` from `src/cli/loader.rs`.
4. Merge the PR updating `BUILTIN_RELEASE_PUBKEY` and re-run `cargo test --all-features` (verify `tests/cli_dict.rs` and `tests/cli_sign.rs` pass with a real embedded key).

## Step 3: Finalize and Sign `wurda-lexicon-data` `2026.10.01-1`

Follow `wurda-lexicon-data/docs/release-checklist.md`:

1. Ensure `gem-pro-2026-10-01.jsonl.zst` (matching `config/build.toml` SHA-256 `d97df370...`) is uploaded as an asset so clean CI/release builds can fetch it.
2. Complete maintainer and expert reviewer sign-off on draft release `v2026.10.01-1-draft` (`report.md`, `254` curated operations across `193` YAML files, `66` preview blocking errors, `3,455` form diffs, and the `ProtoGermanicDictionary` licensing attribution).
3. Run `wurda build lexicon --config config/build.toml --release --out dist` and confirm zero blocking errors. The CLI writes the updated ID map to `dist/ids/gem-pro.tsv` without mutating the input repository; copy `dist/ids/gem-pro.tsv` into `wurda-lexicon-data/ids/gem-pro.tsv` and commit it after review.
4. Sign `wurda-lexicon-gem-pro-2026.10.01-1.wpk` and `manifest.json` offline using `wurda sign ... --key /path/to/wurda-release.key`, then verify with `wurda verify dist/manifest.json --require-packs` (using embedded `BUILTIN_RELEASE_PUBKEY` or `--pubkey wurda-release.pub`).
5. Delete the unsigned `v2026.10.01-1-draft` draft release first so no draft tag is created, then publish the signed `2026.10.01-1` release in `wurda-lexicon-data`.

## Step 4: Publish Engine Crates and Switch `wurda/Cargo.toml` Off Path Deps

**Important:** `.github/workflows/release.yml` checks out only `andskur/wurda`, so `cargo-dist` builds on tag push will fail unless sibling path dependencies in `wurda/Cargo.toml` are replaced by published crates on `crates.io`.

1. Reserve crate names (`cargo owner` / `crates.io` checks) and publish in strict dependency order from clean `main` commits matching the pinned SHAs:
   - `wurda-alphabet` `0.1.0` (commit `42e0f0626bdbb77fb8cfcdc4acdabec7fa03d798` or newer `main`)
   - `wurda-morphology` `0.1.0` (commit `b5c0bd341cb14ff15b9c8aaf7032fae7e81b07f4` or newer `main`)
   - `wurda-lexicon` `0.1.0` (commit `518d7b8a7b71d2400a3bc8f22574472910cd23bf` or newer `main`)
2. In `wurda/Cargo.toml` (lines `21-24`) and `wurda/Cargo.toml` `[dev-dependencies]` (line `30`), remove `path = "../..."` so `wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, and `wurda-lexicon-builder` resolve from `crates.io` `0.1.0` (and keep `benches/wasm-probe/Cargo.toml` resolving `wurda` locally via `path = "../.."`).
   - Once the engine crates resolve from crates.io, drop the `path = "../…"` overrides, restore the root `cargo` block in `.github/dependabot.yml` of wurda and wurda-lexicon, and delete `deps-update.yml`.
3. Run `cargo update` to refresh `Cargo.lock` and `benches/wasm-probe/Cargo.lock`, confirm `cargo deny --all-features check advisories licenses bans sources`, `cargo test --all-features`, `dist plan`, and CI (`CI` + `Budgets`) all pass on `main`.
4. Confirm `CHANGELOG.md` and `docs/release-notes-v0.1.md` accurately reflect the final shipped SHA, public key status, and `2026.10.01-1` data release URL.

## Step 5: Push `v0.1.0` Tag, Publish `wurda` Crate, and Verify Installation (Maintainer Only)

1. From clean up-to-date `main` in `wurda`:
   ```sh
   git tag -s v0.1.0 -m "wurda v0.1.0"   # or annotated git tag v0.1.0
   git push origin v0.1.0
   ```
2. Wait for `.github/workflows/release.yml` to build all 5 target archives, `wurda-installer.sh`, `wurda-installer.ps1`, `sha256.sum`, and `source.tar.gz`, and publish the GitHub Release (replacing or augmenting the generated release body with `docs/release-notes-v0.1.md`).
3. Verify CLI installation end-to-end on target OSes:
   - macOS (`aarch64-apple-darwin` / `x86_64-apple-darwin`): run `wurda-installer.sh`, `wurda --version`, `wurda write hildiz`, `wurda data install <signed.wpk>`, `wurda search sword`, `wurda forms swerdą`, `wurda read ᚺᛁᛚᛞᛁᛉ`.
   - Linux (`x86_64-unknown-linux-gnu`): same verification via `wurda-installer.sh`.
   - Windows (`x86_64-pc-windows-msvc`): run `wurda-installer.ps1` and verify basic `wurda --version` and pack commands.
4. Publish `wurda` `0.1.0` to `crates.io` (`cargo publish --locked`).
5. Confirm/publish `docs/book/`, flip public repository visibility where ready, and publish the release announcement and community posts.

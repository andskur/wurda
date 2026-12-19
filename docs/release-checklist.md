# v0.1.0 Release Checklist

This checklist records the verification, signing, publishing, and tagging steps for `v0.1.0` in `wurda`. Steps 1 through 4 are complete; Step 5 tags `v0.1.0`, verifies release binaries, and publishes `wurda` `0.1.0`.

## Current Release Automation Audit

Verified on `main`:

- `release-plz.toml`: `changelog_update = true`, `publish = false`, `git_tag_enable = false`, `git_release_enable = false`.
- `.github/workflows/release-pr.yml`: `workflow_dispatch` only, invokes `andskur/wurda-ci/.github/workflows/rust-release.yml` (pinned by commit SHA) running `release-plz release-pr` with `GITHUB_TOKEN` only (zero `crates.io` publish secrets).
- `dist-workspace.toml` and `.github/workflows/release.yml`: `cargo-dist-version = "0.34.0"`, `pr-run-mode = "skip"`, `publish-jobs = []`, `features = ["cli", "authoring"]`, and all 5 targets (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`) plus `shell` and `powershell` installers. `dist plan --output-format=json` passes cleanly locally.

## Step 1: Retire Sibling Checkout After Publishing (No Deploy Key Rotation)

The maintainer decided **not** to rotate the temporary read-only Ed25519 SSH deploy keys (`WURDA_ALPHABET_READ_KEY`, `WURDA_MORPHOLOGY_READ_KEY`, `WURDA_LEXICON_READ_KEY`, `WURDA_PROSODY_READ_KEY`). After engine crates were published to `crates.io` (Step 4), `checkout-siblings`, `*-ref`, and `WURDA_*_READ_KEY` were removed from `.github/workflows/ci.yml`, `.github/workflows/budgets.yml`, and `.github/workflows/integration-heads.yml`, and unused deploy keys and secrets were revoked (leaving only `wurda-lexicon-data`'s read key until `wurda-lexicon` becomes public).

## Step 2: Generate Production Signing Key Pair and Embed Public Key

1. On the release signer's offline/personal machine (never on CI or in git), generate the Ed25519 minisign key pair per [docs/signing.md](signing.md) (pass `-E` on `minisign 2.x` so Ed25519 is selected instead of SLH-DSA):
   ```sh
   minisign -G -E -p wurda-release.pub -s wurda-release.key
   ```
2. Store `wurda-release.key` encrypted with a strong passphrase offline (never commit it or upload it to GitHub Secrets). Record the key ID, public key, fingerprint, and date in the key log.
3. Copy the base64 public key line from `wurda-release.pub` into `BUILTIN_RELEASE_PUBKEY` in `src/cli/loader.rs` (completed for v0.1 with Key ID `92C302CDDA0F3753`, public key committed at [docs/wurda-release.pub](wurda-release.pub)):
   - Note: `src/cli/signing.rs` and `src/cli/authoring.rs` both read `BUILTIN_RELEASE_PUBKEY` from `src/cli/loader.rs`.
4. Merge the PR updating `BUILTIN_RELEASE_PUBKEY` and re-run `cargo test --all-features` (verify `tests/cli_dict.rs` and `tests/cli_sign.rs` pass with a real embedded key).

## Step 3: Finalize and Sign `wurda-lexicon-data` `2026.10.01-1` (Completed)

Completed via `wurda-lexicon-data` release [`2026.10.01-1`](https://github.com/andskur/wurda-lexicon-data/releases/tag/2026.10.01-1) (`5,764` entries, `7,790` senses, `178,431` forms, `0` blocking errors, `4,713,081 B` format `2.0` `.wpk`, SHA-256 `e4ff0775b23ceda51c94b91dab7eab7529e8d8de1663b1b1e57e858ba71f0765`, signed offline with key ID `92C302CDDA0F3753`, unsigned draft deleted, `gem-pro-2026-10-01.jsonl.zst` attached).

## Step 4: Publish Engine Crates and Switch `wurda/Cargo.toml` Off Path Deps (Completed)

All five engine crates (`wurda-alphabet`, `wurda-morphology`, `wurda-lexicon`, `wurda-lexicon-builder`, `wurda-prosody`) are published at `0.1.0` on `crates.io`. Relative `path` overrides were removed in `wurda-lexicon` and `wurda`, `deps-update.yml` was deleted, root `cargo` Dependabot updates were restored, and `dist plan --output-format=json` passes.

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

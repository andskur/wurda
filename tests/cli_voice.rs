//! Integration tests for `wurda pronounce`, `wurda speak`, and `wurda data install-voice`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;
use sha2::{Digest, Sha256};

fn wurda_bin() -> &'static str {
    env!("CARGO_BIN_EXE_wurda")
}

fn temp_dir(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wurda-cli-voice-{prefix}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sha256_hex(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in d {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn validate_envelope(json_text: &str) -> Value {
    let val: Value = serde_json::from_str(json_text).expect("valid JSON envelope");
    let schema_raw = include_str!("../schemas/cli/envelope.schema.json");
    let schema: Value = serde_json::from_str(schema_raw).expect("valid envelope schema");
    let validator = jsonschema::validator_for(&schema).expect("compile envelope schema");
    let errors: Vec<String> = validator.iter_errors(&val).map(|e| e.to_string()).collect();
    assert!(
        errors.is_empty(),
        "envelope schema validation failed: {errors:?}\nvalue={val}"
    );
    val
}

#[test]
fn pronounce_word_line_refusal_and_json_schema() {
    let empty_data = temp_dir("empty");

    // Old Norse settled convention: ulfr -> /ˈulvr̩/
    let out = Command::new(wurda_bin())
        .args([
            "--data",
            empty_data.to_str().unwrap(),
            "pronounce",
            "ulfr",
            "--lang",
            "non",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("/ˈulvr̩/"), "stdout={stdout}");
    assert!(stdout.contains("reconstructed"), "stdout={stdout}");
    assert!(stdout.contains("by rule"), "stdout={stdout}");

    // Multi-word line JSON validated against envelope.schema.json.
    let out = Command::new(wurda_bin())
        .args([
            "--data",
            empty_data.to_str().unwrap(),
            "--json",
            "pronounce",
            "Deyr fé, deyja frændr",
            "--lang",
            "non",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = validate_envelope(&String::from_utf8(out.stdout).unwrap());
    assert_eq!(env["ok"], true);
    assert_eq!(env["command"], "pronounce");
    assert_eq!(env["result"]["label"], "reconstructed");
    assert_eq!(env["result"]["words"].as_array().unwrap().len(), 4);

    // Undecided Old Frisian unmacroned word refuses with exit code 3 in both human and JSON mode.
    let out = Command::new(wurda_bin())
        .args([
            "--data",
            empty_data.to_str().unwrap(),
            "pronounce",
            "fara",
            "--lang",
            "ofs",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("fara"), "stderr={stderr}");
    assert!(stderr.contains("vowel length"), "stderr={stderr}");

    let out = Command::new(wurda_bin())
        .args([
            "--data",
            empty_data.to_str().unwrap(),
            "--json",
            "pronounce",
            "fara",
            "--lang",
            "ofs",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let env = validate_envelope(&String::from_utf8(out.stdout).unwrap());
    assert_eq!(env["ok"], false);
    assert_eq!(env["command"], "pronounce");

    let _ = fs::remove_dir_all(&empty_data);
}

#[test]
fn pronounce_prefers_installed_wiktionary_json() {
    let data = temp_dir("wikt");
    let wikt_json = serde_json::json!({
        "licence": "CC BY-SA 4.0",
        "source": {
            "name": "English Wiktionary via kaikki.org (wiktextract)",
            "dump_date": "2026-10-01"
        },
        "entries": [
            {
                "lemma": "dagaz",
                "ipa": "/ˈdɑ.ɣɑz/",
                "variants": [{ "ipa": "/ˈdɑ.ɣɑz/" }],
                "source": "enwiktionary:2026-10-01:Reconstruction:Proto-Germanic/dagaz"
            }
        ]
    });
    fs::write(
        data.join("pronunciation-gem-pro.json"),
        serde_json::to_vec(&wikt_json).unwrap(),
    )
    .unwrap();

    let out = Command::new(wurda_bin())
        .args([
            "--data",
            data.to_str().unwrap(),
            "--json",
            "pronounce",
            "dagaz",
            "--lang",
            "gem-pro",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = validate_envelope(&String::from_utf8(out.stdout).unwrap());
    assert_eq!(env["result"]["origin"], "wiktionary");
    assert_eq!(env["result"]["licence"], "CC BY-SA 4.0");
    assert!(
        env["result"]["attribution"]
            .as_str()
            .unwrap()
            .contains("2026-10-01")
    );
    assert_eq!(env["result"]["words"][0]["origin"], "wiktionary");
    assert_eq!(env["result"]["words"][0]["label"], "reconstructed");
    assert_eq!(env["result"]["ipa"], "ˈdɑ.ɣɑz");

    let out_human = Command::new(wurda_bin())
        .args([
            "--data",
            data.to_str().unwrap(),
            "pronounce",
            "dagaz",
            "--lang",
            "gem-pro",
        ])
        .output()
        .unwrap();
    assert!(out_human.status.success());
    let human_stdout = String::from_utf8(out_human.stdout).unwrap();
    assert!(
        human_stdout.contains("CC BY-SA 4.0"),
        "stdout={human_stdout}"
    );
    assert!(human_stdout.contains("2026-10-01"), "stdout={human_stdout}");

    // Malformed pronunciation-<lang>.json must fail rather than silently fall back.
    fs::write(data.join("pronunciation-gem-pro.json"), b"{not valid json").unwrap();
    let bad = Command::new(wurda_bin())
        .args([
            "--data",
            data.to_str().unwrap(),
            "pronounce",
            "dagaz",
            "--lang",
            "gem-pro",
        ])
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("invalid JSON"),
        "stderr={}",
        String::from_utf8_lossy(&bad.stderr)
    );

    let _ = fs::remove_dir_all(&data);
}

#[test]
fn data_install_voice_verifies_hash_and_size_locally() {
    let src = temp_dir("voice-src");
    let dest = temp_dir("voice-dest");
    let payload = b"hello voice file".to_vec();
    fs::write(src.join("sample.bin"), &payload).unwrap();
    let speaker = serde_json::json!({
        "name": "Test Speaker",
        "source_dataset": "Test Dataset",
        "source_licence": "CC0-1.0",
        "endorsed": false
    });
    let notice = "Synthetic test voice. Not endorsed.";
    let manifest = serde_json::json!({
        "format_version": 1,
        "pack_version": "test-1",
        "voice_id": "free-man-2",
        "speaker": speaker,
        "notice": notice,
        "files": [
            {
                "path": "sample.bin",
                "size": payload.len(),
                "sha256": sha256_hex(&payload),
            }
        ]
    });
    fs::write(
        src.join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();

    // Unsigned local manifest must fail without --allow-unsigned.
    let out_unsigned = Command::new(wurda_bin())
        .args([
            "data",
            "install-voice",
            "--from-dir",
            src.to_str().unwrap(),
            "--dest",
            dest.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out_unsigned.status.code(), Some(6));

    let out = Command::new(wurda_bin())
        .args([
            "--json",
            "data",
            "install-voice",
            "--from-dir",
            src.to_str().unwrap(),
            "--dest",
            dest.to_str().unwrap(),
            "--allow-unsigned",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains(notice), "stderr={stderr}");
    let env = validate_envelope(&String::from_utf8(out.stdout).unwrap());
    assert_eq!(env["command"], "data install-voice");
    assert_eq!(env["result"]["notice"], notice);
    assert_eq!(env["result"]["speaker"]["endorsed"], false);
    assert_eq!(fs::read(dest.join("sample.bin")).unwrap(), payload);

    // Upgrade must swap directories atomically and drop files omitted by the new manifest.
    let payload2 = b"second version".to_vec();
    fs::write(src.join("next.bin"), &payload2).unwrap();
    let manifest2 = serde_json::json!({
        "format_version": 1,
        "pack_version": "test-2",
        "voice_id": "free-man-2",
        "speaker": speaker,
        "notice": notice,
        "files": [
            {
                "path": "next.bin",
                "size": payload2.len(),
                "sha256": sha256_hex(&payload2),
            }
        ]
    });
    fs::write(
        src.join("manifest.json"),
        serde_json::to_vec(&manifest2).unwrap(),
    )
    .unwrap();
    let out_upg = Command::new(wurda_bin())
        .args([
            "data",
            "install-voice",
            "--from-dir",
            src.to_str().unwrap(),
            "--dest",
            dest.to_str().unwrap(),
            "--allow-unsigned",
        ])
        .output()
        .unwrap();
    assert!(
        out_upg.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_upg.stderr)
    );
    assert!(dest.join("next.bin").is_file());
    assert!(
        !dest.join("sample.bin").exists(),
        "dropped file sample.bin should be removed after atomic swap"
    );

    // Plain http:// URL must be rejected.
    let out_http = Command::new(wurda_bin())
        .args([
            "data",
            "install-voice",
            "--manifest",
            "http://example.com/manifest.json",
            "--dest",
            dest.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out_http.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&out_http.stderr).contains("https://"));

    // Tampered hash must fail with exit code 6.
    let bad_dest = temp_dir("voice-bad-dest");
    let mut bad_manifest = manifest.clone();
    bad_manifest["files"][0]["sha256"] = serde_json::json!("0".repeat(64));
    fs::write(
        src.join("manifest.json"),
        serde_json::to_vec(&bad_manifest).unwrap(),
    )
    .unwrap();
    let out = Command::new(wurda_bin())
        .args([
            "data",
            "install-voice",
            "--from-dir",
            src.to_str().unwrap(),
            "--dest",
            bad_dest.to_str().unwrap(),
            "--allow-unsigned",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(6));

    // Path traversal must fail with exit code 6.
    let mut trav_manifest = manifest;
    trav_manifest["files"][0]["path"] = serde_json::json!("../escape.bin");
    fs::write(
        src.join("manifest.json"),
        serde_json::to_vec(&trav_manifest).unwrap(),
    )
    .unwrap();
    let out = Command::new(wurda_bin())
        .args([
            "data",
            "install-voice",
            "--from-dir",
            src.to_str().unwrap(),
            "--dest",
            bad_dest.to_str().unwrap(),
            "--allow-unsigned",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(6));

    let _ = fs::remove_dir_all(&src);
    let _ = fs::remove_dir_all(&dest);
    let _ = fs::remove_dir_all(&bad_dest);
}

#[test]
fn speak_missing_pack_or_feature_never_downloads() {
    let data = temp_dir("speak-empty");
    let out = Command::new(wurda_bin())
        .args([
            "--data",
            data.to_str().unwrap(),
            "speak",
            "ulfr",
            "--lang",
            "non",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(4));
    let stderr = String::from_utf8_lossy(&out.stderr);
    #[cfg(feature = "speak")]
    {
        assert!(stderr.contains("834 MB"), "stderr={stderr}");
        assert!(
            stderr.contains(
                "wurda data install-voice --manifest https://github.com/wurdanet/wurda-voice/releases/download/voice-free-man-2-2026.12.3/manifest.json"
            ),
            "stderr={stderr}"
        );
        assert!(stderr.contains("never downloads"), "stderr={stderr}");
    }
    #[cfg(not(feature = "speak"))]
    {
        assert!(
            stderr.contains("cargo install wurda --features speak"),
            "stderr={stderr}"
        );
        assert!(stderr.contains("ORT_LIB_PATH"), "stderr={stderr}");
        assert!(!stderr.contains("speaking download"), "stderr={stderr}");
    }
    let _ = fs::remove_dir_all(&data);
}

#[test]
fn speak_help_contains_full_notice_and_non_endorsement() {
    let out = Command::new(wurda_bin())
        .args(["speak", "--help"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("Thorsten Müller"), "stdout={stdout}");
    assert!(stdout.contains("has not endorsed"), "stdout={stdout}");
    assert!(stdout.contains("CC0 4a"), "stdout={stdout}");
    assert!(stdout.contains("--no-cache"), "stdout={stdout}");
}

#[test]
fn data_verify_voice_and_clear_voice_cache() {
    let src = temp_dir("verify-src");
    let dest_parent = temp_dir("verify-parent");
    let dest = dest_parent.join("free-man-2");
    let cache_root = temp_dir("clear-cache");
    let payload = b"hello verify file".to_vec();
    fs::write(src.join("sample.bin"), &payload).unwrap();
    let manifest = serde_json::json!({
        "format_version": 1,
        "pack_version": "test-1",
        "voice_id": "free-man-2",
        "speaker": {
            "name": "Test Speaker",
            "source_dataset": "Test Dataset",
            "source_licence": "CC0-1.0",
            "endorsed": false
        },
        "notice": "Synthetic test voice. Not endorsed.",
        "files": [
            {
                "path": "sample.bin",
                "size": payload.len(),
                "sha256": sha256_hex(&payload),
            }
        ]
    });
    fs::write(
        src.join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();

    let inst = Command::new(wurda_bin())
        .args([
            "data",
            "install-voice",
            "--from-dir",
            src.to_str().unwrap(),
            "--dest",
            dest.to_str().unwrap(),
            "--allow-unsigned",
        ])
        .output()
        .unwrap();
    assert!(
        inst.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&inst.stderr)
    );
    assert!(
        dest_parent.join("free-man-2.verified.json").is_file(),
        "install-voice must write verification record next to pack"
    );

    // Unsigned verify fails without --allow-unsigned.
    let v_noflag = Command::new(wurda_bin())
        .args([
            "data",
            "verify-voice",
            "--voice-dir",
            dest.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(v_noflag.status.code(), Some(6));

    // Verify succeeds with --allow-unsigned and emits valid JSON envelope.
    let v_ok = Command::new(wurda_bin())
        .args([
            "--json",
            "data",
            "verify-voice",
            "--voice-dir",
            dest.to_str().unwrap(),
            "--allow-unsigned",
        ])
        .output()
        .unwrap();
    assert!(
        v_ok.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&v_ok.stderr)
    );
    let env = validate_envelope(&String::from_utf8(v_ok.stdout).unwrap());
    assert_eq!(env["command"], "data verify-voice");
    assert_eq!(env["result"]["files"], 1);
    assert_eq!(env["result"]["signed"], false);

    // Same-size corruption fails verify-voice with exit 6.
    let mut bad = payload.clone();
    bad[0] ^= 0xFF;
    assert_eq!(bad.len(), payload.len());
    fs::write(dest.join("sample.bin"), &bad).unwrap();
    let v_bad = Command::new(wurda_bin())
        .args([
            "data",
            "verify-voice",
            "--voice-dir",
            dest.to_str().unwrap(),
            "--allow-unsigned",
        ])
        .output()
        .unwrap();
    assert_eq!(v_bad.status.code(), Some(6));
    assert!(
        String::from_utf8_lossy(&v_bad.stderr).contains("SHA-256 mismatch"),
        "stderr={}",
        String::from_utf8_lossy(&v_bad.stderr)
    );
    assert!(
        !dest_parent.join("free-man-2.verified.json").exists(),
        "verify-voice failure must remove stale verification record"
    );

    // Missing pack fails with exit 4.
    let missing = dest_parent.join("does-not-exist");
    let v_miss = Command::new(wurda_bin())
        .args([
            "data",
            "verify-voice",
            "--voice-dir",
            missing.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(v_miss.status.code(), Some(4));

    // clear-voice-cache removes only cache-named .wav and .tmp.* files, keeping user WAVs.
    let speak_cache = cache_root.join("speak");
    fs::create_dir_all(&speak_cache).unwrap();
    let hex_key = "a".repeat(64);
    let cache_wav = speak_cache.join(format!("{hex_key}.wav"));
    let cache_tmp = speak_cache.join(format!(".{hex_key}.tmp.1.0"));
    let user_wav = speak_cache.join("user.wav");
    fs::write(&cache_wav, b"fake").unwrap();
    fs::write(&cache_tmp, b"tmp").unwrap();
    fs::write(&user_wav, b"keep").unwrap();
    let clr = Command::new(wurda_bin())
        .env("WURDA_CACHE", &cache_root)
        .args(["--json", "data", "clear-voice-cache"])
        .output()
        .unwrap();
    assert!(
        clr.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&clr.stderr)
    );
    let cenv = validate_envelope(&String::from_utf8(clr.stdout).unwrap());
    assert_eq!(cenv["command"], "data clear-voice-cache");
    assert_eq!(cenv["result"]["removed_files"], 2);
    assert!(!cache_wav.exists());
    assert!(!cache_tmp.exists());
    assert!(user_wav.exists(), "unrelated user.wav must not be deleted");

    // Second clear succeeds cleanly when folder is empty.
    let clr2 = Command::new(wurda_bin())
        .env("WURDA_CACHE", cache_root.join("nonexistent"))
        .args(["data", "clear-voice-cache"])
        .output()
        .unwrap();
    assert!(clr2.status.success());

    let _ = fs::remove_dir_all(&src);
    let _ = fs::remove_dir_all(&dest_parent);
    let _ = fs::remove_dir_all(&cache_root);
}

#[cfg(feature = "speak")]
#[test]
fn speak_rejects_same_size_damage_and_missing_pack_even_with_cache() {
    let root = temp_dir("speak-integrity");
    let pack_dir = root.join("free-man-2");
    let cache_dir = root.join("cache");
    let speak_cache = cache_dir.join("speak");
    fs::create_dir_all(&pack_dir).unwrap();
    fs::create_dir_all(&speak_cache).unwrap();

    let style = vec![0u8; 510 * 256 * 4];
    let pool = vec![0u8; 1024 * 4];
    let tokens = b"a 43\n".to_vec();
    let dummy = b"onnx".to_vec();
    let mut files = Vec::new();
    for (name, bytes, lic) in [
        ("kokoro_d.onnx", &dummy, "Apache-2.0"),
        ("wavlm_enc6.onnx", &dummy, "CC-BY-SA-3.0"),
        ("hifigan_vocoder.onnx", &dummy, "MIT"),
        ("kokoro_tokens.txt", &tokens, "Apache-2.0"),
        ("em_alex.bin", &style, "Apache-2.0"),
        ("thorsten_pool.bin", &pool, "CC0-1.0 AND CC-BY-SA-3.0"),
    ] {
        fs::write(pack_dir.join(name), bytes).unwrap();
        files.push(serde_json::json!({
            "name": name,
            "path": name,
            "size": bytes.len(),
            "sha256": sha256_hex(bytes),
            "licence": lic,
        }));
    }
    let manifest = serde_json::json!({
        "format_version": 1,
        "pack_version": "test-1",
        "voice_id": "free-man-2",
        "kokoro_sample_rate": 24000,
        "output_sample_rate": 16000,
        "speaker": {
            "name": "Test Speaker",
            "source_dataset": "Test Dataset",
            "source_licence": "CC0-1.0",
            "endorsed": false
        },
        "notice": "Synthetic test voice. Not endorsed.",
        "pool": { "rows": 1, "cols": 1024, "dtype": "float32" },
        "files": files,
    });
    let manifest_bytes = serde_json::to_vec(&manifest).unwrap();
    fs::write(pack_dir.join("manifest.json"), &manifest_bytes).unwrap();

    // First verify-voice writes a matching .verified.json sidecar.
    let v_ok = Command::new(wurda_bin())
        .args([
            "data",
            "verify-voice",
            "--voice-dir",
            pack_dir.to_str().unwrap(),
            "--allow-unsigned",
        ])
        .output()
        .unwrap();
    assert!(
        v_ok.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&v_ok.stderr)
    );
    assert!(root.join("free-man-2.verified.json").is_file());

    // (a) Same-size damage with an updated mtime invalidates the record and fails with SHA-256 mismatch.
    let kok = pack_dir.join("kokoro_d.onnx");
    fs::write(&kok, b"xxxx").unwrap();
    let f = fs::File::open(&kok).unwrap();
    f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(2))
        .unwrap();
    drop(f);
    let bad_out = Command::new(wurda_bin())
        .env("WURDA_CACHE", &cache_dir)
        .args([
            "speak",
            "a",
            "--ipa",
            "--voice-dir",
            pack_dir.to_str().unwrap(),
            "--out",
            root.join("out.wav").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!bad_out.status.success());
    let stderr = String::from_utf8_lossy(&bad_out.stderr);
    assert!(stderr.contains("SHA-256 mismatch"), "stderr={stderr}");

    // (b) Valid cached WAV under the exact computed key serves a hit without loading dummy ONNX models,
    // --no-cache bypasses it, and a missing model file still refuses even with that valid cache entry.
    fs::write(&kok, &dummy).unwrap();
    let cached_wav = wurda_speak::encode_wav_i16(&[0.05, -0.05, 0.02, -0.02], 16_000).unwrap();
    let settings = wurda_speak::SpeakSettings::default();
    let key_payload = serde_json::json!({
        "cache_format": 1u32,
        "engine_version": wurda_speak::VERSION,
        "wurda_version": env!("CARGO_PKG_VERSION"),
        "ort_lib_path": "",
        "manifest_sha256": sha256_hex(&manifest_bytes),
        "spoken_ipa": "a",
        "is_word": true,
        "speed_bits": settings.speed.to_bits(),
        "style_offset": settings.style_offset,
        "r_symbol": settings.r_symbol.to_string(),
        "mix_alpha_bits": settings.mix_alpha.to_bits(),
        "top_k": settings.top_k,
        "cut_pause_fraction_bits": settings.cut_pause_fraction.to_bits(),
        "lead_pad_24k": settings.lead_pad_24k,
        "fade_samples_16k": settings.fade_samples_16k,
        "peak_target_bits": settings.peak_target.to_bits(),
        "carrier_prefix": settings.carrier_prefix,
        "carrier_suffix": settings.carrier_suffix,
        "intra_threads": settings.intra_threads,
    });
    let cache_key = sha256_hex(&serde_json::to_vec(&key_payload).unwrap());
    fs::write(speak_cache.join(format!("{cache_key}.wav")), &cached_wav).unwrap();

    let hit_wav_path = root.join("hit.wav");
    let hit_out = Command::new(wurda_bin())
        .env("WURDA_CACHE", &cache_dir)
        .env_remove("ORT_LIB_PATH")
        .args([
            "speak",
            "a",
            "--ipa",
            "--voice-dir",
            pack_dir.to_str().unwrap(),
            "--out",
            hit_wav_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        hit_out.status.success(),
        "cache hit should succeed without loading dummy ONNX models: stderr={}",
        String::from_utf8_lossy(&hit_out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&hit_out.stdout).contains("Wrote"),
        "stdout={}",
        String::from_utf8_lossy(&hit_out.stdout)
    );
    assert_eq!(fs::read(&hit_wav_path).unwrap(), cached_wav);

    let hit_json_wav_path = root.join("hit_json.wav");
    let hit_json = Command::new(wurda_bin())
        .env("WURDA_CACHE", &cache_dir)
        .env_remove("ORT_LIB_PATH")
        .args([
            "--json",
            "speak",
            "a",
            "--ipa",
            "--voice-dir",
            pack_dir.to_str().unwrap(),
            "--out",
            hit_json_wav_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        hit_json.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&hit_json.stderr)
    );
    let jenv = validate_envelope(&String::from_utf8(hit_json.stdout).unwrap());
    assert_eq!(jenv["result"]["samples"], 4);
    assert_eq!(jenv["result"]["sample_rate"], 16_000);
    assert_eq!(jenv["result"]["spoken_ipa"], "a");
    assert_eq!(fs::read(&hit_json_wav_path).unwrap(), cached_wav);

    let nocache_out = Command::new(wurda_bin())
        .env("WURDA_CACHE", &cache_dir)
        .env_remove("ORT_LIB_PATH")
        .args([
            "speak",
            "a",
            "--ipa",
            "--no-cache",
            "--voice-dir",
            pack_dir.to_str().unwrap(),
            "--out",
            root.join("nocache.wav").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        !nocache_out.status.success(),
        "--no-cache must bypass cache and fail on dummy ONNX model"
    );

    fs::remove_file(&kok).unwrap();
    let miss_out = Command::new(wurda_bin())
        .env("WURDA_CACHE", &cache_dir)
        .env_remove("ORT_LIB_PATH")
        .args([
            "speak",
            "a",
            "--ipa",
            "--voice-dir",
            pack_dir.to_str().unwrap(),
            "--out",
            root.join("out2.wav").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!miss_out.status.success());
    let miss_stderr = String::from_utf8_lossy(&miss_out.stderr);
    assert!(
        miss_stderr.contains("missing"),
        "expected missing-file error, got stderr={miss_stderr}"
    );

    let _ = fs::remove_dir_all(&root);
}

#[cfg(all(feature = "speak", feature = "authoring"))]
#[test]
fn speak_undecided_speaks_nothing_and_install_voice_resumes_http() {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use wurda_lexicon_builder::MinisignKeyPair;

    let data = temp_dir("speak-undecided");
    let out = Command::new(wurda_bin())
        .args([
            "--data",
            data.to_str().unwrap(),
            "speak",
            "fara",
            "--lang",
            "ofs",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("fara"), "stderr={stderr}");
    assert!(stderr.contains("nothing was spoken"), "stderr={stderr}");

    // Resumable HTTP test using a local TcpListener and a throwaway minisign test key.
    let payload = b"0123456789abcdefTESTDATA_RESUME_OK".to_vec();
    let half = payload.len() / 2;
    let notice = "Synthetic HTTP test voice. Not endorsed.";
    let manifest = serde_json::json!({
        "format_version": 1,
        "pack_version": "http-test-1",
        "voice_id": "free-man-2",
        "speaker": {
            "name": "Test Speaker",
            "source_dataset": "Test Dataset",
            "source_licence": "CC0-1.0",
            "endorsed": false
        },
        "notice": notice,
        "files": [
            {
                "path": "chunk.bin",
                "size": payload.len(),
                "sha256": sha256_hex(&payload),
            }
        ]
    });
    let manifest_bytes = serde_json::to_vec(&manifest).unwrap();
    let kp = MinisignKeyPair::from_seed([0x44; 32], *b"TESTKEY9");
    let sig_text = kp
        .sign_bytes(&manifest_bytes, "wurda-test-key-do-not-trust", "test")
        .unwrap();
    let pub_path = data.join("test.pub");
    fs::write(
        &pub_path,
        format!("untrusted comment: test\n{}\n", kp.public_key_base64()),
    )
    .unwrap();

    let dest_parent = temp_dir("http-parent");
    let dest = dest_parent.join("free-man-2");
    let parts = dest_parent.join("free-man-2.parts");
    fs::create_dir_all(&parts).unwrap();
    fs::write(parts.join("chunk.bin.part"), &payload[..half]).unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let saw_range = Arc::new(AtomicBool::new(false));
    let saw_range_srv = Arc::clone(&saw_range);
    let m_srv = manifest_bytes.clone();
    let s_srv = sig_text.clone().into_bytes();
    let p_srv = payload.clone();

    let srv = thread::spawn(move || {
        for _ in 0..3 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut req_line = String::new();
            reader.read_line(&mut req_line).unwrap();
            let mut range_hdr: Option<usize> = None;
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap() == 0 || h == "\r\n" || h == "\n" {
                    break;
                }
                if let Some(val) = h.to_ascii_lowercase().strip_prefix("range: bytes=")
                    && let Some(num) = val.trim().split('-').next()
                {
                    range_hdr = num.parse().ok();
                }
            }
            if req_line.contains("/manifest.json.minisig ") {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    s_srv.len()
                );
                stream.write_all(hdr.as_bytes()).unwrap();
                stream.write_all(&s_srv).unwrap();
            } else if req_line.contains("/manifest.json ") {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    m_srv.len()
                );
                stream.write_all(hdr.as_bytes()).unwrap();
                stream.write_all(&m_srv).unwrap();
            } else if req_line.contains("/chunk.bin ") {
                let start = range_hdr.unwrap_or(0);
                if start == half {
                    saw_range_srv.store(true, Ordering::SeqCst);
                    let body = &p_srv[start..];
                    let hdr = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        p_srv.len() - 1,
                        p_srv.len(),
                        body.len()
                    );
                    stream.write_all(hdr.as_bytes()).unwrap();
                    stream.write_all(body).unwrap();
                } else {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        p_srv.len()
                    );
                    stream.write_all(hdr.as_bytes()).unwrap();
                    stream.write_all(&p_srv).unwrap();
                }
            }
        }
    });

    // Without WURDA_TEST_ALLOW_LOOPBACK_HTTP=1, loopback http:// must also be rejected.
    let url = format!("http://127.0.0.1:{port}/manifest.json");
    let out_blocked = Command::new(wurda_bin())
        .args([
            "data",
            "install-voice",
            "--manifest",
            &url,
            "--dest",
            dest.to_str().unwrap(),
            "--pubkey",
            pub_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out_blocked.status.code(), Some(3));

    let out = Command::new(wurda_bin())
        .env("WURDA_TEST_ALLOW_LOOPBACK_HTTP", "1")
        .args([
            "--json",
            "data",
            "install-voice",
            "--manifest",
            &url,
            "--dest",
            dest.to_str().unwrap(),
            "--pubkey",
            pub_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    srv.join().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = validate_envelope(&String::from_utf8(out.stdout).unwrap());
    assert_eq!(env["command"], "data install-voice");
    assert_eq!(env["result"]["notice"], notice);
    assert!(
        saw_range.load(Ordering::SeqCst),
        "server did not receive Range resume header"
    );
    assert_eq!(fs::read(dest.join("chunk.bin")).unwrap(), payload);

    // Mismatched Content-Range on 206 resume must fail and remove the poisoned .part file.
    let bad_parent = temp_dir("http-bad-cr");
    let bad_dest = bad_parent.join("free-man-2");
    let bad_parts = bad_parent.join("free-man-2.parts");
    fs::create_dir_all(&bad_parts).unwrap();
    fs::write(bad_parts.join("chunk.bin.part"), &payload[..half]).unwrap();
    let listener2 = TcpListener::bind("127.0.0.1:0").unwrap();
    let port2 = listener2.local_addr().unwrap().port();
    let m2 = manifest_bytes;
    let s2 = sig_text.into_bytes();
    let p2 = payload;
    let srv2 = thread::spawn(move || {
        for _ in 0..3 {
            let (mut stream, _) = listener2.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut req_line = String::new();
            reader.read_line(&mut req_line).unwrap();
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap() == 0 || h == "\r\n" || h == "\n" {
                    break;
                }
            }
            if req_line.contains("/manifest.json.minisig ") {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    s2.len()
                );
                stream.write_all(hdr.as_bytes()).unwrap();
                stream.write_all(&s2).unwrap();
            } else if req_line.contains("/manifest.json ") {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    m2.len()
                );
                stream.write_all(hdr.as_bytes()).unwrap();
                stream.write_all(&m2).unwrap();
            } else if req_line.contains("/chunk.bin ") {
                let body = &p2[1..];
                let hdr = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 1-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    p2.len() - 1,
                    p2.len(),
                    body.len()
                );
                stream.write_all(hdr.as_bytes()).unwrap();
                stream.write_all(body).unwrap();
            }
        }
    });
    let url2 = format!("http://127.0.0.1:{port2}/manifest.json");
    let out_cr = Command::new(wurda_bin())
        .env("WURDA_TEST_ALLOW_LOOPBACK_HTTP", "1")
        .args([
            "data",
            "install-voice",
            "--manifest",
            &url2,
            "--dest",
            bad_dest.to_str().unwrap(),
            "--pubkey",
            pub_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    srv2.join().unwrap();
    assert!(!out_cr.status.success());
    assert!(
        String::from_utf8_lossy(&out_cr.stderr).contains("Content-Range"),
        "stderr={}",
        String::from_utf8_lossy(&out_cr.stderr)
    );
    assert!(!bad_parts.join("chunk.bin.part").exists());

    let _ = fs::remove_dir_all(&data);
    let _ = fs::remove_dir_all(&dest_parent);
    let _ = fs::remove_dir_all(&bad_parent);
}

#[cfg(all(feature = "speak", feature = "authoring"))]
#[test]
fn install_voice_flat_github_release_layout_installs_all_11_files() {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::thread;
    use wurda_lexicon_builder::MinisignKeyPair;

    let flat_files: Vec<(&str, Vec<u8>)> = vec![
        ("kokoro_d.onnx", b"fake-kokoro".to_vec()),
        ("kokoro_tokens.txt", b"a 1\n".to_vec()),
        ("em_alex.bin", b"alex".to_vec()),
        ("wavlm_enc6.onnx", b"fake-wavlm".to_vec()),
        ("hifigan_vocoder.onnx", b"fake-vocoder".to_vec()),
        ("thorsten_pool.bin", b"pool".to_vec()),
        ("ATTRIBUTION.md", b"# Attribution\n".to_vec()),
        ("Apache-2.0.txt", b"Apache License 2.0\n".to_vec()),
        ("CC-BY-SA-3.0.txt", b"CC BY-SA 3.0\n".to_vec()),
        ("CC0-1.0.txt", b"CC0 1.0\n".to_vec()),
        ("MIT-knn-vc.txt", b"MIT License\n".to_vec()),
    ];

    let manifest_entries: Vec<serde_json::Value> = flat_files
        .iter()
        .map(|(name, bytes)| {
            serde_json::json!({
                "name": name,
                "path": name,
                "size": bytes.len(),
                "sha256": sha256_hex(bytes),
            })
        })
        .collect();
    let manifest = serde_json::json!({
        "format_version": 1,
        "pack_version": "2026.12.3",
        "voice_id": "free-man-2",
        "speaker": {
            "name": "Test Speaker",
            "source_dataset": "Test Dataset",
            "source_licence": "CC0-1.0",
            "endorsed": false
        },
        "notice": "Synthetic flat release test voice.",
        "files": manifest_entries,
    });
    let manifest_bytes = serde_json::to_vec(&manifest).unwrap();
    let kp = MinisignKeyPair::from_seed([0x55; 32], *b"TESTKEYA");
    let sig_bytes = kp
        .sign_bytes(&manifest_bytes, "wurda-test-key", "flat-test")
        .unwrap()
        .into_bytes();

    let prefix = "/releases/download/voice-free-man-2-2026.12.3/";
    let mut routes: std::collections::BTreeMap<String, Vec<u8>> = std::collections::BTreeMap::new();
    routes.insert(format!("{prefix}manifest.json"), manifest_bytes);
    routes.insert(format!("{prefix}manifest.json.minisig"), sig_bytes);
    for (name, bytes) in &flat_files {
        routes.insert(format!("{prefix}{name}"), bytes.clone());
    }
    let total_reqs = routes.len();
    let routes = Arc::new(routes);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let routes_srv = Arc::clone(&routes);

    let srv = thread::spawn(move || {
        for _ in 0..total_reqs {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut req_line = String::new();
            reader.read_line(&mut req_line).unwrap();
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap() == 0 || h == "\r\n" || h == "\n" {
                    break;
                }
            }
            let path = req_line.split_whitespace().nth(1).unwrap_or("");
            if let Some(body) = routes_srv.get(path) {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(hdr.as_bytes()).unwrap();
                stream.write_all(body).unwrap();
            } else {
                stream
                    .write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .unwrap();
            }
        }
    });

    let tmp = temp_dir("flat-gh-release");
    let pub_path = tmp.join("test.pub");
    fs::write(
        &pub_path,
        format!("untrusted comment: test\n{}\n", kp.public_key_base64()),
    )
    .unwrap();
    let dest = tmp.join("free-man-2");
    let url = format!("http://127.0.0.1:{port}{prefix}manifest.json");
    let out = Command::new(wurda_bin())
        .env("WURDA_TEST_ALLOW_LOOPBACK_HTTP", "1")
        .args([
            "--json",
            "data",
            "install-voice",
            "--manifest",
            &url,
            "--dest",
            dest.to_str().unwrap(),
            "--pubkey",
            pub_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    srv.join().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    for (name, bytes) in &flat_files {
        let installed = fs::read(dest.join(name))
            .unwrap_or_else(|e| panic!("missing installed file {name}: {e}"));
        assert_eq!(installed, *bytes, "content mismatch for {name}");
    }
    assert!(dest.join("manifest.json").is_file());
    assert!(dest.join("manifest.json.minisig").is_file());

    let _ = fs::remove_dir_all(&tmp);
}

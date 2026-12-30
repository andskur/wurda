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

    // Undecided Old Frisian unmacroned word refuses with exit code 3.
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

    let _ = fs::remove_dir_all(&empty_data);
}

#[test]
fn pronounce_prefers_installed_wiktionary_json() {
    let data = temp_dir("wikt");
    let wikt_json = serde_json::json!({
        "entries": [
            {
                "lemma": "dagaz",
                "ipa": "/ˈdɑ.ɣɑz/",
                "variants": [{ "ipa": "/ˈdɑ.ɣɑz/" }]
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
    assert_eq!(env["result"]["words"][0]["origin"], "wiktionary");
    assert_eq!(env["result"]["words"][0]["label"], "reconstructed");
    assert_eq!(env["result"]["ipa"], "ˈdɑ.ɣɑz");

    let _ = fs::remove_dir_all(&data);
}

#[test]
fn data_install_voice_verifies_hash_and_size_locally() {
    let src = temp_dir("voice-src");
    let dest = temp_dir("voice-dest");
    let payload = b"hello voice file".to_vec();
    fs::write(src.join("sample.bin"), &payload).unwrap();
    let manifest = serde_json::json!({
        "format_version": 1,
        "pack_version": "test-1",
        "voice_id": "free-man-2",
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

    let out = Command::new(wurda_bin())
        .args([
            "--json",
            "data",
            "install-voice",
            "--from-dir",
            src.to_str().unwrap(),
            "--dest",
            dest.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = validate_envelope(&String::from_utf8(out.stdout).unwrap());
    assert_eq!(env["command"], "data install-voice");
    assert_eq!(fs::read(dest.join("sample.bin")).unwrap(), payload);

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
        assert!(stderr.contains("install-voice"), "stderr={stderr}");
        assert!(stderr.contains("never downloads"), "stderr={stderr}");
    }
    #[cfg(not(feature = "speak"))]
    {
        assert!(stderr.contains("speak"), "stderr={stderr}");
    }
    let _ = fs::remove_dir_all(&data);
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
    let manifest = serde_json::json!({
        "format_version": 1,
        "pack_version": "http-test-1",
        "voice_id": "free-man-2",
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

    let dest = temp_dir("http-dest");
    fs::write(dest.join("chunk.bin.part"), &payload[..half]).unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let saw_range = Arc::new(AtomicBool::new(false));
    let saw_range_srv = Arc::clone(&saw_range);
    let m_srv = manifest_bytes.clone();
    let s_srv = sig_text.into_bytes();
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

    let url = format!("http://127.0.0.1:{port}/manifest.json");
    let out = Command::new(wurda_bin())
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
    assert!(
        saw_range.load(Ordering::SeqCst),
        "server did not receive Range resume header"
    );
    assert_eq!(fs::read(dest.join("chunk.bin")).unwrap(), payload);

    let _ = fs::remove_dir_all(&data);
    let _ = fs::remove_dir_all(&dest);
}

use std::{fs, process::Command};

use serde_json::Value;
use solana_keypair::{Keypair, Signer, read_keypair_file};
use tempfile::tempdir;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ADDRESS: &str = "EHqmfkN89RJ7Y33CXM6uCzhVeuywHoJXZZLszBHHZy7o";

fn command() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_generate_keypair"));
    cmd.env_remove("CLICOLOR_FORCE").env("NO_COLOR", "1");
    cmd
}

fn success(cmd: &mut Command) -> String {
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout).unwrap()
}

fn failure(cmd: &mut Command) -> String {
    let output = cmd.output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
    String::from_utf8(output.stderr).unwrap()
}

fn json(args: &[&str]) -> Vec<Value> {
    let text = success(
        command()
            .env_remove("NO_COLOR")
            .env("CLICOLOR_FORCE", "1")
            .args(args)
            .arg("--json"),
    );
    serde_json::from_str(&text).unwrap()
}

#[test]
fn text_keeps_the_existing_format() {
    let text = success(command().args(["-m", PHRASE]));
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 6);
    assert_eq!(lines[0], "=== Keypair 1 ===");
    assert_eq!(lines[1], format!("Public address (Base58): {ADDRESS}"));
    assert!(lines[2].starts_with("Public key (JSON array, 32 bytes): ["));
    assert!(lines[3].starts_with("Secret key (Base58, 64 bytes): "));
    assert!(lines[4].starts_with("Secret key (JSON array, 64 bytes): ["));
    assert!(lines[5].is_empty());
    assert!(!text.contains(PHRASE));

    let batch = success(command().args(["-m", PHRASE, "-n", "2"]));
    assert_eq!(
        batch,
        format!("{text}{}", text.replace("Keypair 1", "Keypair 2"))
    );
}

#[test]
fn random_batch_has_matching_encodings_and_distinct_addresses() {
    let rows = json(&["--num", "3"]);
    assert_eq!(rows.len(), 3);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row["index"], i + 1);
        assert!(row.get("mnemonic").is_none() && row.get("word_count").is_none());
        let kp =
            Keypair::try_from_base58_string(row["secret_key_base58"].as_str().unwrap()).unwrap();
        assert_eq!(row["public_address"], kp.pubkey().to_string());
        assert_eq!(row["public_key"], serde_json::json!(kp.pubkey().to_bytes()));
        assert_eq!(
            row["secret_key"],
            serde_json::json!(kp.to_bytes().as_slice())
        );
        assert!(
            rows[..i]
                .iter()
                .all(|other| other["public_address"] != row["public_address"])
        );
    }
}

#[test]
fn generated_phrases_round_trip_with_passphrase() {
    for count in [12, 15, 18, 21, 24] {
        let rows = json(&["-m", "-w", &count.to_string(), "-p", "example", "-n", "2"]);
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0]["public_address"], rows[1]["public_address"]);
        for row in rows {
            let phrase = row["mnemonic"].as_str().unwrap();
            assert_eq!(phrase.split_whitespace().count(), count);
            assert_eq!(row["word_count"], count);
            let derived = json(&["--mnemonic", phrase, "--passphrase", "example"]);
            assert_eq!(row["public_address"], derived[0]["public_address"]);
        }
    }
}

#[test]
fn supplied_phrase_repeats_without_echoing_inputs() {
    let rows = json(&["--mnemonic", PHRASE, "-n", "2", "--words", "13"]);
    assert_eq!(rows.len(), 2);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row["index"], i + 1);
        assert_eq!(row["public_address"], ADDRESS);
        assert_eq!(row.as_object().unwrap().len(), 5);
        assert!(!row.to_string().contains(PHRASE));
    }
    let text = success(command().args(["-j", "-m", PHRASE, "-p", "TREZOR"]));
    assert!(!text.contains("TREZOR"));
    let single: Vec<Value> = serde_json::from_str(&text).unwrap();
    assert_eq!(single.len(), 1);
    assert_eq!(
        single[0]["public_address"],
        "6UChi37U4BGomEQR665JZNjTM2PiHcUmBCD3e7TD366v"
    );
}

#[test]
fn recovery_preserves_original_phrase_and_passphrase_bytes() {
    let rows = json(&["-m", &format!("  {PHRASE}"), "-p", "démo"]);
    assert_eq!(
        rows[0]["public_address"],
        "EMi5gqsk74dnCRTgfwVgxy4MjqytBKEHbCt7Wp8X6Ryo"
    );
}

#[test]
fn zero_count_has_no_records() {
    assert!(json(&["-n", "0"]).is_empty());
    assert!(success(command().args(["-n", "0"])).is_empty());
}

#[test]
fn invalid_inputs_fail_before_printing() {
    for phrase in ["invalid phrase", &"abandon ".repeat(12)] {
        let err = failure(command().args(["-m", phrase, "-j"]));
        assert!(err.contains("invalid BIP39 mnemonic"));
        assert!(!err.contains(phrase));
    }
    assert!(failure(command().args(["-m", "-w", "13"])).contains("--words"));
}

#[test]
fn wallet_matches_solana_and_cannot_be_overwritten() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("wallet.json");
    let text = success(command().args(["-m", PHRASE, "--out"]).arg(&path));
    assert_eq!(text, format!("Public address (Base58): {ADDRESS}\n"));
    let bytes = fs::read(&path).unwrap();
    let wallet: Vec<u8> = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(wallet.len(), 64);
    assert_eq!(
        read_keypair_file(&path).unwrap().pubkey().to_string(),
        ADDRESS
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    failure(command().arg("-o").arg(&path));
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn new_mnemonic_wallet_shows_only_phrase_and_address() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("new.json");
    let text = success(command().args(["-m", "-o"]).arg(&path));
    let mut lines = text.lines();
    let phrase = lines
        .next()
        .unwrap()
        .strip_prefix("Mnemonic (12 words): ")
        .unwrap();
    let address = read_keypair_file(path).unwrap().pubkey().to_string();
    assert_eq!(
        lines.next().unwrap(),
        format!("Public address (Base58): {address}")
    );
    assert!(lines.next().is_none());
    assert_eq!(json(&["-m", phrase])[0]["public_address"], address);
}

#[test]
fn invalid_export_never_creates_a_wallet() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("wallet.json");
    for args in [
        &["-n", "0"][..],
        &["-n", "2"],
        &["--json"],
        &["-m", "bad phrase"],
    ] {
        failure(command().args(args).arg("-o").arg(&path));
        assert!(!path.exists());
    }
    failure(
        command()
            .arg("-o")
            .arg(dir.path().join("missing/wallet.json")),
    );
}

#[cfg(unix)]
#[test]
fn wallet_export_refuses_dangling_symlinks() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("target");
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    failure(command().arg("--out").arg(&link));
    assert!(!target.exists());
}

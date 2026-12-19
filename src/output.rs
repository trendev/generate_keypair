use std::{fs::OpenOptions, io::Write, ops::RangeInclusive, path::Path};

use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;
use solana_keypair::{Keypair, Signer};

use crate::Cli;

#[derive(Serialize)]
struct Record<'a> {
    index: usize,
    public_address: String,
    public_key: [u8; 32],
    secret_key_base58: String,
    secret_key: &'a [u8],
    #[serde(skip_serializing_if = "Option::is_none")]
    mnemonic: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    word_count: Option<usize>,
}

fn write_address(
    out: &mut impl Write,
    address: &str,
    mnemonic: Option<&str>,
    words: usize,
) -> Result<()> {
    if let Some(phrase) = mnemonic {
        writeln!(out, "Mnemonic ({words} words): {phrase}")?;
    }
    writeln!(out, "Public address (Base58): {}", address.blue())?;
    Ok(())
}

fn write_wallet(path: &Path, secret: &[u8]) -> Result<()> {
    let bytes = serde_json::to_vec(secret)?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .with_context(|| format!("could not create wallet {}", path.display()))?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .with_context(|| {
            format!(
                "failed to save wallet {} (file may be incomplete)",
                path.display()
            )
        })?;
    Ok(())
}

pub(super) fn write_keypair(
    out: &mut impl Write,
    cli: &Cli,
    kp: &Keypair,
    mnemonic: Option<&str>,
    indices: RangeInclusive<usize>,
) -> Result<()> {
    let public = kp.pubkey();
    let secret = kp.to_bytes();
    if let Some(path) = &cli.out {
        write_wallet(path, &secret)?;
        return write_address(out, &public.to_string(), mnemonic, cli.words);
    }

    let mut record = Record {
        index: *indices.start(),
        public_address: public.to_string(),
        public_key: public.to_bytes(),
        secret_key_base58: kp.to_base58_string(),
        secret_key: &secret,
        mnemonic,
        word_count: mnemonic.map(|_| cli.words),
    };
    if cli.json {
        for i in indices {
            record.index = i;
            out.write_all(if i == 1 { b"[" } else { b"," })?;
            serde_json::to_writer(&mut *out, &record)?;
        }
    } else {
        // Only the header changes when a supplied phrase is repeated.
        let mut body = Vec::with_capacity(768);
        write_address(&mut body, &record.public_address, mnemonic, cli.words)?;
        write!(body, "Public key (JSON array, 32 bytes): ")?;
        serde_json::to_writer(&mut body, &record.public_key)?;
        writeln!(
            body,
            "\nSecret key (Base58, 64 bytes): {}",
            record.secret_key_base58.purple()
        )?;
        write!(body, "Secret key (JSON array, 64 bytes): ")?;
        serde_json::to_writer(&mut body, record.secret_key)?;
        body.extend_from_slice(b"\n\n");
        for i in indices {
            writeln!(out, "{}", format!("=== Keypair {i} ===").yellow())?;
            out.write_all(&body)?;
        }
    }
    Ok(())
}

use std::{
    io::{self, BufWriter, Write},
    path::PathBuf,
};

use anyhow::{Result, anyhow, ensure};
use bip39::{Language, Mnemonic, MnemonicType};
use clap::Parser;
use solana_keypair::{Keypair, keypair_from_seed_phrase_and_passphrase};

mod output;

#[derive(Parser)]
#[command(
    version,
    about = "Generate Solana Ed25519 keypairs or derive them from English BIP39 mnemonics without a derivation path.",
    after_help = "Text and JSON output include secret keys. Wallet files are unencrypted.\nUse only test phrases in command-line examples. Arguments may be visible to others."
)]
struct Cli {
    /// Number of results. A supplied phrase repeats the same keypair.
    #[arg(short, long, default_value_t = 1)]
    num: usize,

    /// Generate a new mnemonic or derive from a quoted phrase.
    #[arg(short, long, value_name = "PHRASE")]
    mnemonic: Option<Option<String>>,

    /// BIP39 passphrase for generated or supplied mnemonics.
    #[arg(short, long, default_value = "", hide_default_value = true)]
    passphrase: String,

    /// Word count for new mnemonics only (12, 15, 18, 21, or 24).
    #[arg(short, long, default_value_t = 12)]
    words: usize,

    /// Write a JSON array with secret keys and any generated mnemonics.
    #[arg(short, long, conflicts_with = "out")]
    json: bool,

    /// Create one Solana wallet file. Print the address and any generated mnemonic.
    #[arg(short, long, value_name = "FILE")]
    out: Option<PathBuf>,
}

fn derive(phrase: &str, passphrase: &str) -> Result<Keypair> {
    keypair_from_seed_phrase_and_passphrase(phrase, passphrase)
        .map_err(|e| anyhow!("failed to derive keypair: {e}"))
}

fn run(cli: &Cli, out: &mut impl Write) -> Result<()> {
    ensure!(cli.out.is_none() || cli.num == 1, "--out requires --num 1");

    match &cli.mnemonic {
        Some(Some(phrase)) => {
            Mnemonic::from_phrase(phrase, Language::English)
                .map_err(|e| anyhow!("invalid BIP39 mnemonic: {e}"))?;
            // Keep the original input bytes for compatibility with existing wallets.
            let kp = derive(phrase, &cli.passphrase)?;
            output::write_keypair(out, cli, &kp, None, 1..=cli.num)?;
        }
        Some(None) if cli.num > 0 => {
            let kind = MnemonicType::for_word_count(cli.words)
                .map_err(|_| anyhow!("invalid --words value; allowed: 12, 15, 18, 21, 24"))?;
            for i in 1..=cli.num {
                let mnemonic = Mnemonic::new(kind, Language::English);
                let kp = derive(mnemonic.phrase(), &cli.passphrase)?;
                output::write_keypair(out, cli, &kp, Some(mnemonic.phrase()), i..=i)?;
            }
        }
        _ => {
            for i in 1..=cli.num {
                output::write_keypair(out, cli, &Keypair::new(), None, i..=i)?;
            }
        }
    }

    if cli.json {
        writeln!(out, "{}", if cli.num == 0 { "[]" } else { "]" })?;
    }
    out.flush()?;
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    run(&cli, &mut BufWriter::new(io::stdout().lock()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_writes_return_errors() {
        for args in [vec!["generate_keypair"], vec!["generate_keypair", "--json"]] {
            let mut buffer = [0; 8];
            assert!(run(&Cli::parse_from(args), &mut buffer.as_mut_slice()).is_err());
        }
    }
}

# generate_keypair

Generate random Solana Ed25519 keypairs, create English BIP39 mnemonics, or recover a keypair from a mnemonic and optional passphrase. The CLI works locally without an RPC connection and uses **no derivation path**.

> [!WARNING]
> **Text and JSON output include secret keys.** Anyone with a secret key can use the wallet. Keep output out of logs, shared terminals, screenshots, and version control. Wallet files are [unencrypted](https://solana.com/docs/intro/installation/solana-cli-basics), even when you use a BIP39 passphrase. Command-line arguments can appear in shell history and [process listings](https://cwe.mitre.org/data/definitions/214.html). Use only disposable test data in the examples below.

## Install

Use Rust and Cargo **1.89 or newer**. To install the executable on your Cargo path, run these commands from a shell.

```sh
git clone https://github.com/trendev/generate_keypair.git
cd generate_keypair
cargo install --path . --locked
generate_keypair --version
generate_keypair --help
```

For a local build, run `cargo build --release --locked` and substitute `./target/release/generate_keypair` for `generate_keypair` below. Use the release binary for large batches.

## Choose a mode

| Command | Result |
| --- | --- |
| `generate_keypair` | One random keypair |
| `generate_keypair -n 10` | Ten independent random keypairs |
| `generate_keypair -m` | A new 12-word mnemonic and its keypair |
| `generate_keypair -m -w 24 -n 3` | Three new 24-word mnemonics with distinct keypairs |
| `generate_keypair -m -p "demo only"` | A new mnemonic with a passphrase applied during derivation |
| `generate_keypair -m "$phrase"` | The keypair for a supplied phrase, defined below |

### Recover a test keypair

This is a **public test phrase**. Never send funds to this address. Quote the full phrase so the shell passes it as one argument.

```sh
phrase="abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
generate_keypair --mnemonic "$phrase"
```

The public address should be `EHqmfkN89RJ7Y33CXM6uCzhVeuywHoJXZZLszBHHZy7o`. To try a passphrase or repeat the same keypair, run the following in the same shell.

```sh
generate_keypair -m "$phrase" --passphrase TREZOR
generate_keypair -m "$phrase" --num 2
```

- The passphrase changes the address. Recovery requires the exact phrase and passphrase, including whitespace and Unicode spelling. The CLI validates the mnemonic and passes the original text to Solana for derivation.
- A supplied phrase always derives one keypair. Increasing `--num` repeats it. There is no account index.
- A wallet that uses a path such as `m/44'/501'/0'/0'` can produce a different address from the same words. Verify the address before use.

## Options

| Short | Long | Behavior |
| --- | --- | --- |
| `-n` | `--num N` | Number of results. Defaults to 1. Zero produces no records. |
| `-m` | `--mnemonic [PHRASE]` | Omit the value to generate a phrase. Supply a quoted phrase to recover a keypair. |
| `-w` | `--words N` | New mnemonics only. Accepts 12 (default), 15, 18, 21, or 24. |
| `-p` | `--passphrase TEXT` | Optional BIP39 passphrase for either mnemonic mode. Defaults to the empty string. Ignored in random mode. |
| `-j` | `--json` | Stream one JSON array to stdout. Conflicts with `--out`. |
| `-o` | `--out FILE` | Create one Solana wallet file. Requires exactly one result and a new filename. |
| `-h` | `--help` | Show help. |
| `-V` | `--version` | Show the installed version. |

## Output and examples

### Read text or process JSON

Default text output groups results under numbered headers. Each block contains a Base58 public address, the public key as a byte array, and the 64-byte keypair in Base58 and JSON byte-array form. Newly generated mnemonics appear above the address. The CLI omits supplied phrases and passphrases from results.

Use `--json` for scripts. These examples use [jq](https://jqlang.org/) to display only public information. The pipe still carries secret keys.

```sh
generate_keypair --json | jq -r '.[0].public_address'
generate_keypair -n 5 -j | jq -r '.[] | [.index, .public_address] | @tsv'
generate_keypair -m -w 18 -j | jq '.[0] | {word_count, public_address}'
```

The top level is always an array, even for one keypair. `--num 0 --json` returns `[]`. Records have the following fields.

| Field | Value |
| --- | --- |
| `index` | Result number starting at 1 |
| `public_address` | Base58 public key |
| `public_key` | Array of 32 bytes |
| `secret_key_base58` | Base58 encoding of the full 64-byte keypair |
| `secret_key` | Array of 64 bytes, the 32-byte secret followed by the public key |
| `mnemonic`, `word_count` | English phrase and number of words, present only for newly generated phrases |

### Export a Solana wallet

Use `--out` to create a wallet containing just the 64-byte JSON array. The command prints the public address and, when generating a mnemonic, the new phrase. Save the phrase separately if you need it for recovery. The wallet file contains neither the phrase nor the passphrase.

```sh
wallet_dir="$(mktemp -d)"
generate_keypair --out "$wallet_dir/random.json"
generate_keypair -m -w 24 -o "$wallet_dir/from-mnemonic.json"
```

These example files are in a temporary directory. For a permanent wallet, choose a private location outside your repository. On Unix, new wallet files request owner-only read/write permissions (`0600`).

With the Solana CLI installed, verify that each address matches the corresponding address printed during export.

```sh
solana-keygen pubkey "$wallet_dir/random.json"
solana-keygen pubkey "$wallet_dir/from-mnemonic.json"
```

### Troubleshooting

- **Invalid mnemonic** — Use `-m` or `--mnemonic`. A single dash in `-mnemonic` makes the CLI interpret `nemonic` as a phrase. Check the word list, length, and checksum.
- **Wallet creation failed** — Choose a new filename in an existing writable directory. Existing files and symlinks are refused. Use `--out` without `--json` and with `--num 1`.
- **Script failed** — Errors go to stderr with a nonzero exit status. Check the exit status before consuming output, since an interrupted write can leave incomplete data.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

To measure single-threaded throughput without terminal rendering, run each command several times and compare median elapsed times on the same machine.

```sh
time ./target/release/generate_keypair -n 10000 > /dev/null
time ./target/release/generate_keypair -m -n 200 > /dev/null
time ./target/release/generate_keypair -m "$phrase" -n 50000 > /dev/null
```

The last command uses the public test phrase from the recovery example. Each batch streams results with bounded memory. Repeated derivations reuse the same keypair.

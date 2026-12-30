
Official CI and release builds target Linux x86_64 and Windows x86_64. macOS is no longer supported. Any macOS archives or instructions below refer to historical releases only.
<p align="center">
  <img src="https://diegopn.github.io/potoo-site/src/assets/images/language-interpreter-icon.svg?v=1c651ca7" alt="Potoo IDE language interpreter icon" width="120" />
</p>

<h1 align="center">Glossa Interpreter</h1>

<p align="center">An independent Rust interpreter library and command-line runner for the Greek ΓΛΩΣΣΑ pseudolanguage.</p>

<p align="center">
  <a href="https://github.com/diegopn/potoo-glossa-interpreter/releases">Releases</a> ·
  <a href="https://ebooks.edu.gr/ebooks/v/html/8547/2718/Pliroforiki_G-Lykeiou_html-empl/">Official senior-high-school Informatics textbook</a>
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white"></a>
  <a href="https://doc.rust-lang.org/cargo/"><img alt="Cargo" src="https://img.shields.io/badge/Cargo-DEA584?style=for-the-badge&logo=rust&logoColor=white"></a>
  <img alt="Rust library" src="https://img.shields.io/badge/Rust_library-4A86CF?style=for-the-badge">
  <img alt="CLI" src="https://img.shields.io/badge/CLI-6A4C93?style=for-the-badge">
</p>

Practice Greek school algorithms from the official ΓΛΩΣΣΑ textbook with a standalone runner or Rust library.

**Key features**

- Use textbook program structure, typed variables, constants, and one-based arrays.
- Evaluate arithmetic, comparisons, logical operators, and textbook math functions.
- Write branches, counted and conditional loops, procedures, and typed functions.
- Pass scalar and whole-array arguments to recursive subprograms.
- Provide ΓΡΑΨΕ and ΔΙΑΒΑΣΕ through the host; execution has no filesystem or network access.


ΓΛΩΣΣΑ is the curricular pseudolanguage described in the official Greek Informatics textbook. This interpreter implements the programming language material in chapters 7–10 and remains independent of desktop interfaces. Editor integration requires separate verification.

## Language reference

The implementation covers the textbook program structure: `ΠΡΟΓΡΑΜΜΑ`, optional `ΣΤΑΘΕΡΕΣ` and `ΜΕΤΑΒΛΗΤΕΣ` sections, `ΑΡΧΗ`, and `ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ`. It supports symbolic constants; integer, real, character, and logical values; typed variables; one-based fixed-size arrays with one or more dimensions; and declarations in programs and subprograms.

Expressions include arithmetic, integer `DIV` and `MOD`, exponentiation, comparisons, logical `ΟΧΙ`, `ΚΑΙ`, and `Ή`, parentheses, and the textbook functions `ΗΜ`, `ΣΥΝ`, `ΕΦ`, `Τ_Ρ`, `ΛΟΓ`, `Ε`, `Α_Μ`, and `Α_Τ`. `ΛΟΓ` is the natural logarithm. `ΓΡΑΨΕ` and `ΔΙΑΒΑΣΕ` use the public host interface.

Control flow includes `ΑΝ`, `ΑΛΛΙΩΣ_ΑΝ`, `ΑΛΛΙΩΣ`, and `ΤΕΛΟΣ_ΑΝ`; `ΕΠΙΛΕΞΕ` with discrete cases, inclusive ranges, and an optional default case; `ΟΣΟ ... ΕΠΑΝΑΛΑΒΕ`; `ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ ... ΜΕΧΡΙΣ_ΟΤΟΥ`; and inclusive integer and real `ΓΙΑ ... ΑΠΟ ... ΜΕΧΡΙ ... ΜΕ_ΒΗΜΑ` loops. The historical `ΕΠΑΝΑΛΑΒΕ` suffix is accepted for compatibility.

Identifiers may use Greek or Latin letters, digits, and underscores. Keywords and identifiers are case-insensitive. A line beginning with `!` is a comment. A continuation line begins with `&` and continues the preceding source line.

Procedures and typed functions support scalar and whole-array parameters, local constants and variables, recursion, and function results assigned to the function's name. Procedure variable arguments are copied into the call and copied back after a successful call. Function arguments are input-only. Subprogram scope is local; main-program variables are not visible in subprograms, and constants are local to each program or subprogram.

The textbook says selection cases may use ranges but does not establish one spelling. This implementation accepts `ΠΕΡΙΠΤΩΣΗ ΑΠΟ start ΜΕΧΡΙ end` and `start..end` as inclusive range forms. Decimal points and unambiguous decimal commas are accepted in real literals. The textbook lists trigonometric functions without an angle unit; radians are an implementation convention.

## Library API

The crate exposes `parse`, `execute`, and `run`. A host supplies input and output, so an embedding application can connect the language to its own interface. Execution checks names, types, and signatures throughout the program before any host interaction, including in unused routines and branches. Value-dependent errors remain runtime errors. Execution is isolated from filesystem, network, and process operations.

### Cooperative debugging

Call `execute_debug(&program, &mut host, &mut debugger)` with an implementation
of `Debugger`. The first executable statement is reported before it runs.
`DebugAction::Step` reports the next statement, including repeated loop
headers. `Continue` runs until `is_breakpoint` selects a line, and `Stop`
returns a source-located runtime error with the message `execution stopped`.
`should_stop` is polled at statement and loop boundaries. Blocking host input
and output require cancellation support in the host itself.

Events contain the source span, call depth, current frame name, and variables.
Arrays carry their dimensions and up to 64 row-major values. Uninitialized cells
have no value. Suspended callers are included in `callers` from outermost to
innermost. Normal execution does not collect debug snapshots. A host can wait
for a user action inside `before_statement` on a worker thread.

## Command-line runner

Pass one UTF-8 source file to `potoo-glossa`:

    potoo-glossa program.glossa

The console host reads one line for each `ΔΙΑΒΑΣΕ` instruction. For multiple input targets, it splits the line on whitespace and accepts double-quoted fields containing spaces. Double a quote inside a quoted field to include it, for example `"New York" Paris`. Each `ΓΡΑΨΕ` instruction prints values separated by spaces and ends with a newline. Other hosts can define their own input and output behavior.

## Limits and conventions

The parser caps nested blocks and expression parsing at 16 levels, and expression trees at 48 levels. Execution caps active subprogram calls at 256 and total statements, loop steps, and live scalar or array cells, including argument snapshots, at one million. Counted-loop bounds and step are evaluated once before the loop; the control variable is assigned before the first test and updated after each iteration, including the final increment. A loop variable cannot be modified or reused inside the loop body.

The runtime supports textbook array declarations with positive literal or integer-constant extents. Scalar procedure arguments must match the declared type. Whole-array arguments must match element type and dimensions. Numeric input and output formatting is delegated to the selected host.

## Development

Use Rust 1.93 or later. From the repository root, run:

    cargo fmt --all -- --check
    cargo check --locked
    cargo test --locked

## Install a prebuilt runner

The v0.2.0 release provides native command-line packages for Linux x86_64 (GNU), Windows x86_64 (MSVC), Intel macOS x86_64, and Apple silicon macOS arm64. Download your platform's archive and `SHA256SUMS` from the [latest release](https://github.com/diegopn/potoo-glossa-interpreter/releases/latest), then run the matching commands below from the folder containing both files. Each archive contains `potoo-glossa` (or `potoo-glossa.exe` on Windows) and the repository license. Replace `program.glossa` with your source file.

For releases built with provenance attestations, verify the downloaded archive before extracting it. Install a current GitHub CLI and replace `ARCHIVE` and `TAG` with the archive filename and release tag:

```sh
gh attestation verify ARCHIVE --repo diegopn/potoo-glossa-interpreter --signer-workflow diegopn/potoo-glossa-interpreter/.github/workflows/release.yml --source-ref refs/tags/TAG
```

If you have an independently trusted commit SHA, add `--source-digest COMMIT` to pin the source commit.

The v0.2.0 examples below predate these attestations. Their checksums detect corruption when the checksum file is trusted, but do not authenticate the publisher.

### Linux x86_64 (GNU)

```sh
set -euo pipefail
archive="potoo-glossa-interpreter-v0.2.0-x86_64-unknown-linux-gnu.tar.gz"
grep -F "  $archive" SHA256SUMS | sha256sum --check -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-glossa" "$HOME/.local/bin/potoo-glossa"
export PATH="$HOME/.local/bin:$PATH"
potoo-glossa program.glossa
```

To keep the command available in new Linux sessions, add the `export PATH="$HOME/.local/bin:$PATH"` line to your shell profile.

### Windows x86_64 (MSVC, PowerShell)

```powershell
$archive = "potoo-glossa-interpreter-v0.2.0-x86_64-pc-windows-msvc.zip"
$line = Get-Content .\SHA256SUMS | Where-Object { $_.EndsWith("  $archive") } | Select-Object -First 1
if (-not $line) { throw "No SHA256SUMS entry found for $archive" }
$expected = ($line -split '\s+')[0]
$actual = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actual -ne $expected) { throw "SHA-256 mismatch for $archive" }
$installDir = Join-Path $env:USERPROFILE ".local\bin"
New-Item -ItemType Directory -Force $installDir | Out-Null
Expand-Archive -LiteralPath $archive -DestinationPath $installDir
$exe = Join-Path $installDir "potoo-glossa-interpreter-v0.2.0-x86_64-pc-windows-msvc\potoo-glossa.exe"
& $exe .\program.glossa
```

To run `potoo-glossa.exe` from any folder, add `$env:USERPROFILE\.local\bin\potoo-glossa-interpreter-v0.2.0-x86_64-pc-windows-msvc` to your user `Path` environment variable in Windows Settings.

### Intel macOS x86_64

```sh
set -euo pipefail
archive="potoo-glossa-interpreter-v0.2.0-x86_64-apple-darwin.tar.gz"
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-glossa" "$HOME/.local/bin/potoo-glossa"
export PATH="$HOME/.local/bin:$PATH"
potoo-glossa program.glossa
```

### Apple silicon macOS arm64

```sh
set -euo pipefail
archive="potoo-glossa-interpreter-v0.2.0-aarch64-apple-darwin.tar.gz"
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c -
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 "${archive%.tar.gz}/potoo-glossa" "$HOME/.local/bin/potoo-glossa"
export PATH="$HOME/.local/bin:$PATH"
potoo-glossa program.glossa
```

On macOS, add the `export PATH="$HOME/.local/bin:$PATH"` line to `~/.zprofile` to keep the command available in future sessions.

## Install from source

With Rust 1.93 or later and network access, Cargo can install the command from the v0.2.0 source:

```sh
cargo install --git https://github.com/diegopn/potoo-glossa-interpreter.git --tag v0.2.0 --locked --bin potoo-glossa
```

## Use as a Rust library

Add the crate as a dependency:

```toml
[dependencies]
potoo-glossa-interpreter = { git = "https://github.com/diegopn/potoo-glossa-interpreter.git", tag = "v0.2.0" }
```

Use `run` with the provided console host, or implement `Host` to connect input and output to your application:

```rust
use potoo_glossa_interpreter::{ConsoleHost, run};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = r#"ΠΡΟΓΡΑΜΜΑ Hello
ΑΡΧΗ
    ΓΡΑΨΕ 'Hello from ΓΛΩΣΣΑ'
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"#;
    run(source, &mut ConsoleHost)?;
    Ok(())
}
```

## License

This project is licensed under [GPL-3.0-or-later](LICENSE).

## Support

If this interpreter is useful in your work, you can support its continued development:

<p align="left">
  <a href="https://github.com/sponsors/diegopn"><img alt="Become a sponsor" src="https://img.shields.io/badge/Become_a_sponsor-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

## Project policies

- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)

## DOI and citation

No Figshare DOI is assigned for this project. Use the repository's [main branch](https://github.com/diegopn/potoo-glossa-interpreter/tree/main) as the source.

Suggested reference (ABNT NBR 6023:2018):

> NASCIMENTO, Diego Pereira do. *Glossa Interpreter*. 2026. Programa de computador. Disponível em: https://github.com/diegopn/potoo-glossa-interpreter/tree/main. Acesso em: 3 dez. 2026.

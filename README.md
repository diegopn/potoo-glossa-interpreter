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

ΓΛΩΣΣΑ is the curricular pseudolanguage described in the official Greek Informatics textbook. This interpreter implements the programming language material in chapters 7–10 and remains independent of desktop interfaces. Compatibility with Potoo IDE has not been implemented or verified.

## Language reference

The implementation covers the textbook program structure: `ΠΡΟΓΡΑΜΜΑ`, optional `ΣΤΑΘΕΡΕΣ` and `ΜΕΤΑΒΛΗΤΕΣ` sections, `ΑΡΧΗ`, and `ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ`. It supports symbolic constants; integer, real, character, and logical values; typed variables; one-based fixed-size arrays with one or more dimensions; and declarations in programs and subprograms.

Expressions include arithmetic, integer `DIV` and `MOD`, exponentiation, comparisons, logical `ΟΧΙ`, `ΚΑΙ`, and `Ή`, parentheses, and the textbook functions `ΗΜ`, `ΣΥΝ`, `ΕΦ`, `Τ_Ρ`, `ΛΟΓ`, `Ε`, `Α_Μ`, and `Α_Τ`. `ΛΟΓ` is the natural logarithm. `ΓΡΑΨΕ` and `ΔΙΑΒΑΣΕ` use the public host interface.

Control flow includes `ΑΝ`, `ΑΛΛΙΩΣ_ΑΝ`, `ΑΛΛΙΩΣ`, and `ΤΕΛΟΣ_ΑΝ`; `ΕΠΙΛΕΞΕ` with discrete cases, inclusive ranges, and an optional default case; `ΟΣΟ ... ΕΠΑΝΑΛΑΒΕ`; `ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ ... ΜΕΧΡΙΣ_ΟΤΟΥ`; and inclusive `ΓΙΑ ... ΑΠΟ ... ΜΕΧΡΙ ... ΜΕ_ΒΗΜΑ` loops.

Identifiers may use Greek or Latin letters, digits, and underscores. Keywords and identifiers are case-insensitive. A line beginning with `!` is a comment. A continuation line begins with `&` and continues the preceding source line.

Procedures and typed functions support scalar and whole-array parameters, local constants and variables, recursion, and function results assigned to the function's name. Procedure variable arguments are copied into the call and copied back after a successful call. Function arguments are input-only. Subprogram scope is local; main-program variables are not visible in subprograms, while main-program constants are available throughout.

The textbook says selection cases may use ranges but does not establish one spelling. This implementation accepts `ΠΕΡΙΠΤΩΣΗ ΑΠΟ start ΜΕΧΡΙ end` and `start..end` as inclusive range forms. Decimal points and unambiguous decimal commas are accepted in real literals. The textbook lists trigonometric functions without an angle unit; radians are an implementation convention.

## Use as a library

The crate exposes `parse`, `execute`, and `run`. A host supplies input and output, so an embedding application can connect the language to its own interface. Execution is isolated from filesystem, network, and process operations.

## Command-line runner

Pass one UTF-8 source file to `potoo-glossa`:

    potoo-glossa program.glossa

The console host reads one line for each `ΔΙΑΒΑΣΕ` instruction. For multiple input targets, it splits the line on whitespace. Each `ΓΡΑΨΕ` instruction prints values separated by spaces and ends with a newline. Other hosts can define their own input and output behavior.

## Limits and conventions

The parser caps nested blocks and expressions at 256 levels. Execution caps active subprogram calls at 256 and total statements, loop steps, and live scalar or array cells at one million. Counted-loop bounds and step are evaluated once before the loop; the control variable retains its last executed value.

The runtime supports textbook array declarations with positive literal or integer-constant extents. Scalar procedure arguments must match the declared type. Whole-array arguments must match element type and dimensions. Numeric input and output formatting is delegated to the selected host.

## Development

Use Rust 1.93 or later. From the repository root, run:

    cargo fmt --all -- --check
    cargo check --locked
    cargo test --locked

## Prebuilt binaries

Tagged releases publish command-line archives for Linux x86_64, Windows x86_64, Intel macOS x86_64, and Apple silicon macOS arm64. Unix downloads are `.tar.gz` files; Windows downloads are `.zip` files. Each archive contains the interpreter executable and its license. Verify downloads with the `SHA256SUMS` file attached to each [GitHub Release](https://github.com/diegopn/potoo-glossa-interpreter/releases).

## License

This project is licensed under [GPL-3.0-or-later](LICENSE).

## Support

If this interpreter is useful to you, you can support its continued development:

<p align="left">
  <a href="https://github.com/sponsors/diegopn"><img alt="Become a sponsor" src="https://img.shields.io/badge/Become_a_sponsor-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

## Project policies

- [Code of conduct](CODE_OF_CONDUCT.md)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [GPL-3.0-or-later license](LICENSE)

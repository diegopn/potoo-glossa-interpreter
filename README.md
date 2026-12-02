<p align="center">
  <img src="https://diegopn.github.io/potoo-site/src/assets/images/language-interpreter-icon.svg?v=1c651ca7" alt="Potoo IDE language interpreter icon" width="120" />
</p>

<h1 align="center">Glossa Interpreter</h1>

<p align="center">An independent Rust interpreter library and command-line runner for the Greek ΓΛΩΣΣΑ pseudolanguage.</p>

<p align="center">
  <a href="https://github.com/diegopn/potoo-glossa-interpreter/releases">Releases</a> ·
  <a href="https://diegopn.github.io/potoo-site/manual/glossa/">Language reference</a>
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white"></a>
  <a href="https://doc.rust-lang.org/cargo/"><img alt="Cargo" src="https://img.shields.io/badge/Cargo-DEA584?style=for-the-badge&logo=rust&logoColor=white"></a>
  <img alt="Rust library" src="https://img.shields.io/badge/Rust_library-4A86CF?style=for-the-badge">
  <img alt="CLI" src="https://img.shields.io/badge/CLI-6A4C93?style=for-the-badge">
</p>

Glossa is the Greek curricular pseudolanguage described in the official senior-high-school Informatics textbook. It does not name one official software implementation, so this project follows the textbook forms listed in [reference coverage](REFERENCE-COVERAGE.md). Compatibility with the Potoo IDE has not been implemented or verified.

## Language coverage

The interpreter covers the program structure, declarations, expressions, input/output, selection, repetition, arrays, and subprogram forms documented in the [official textbook](REFERENCE-COVERAGE.md). It supports all four scalar types, fixed-size one-based arrays, symbolic constants, `ΑΝ` and `ΕΠΙΛΕΞΕ`, all three repetition forms, and user-defined procedures and functions with local scope, typed parameters, recursion, and array arguments.

The built-in functions are ΗΜ, ΣΥΝ, ΕΦ, Τ_Ρ, ΛΟΓ, Ε, Α_Μ, and Α_Τ. The textbook does not specify angle units for trigonometric functions; this implementation uses radians. It accepts inclusive selection ranges with `ΠΕΡΙΠΤΩΣΗ ΑΠΟ start ΜΕΧΡΙ end` and the `start..end` shorthand. The source describes range alternatives but leaves their exact spelling unclear, so both forms are documented implementation conventions. Decimal points and unambiguous decimal commas are accepted in numeric literals.

## Use as a library

The crate exposes parse, execute, and run. Host supplies input and output, so an embedding application can connect the interpreter to its own interface.

## Command-line runner

Pass one UTF-8 source file to potoo-glossa:

    potoo-glossa program.glossa

The console host reads one line for each ΔΙΑΒΑΣΕ instruction. When an instruction has several targets, it splits the input line on whitespace. One ΓΡΑΨΕ instruction prints its values separated by spaces and ends with a newline. These are CLI conventions; custom hosts can provide other presentation and input behavior.

## Development

Use Rust 1.93 or later. From the repository root, run:

    cargo fmt --all -- --check
    cargo check --locked

The parser caps nested blocks and expressions at 256 levels. Execution caps the total number of statements, loop steps, active subprogram calls, and live array cells to protect the host process. No prebuilt release has been published.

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

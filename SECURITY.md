# Security Policy

## Reporting a vulnerability

Do not publish vulnerability details in issues, pull requests, discussions, or public comments. If the private vulnerability reporting form is available on this repository's Security page, use it. Otherwise, use the [Potoo contact page](https://diegopn.github.io/#contato) only to request a private reporting channel. Do not include technical details or a proof of concept in that first message.

After arranging a private channel, include the affected commit, Rust version, operating system, reproduction steps, and impact. Remove credentials, personal information, and unrelated data.

For other project concerns, see [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

## Current scope

The language runtime evaluates Glossa source in memory and delegates input and output to a `Host`; it does not expose filesystem, network, or process operations. The CLI reads the source file supplied by the user. The parser limits nested blocks and expressions to 256 levels; the runtime limits active subprogram calls to 256 and total live cells and execution steps to one million.

These limits reduce accidental resource exhaustion but do not make arbitrary host implementations or embedding applications a security sandbox. Hosts are responsible for constraining any effects they expose.

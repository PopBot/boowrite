# Contributing

Thank you for helping.

- **A bug or a bad cleanup?** Open an issue. Say what you said, what it typed, and what you expected. Leave out anything
  private.
- **A big change?** Open an issue first, so nobody works for nothing.
- **A small fix?** Send a pull request.

Before you send one, run these. GitHub runs the same checks.

```bash
cargo fmt --check
```

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

```bash
cargo test --workspace
```

[Development](docs/DEVELOPMENT.md) explains where things are and the house rules. By sending a change, you agree that it
is shared under the [MIT license](LICENSE).

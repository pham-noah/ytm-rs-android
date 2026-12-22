# Notes for coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you change anything or open a pull request. In short:

- At most two open pull requests per person at a time. Wait until one is merged or closed before you open another.
- Text people see is American English ("color", "center"), through `tr!` and `locales/en-US/`.
- One pull request, one change. Fill in the [pull request template](.github/pull_request_template.md).
- Before you open it, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` must pass. Then run the app and say what you tried. A build alone is not a check.
- Copy: never write AI slop. Text people read (UI strings, README lines, PR bodies, commit messages) is written plain and humanized (load the `humanizer` skill; the standard is `F:/work/_shared/copy.md`). No slogans, no filler, no em dashes. Run `python -I F:/work/_tools/copy_lint.py <dir>` over the files you touched.

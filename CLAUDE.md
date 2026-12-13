# templator3000

`tpl3k`: a Rust CLI that generates and keeps projects up to date from one or
more templates, an alternative to Copier. Design, open decisions and roadmap:
`docs/ARCHITECTURE.md` (in French). Do not settle its open decisions alone: ask.

- Cargo workspace: `crates/tpl3k-core` (pure: no `std::fs`, no
  `std::process`, no terminal; everything through traits) and
  `crates/tpl3k-cli` (the `tpl3k` binary, the adapters, the only writes).
- Code, comments, help texts and names in English.
- Keep it simple: a file, a crate or an option only when it is needed.
- Every change starts from an issue: branch `<issue#>-<short-name>` from
  `main`, then a PR that says `Closes #<n>`. Never commit to `main`; the user
  reviews and merges. One roadmap milestone per branch, tests green.
- PRs are squash-merged with their title: PR titles use Conventional Commits
  (`feat: ...`, `fix: ...`); issue titles stay plain words.
- Tooling and CI by brigade (`.brigade/`, `.github/workflows/`,
  `.miserc.toml`: brigade-owned, changed by `mise run brigade:update` only).
  The project's own tasks and tools go in `mise.toml`. Run `mise run lint`
  and `mise run test` before finishing.
- Releases: Releasaurus (`mise run release` on `main`) keeps a release PR
  open; merging it bumps `Cargo.toml`, writes `CHANGELOG.md` and tags `X.Y.Z`
  (no "v").

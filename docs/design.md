# Design

How `tpl3k` works and why. It replaces `docs/ARCHITECTURE.md` (in French)
section by section; that file is deleted once everything has moved (#13).

## Decisions

### Template manifest in TOML (#3)

A template is described by `template.toml`, not YAML.

- One format for the three files: `tpl3k.toml`, `template.toml`,
  `tpl3k.lock`; one parser (`toml`, `toml_edit`).
- No YAML pitfalls (implicit types, `no` read as false).
- Being close to `copier.yml` does not matter: compatibility with Copier is a
  v1 non-goal.

### tpl3k writes into tpl3k.toml (#4)

`init`, `add` and `set` edit `tpl3k.toml` themselves, with `toml_edit`.

- The human still owns the file: they edit it by hand and commit it.
- An edit changes only the keys it targets: comments, order and formatting of
  everything else are kept, checked by a round-trip test.
- Printing a block to paste was rejected: `add` asks the template's questions
  anyway, and copying answers by hand is error-prone.

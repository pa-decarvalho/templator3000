# templator3000

![templator3000: now with turbo merge!](assets/banner.png)

**Generate a project from a template, then keep it up to date.**

`tpl3k` renders a template into your project, records what it wrote in a
lock file, and on the next template release merges the changes into the
files you have edited since: your edits stay, conflicts are marked like Git's.
An alternative to [Copier](https://copier.readthedocs.io/), in one binary,
with no Python to install.

!!! note "Early days"
    Several templates can be stacked on one project, as layers; shared
    variables between them, `append` and `deep-merge` are coming with
    [#10](https://github.com/pa-decarvalho/tpl3k/issues/10).

## Install

| With | Command |
| --- | --- |
| [mise](https://mise.jdx.dev) | `mise use -g github:pa-decarvalho/tpl3k` |
| Cargo | `cargo install tpl3k` |
| Python ([uv](https://docs.astral.sh/uv/), pipx, pip) | `uvx tpl3k`, or `pipx install tpl3k` |
| A binary | download it from the [releases](https://github.com/pa-decarvalho/tpl3k/releases) (Linux, macOS, Windows) |

Then `tpl3k --version`.

## How it works

- A template is a Git repository (or a folder) with `.tpl3k/template.toml`,
  its questions, and `files/`, what it generates: [Write a template](templates.md).
- A project says which template, which version range and which answers in
  `.tpl3k/project.toml`, and `tpl3k` records what it generated in
  `.tpl3k/project.lock`: [The project](project.md).
- On each template release, `tpl3k upgrade` merges what changed into your
  files, three ways, as `git merge` does: [Getting started](getting-started.md).

Next: [Getting started](getting-started.md).

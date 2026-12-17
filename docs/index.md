# templator3000

![templator3000: now with turbo merge!](assets/banner.png)

**Generate a project from a template, then keep it up to date.**

!!! warning "Alpha"
    Until 1.0.0, any release can change or remove features, in the commands,
    the files in `.tpl3k/` and the templates. Pin the version you use, in CI
    first.

`tpl3k` renders a template into your project, records what it wrote in a
lock file, and on the next template release merges the changes into the
files you have edited since: your edits stay, conflicts are marked like Git's.
An alternative to [Copier](https://copier.readthedocs.io/), in one binary,
with no Python to install.

Several templates can be stacked on one project, as layers, and share
variables and files: see [Several templates](several-templates.md).

A template to look at or to start from, with each feature and the file that
shows it: [tpl3k-template-example](https://github.com/pa-decarvalho/tpl3k-template-example).

## Install

| With | Command |
| --- | --- |
| [mise](https://mise.jdx.dev) | `mise use -g github:pa-decarvalho/tpl3k` |
| Cargo | `cargo install tpl3k` |
| Python ([uv](https://docs.astral.sh/uv/), pipx, pip) | `uvx tpl3k`, or `pipx install tpl3k` |
| A binary | download it from the [releases](https://github.com/pa-decarvalho/tpl3k/releases) (Linux, Windows) |

On macOS, no binary or wheel after 0.11.1 for now: GitHub often has no Mac
to build them on ([#157](https://github.com/pa-decarvalho/tpl3k/issues/157)).
There, `github:pa-decarvalho/tpl3k` has no newer binary, and `uvx`, pipx and
pip stay on 0.11.1: use `cargo install tpl3k`, or `mise use -g cargo:tpl3k`.
They come back with a solution, before 1.0.0.

Then `tpl3k --version`.

## How it works

- A template is a Git repository (or a folder) with `.tpl3k/template.toml`,
  its questions, and `template/`, what it generates: [Write a template](templates.md).
- A project says which template, which version range and which answers in
  `.tpl3k/project.toml`, and `tpl3k` records what it generated in
  `.tpl3k/project.lock`: [The project](project.md).
- On each template release, `tpl3k upgrade` merges what changed into your
  files, three ways, as `git merge` does: [Getting started](getting-started.md).

Next: [Getting started](getting-started.md).

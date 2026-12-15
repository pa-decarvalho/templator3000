# Adopt an existing project

A project made by hand or with another tool can start following a template:
`tpl3k init` works in a folder that already has files.

Commit your work first, so that Git shows what changes. Then write the
manifest, with the answers that describe the project as it is:

```console
$ tpl3k init
```

```toml
# .tpl3k/project.toml
[[layers]]
src = "https://github.com/pa-decarvalho/tpl3k-template-example"
version = "^2.2"
[layers.answers]
project_name = "my-app"
```

Look at the plan, then apply it:

```console
$ tpl3k sync --dry-run
$ tpl3k sync
```

## What happens to your files

It depends on the strategy the template gives each file:

| Your file | Result |
| --- | --- |
| does not exist | written |
| same as the template's | kept, and followed from now on |
| different | a conflict: both versions between markers, to sort once |
| different, `create-only` | kept as it is |
| different, `append` | your lines kept, the template's block added |
| different, `overwrite` | **replaced by the template's** |

To keep a file out of it, say so in the manifest before the sync:

```toml
[files."scripts/check.sh"]
strategy = "ignore"
```

## Sort the conflicts

Fix each file, then `tpl3k resolve <path>`. To keep your version whole:

```console
$ git restore pyproject.toml
$ tpl3k resolve pyproject.toml
```

From then on, only what changes in the template is merged into your file.

## From Copier

`tpl3k` does not read `copier.yml`: the template is converted first, see
[Write a template](templates.md).

| Copier | tpl3k |
| --- | --- |
| `copier.yml`, the questions | `.tpl3k/template.toml`, `[questions]` |
| `_subdirectory` | `template/`, or `folder` under `[template]` |
| `.jinja` files | `.j2` files |
| `_skip_if_exists` | `strategy = "create-only"` |
| `.copier-answers.yml` | `.tpl3k/project.toml`, `[layers.answers]` |

Then, in each project:

1. Run `copier update` a last time, so that the project is close to the
   template, and commit.
2. Write `.tpl3k/project.toml` as above, with the answers of
   `.copier-answers.yml` (not its `_commit` and `_src_path`).
3. `tpl3k sync`, and sort the conflicts: the files you never changed have
   none when the converted template gives the same text.
4. Delete `.copier-answers.yml` and commit.

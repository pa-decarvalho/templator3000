# Commands

| Command | What it does |
| --- | --- |
| `init [<src>]` | Create `.tpl3k/project.toml`; with a template, ask its questions, then sync |
| `sync` | Bring the project in line with the manifest. `--dry-run`, `--no-input`, `--restore <path>`, `--layer <name>` (only that layer's files) |
| `add <src>` | Add a layer (`--name`, `--version`; a Git release gets `^X.Y.Z`), ask its questions, then sync |
| `remove <name>` | Remove a layer, then sync: its unchanged files are deleted, the changed ones kept |
| `set <layer>.<key>=<value>` | Change an answer (`vars.<key>` for `[vars]`), then sync; the value is TOML, else text |
| `diff [<path>]` | Show what a sync would change |
| `status` | Each generated file: unchanged, changed, deleted or in conflict |
| `resolve <path>` | Mark a conflict as resolved |
| `outdated` | List the templates that have a newer version |
| `upgrade [<name>]` | Raise the version within the manifest's range (`--latest`: past it), then sync |
| `check` | Fail (exit 3) on drift or an open conflict, for CI |
| `render <src> <dest>` | Render a local template once, no manifest or lock; never overwrites a file |

Coming: `init --adopt` for an existing project ([#11](https://github.com/pa-decarvalho/tpl3k/issues/11)).

## Options

| Option | |
| --- | --- |
| `--project <dir>` | The project folder, the one that holds `.tpl3k/` (default `.`) |
| `--offline` | Use only what `.tpl3k/git/` has, never the network |
| `--format json` | For `status`, `outdated` and `check` |
| `-v`, `--verbose` | Show what tpl3k does, each `git` command included |
| `--color auto\|always\|never` | |

`tpl3k <command> --help` lists a command's own options.

## Exit codes

| Code | |
| --- | --- |
| `0` | Success |
| `1` | Error |
| `2` | Conflicts written (`sync`, `upgrade`) |
| `3` | Drift or an open conflict (`check`) |

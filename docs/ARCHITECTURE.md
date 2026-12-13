<!-- rumdl-disable MD013 -->

# templator3000 — Architecture

> Document de référence pour Claude Code.
> Conventions : code, commentaires, messages d'aide et noms de variables **en anglais**.

## Résumé

`templator3000` (commande : `tpl3k`) est un CLI en **Rust**, livré en binaire unique, qui génère et
maintient des projets à partir d'un ou plusieurs templates. C'est une alternative à Copier, qui en corrige trois défauts :

| Problème de Copier | Réponse de tpl3k |
| --- | --- |
| Les réponses vivent dans un fichier généré, peu pratique à éditer | Un manifeste projet `tpl3k.toml`, écrit à la main, source de vérité unique |
| `copier update` exige un dépôt Git propre | Un lockfile + des bases rendues à la volée : merge à 3 voies fichier par fichier, indépendant de l'état Git |
| Composer plusieurs templates est laborieux | Des couches ordonnées, des variables partagées, une propriété explicite des fichiers, des stratégies de fusion par fichier |

Le cœur (`tpl3k-core`) calcule un **plan** d'actions pur, sans I/O. Le CLI (`tpl3k-cli`) l'affiche ou l'exécute via des adaptateurs.
Toute la logique de merge se teste donc en mémoire.

### Principes

- **Déclaratif** : on édite `tpl3k.toml`, puis `tpl3k sync` applique. Les questions interactives n'apparaissent que si une réponse manque.
- **Idempotent** : deux `sync` d'affilée sans changement n'écrivent rien.
- **Non destructif** : un fichier modifié localement n'est jamais écrasé en silence ; le pire cas est un conflit marqué.
- **Prévisible** : `--dry-run` et `diff` montrent exactement ce qui sera écrit.
- **Portable** : Linux, macOS, Windows ; installable via mise (`github:` / `ubi:`).

### Non-objectifs (v1)

- Pas d'exécution de code arbitraire par défaut (hooks désactivés tant que l'utilisateur ne les autorise pas).
- Pas de compatibilité avec `copier.yml`.
- Pas de registre de templates : une source = un dépôt Git ou un chemin local.

### Décisions encore ouvertes

À trancher avec Philippe avant le jalon concerné ; ne pas trancher seul.

1. **Nom** : `templator3000` / `tpl3k` est le choix retenu. Un dépôt GitHub homonyme existe (`sh1njure/templator3000`, apparemment vide ou inaccessible). Le nom de domaine et les collisions de commande (`command -v tpl3k`) restent à vérifier.
2. **Format du manifeste de template** : TOML par défaut (`template.toml`), mais YAML (`template.yml`) est envisagé pour rester proche de `copier.yml`. Concerne le jalon 2.
3. **L'outil écrit-il dans `tpl3k.toml` ?** Par défaut oui (`add`, `set` via `toml_edit`, commentaires préservés). Alternative : l'outil n'écrit jamais dans le manifeste et `add` affiche le bloc à coller. Concerne le jalon 1.

---

## Concepts

| Concept | Définition |
| --- | --- |
| Template | Dépôt Git (ou dossier local) contenant `template.toml` et un dossier `files/`. Versionné par tags Git semver (`vX.Y.Z`). Un template par dépôt en v1. |
| Manifeste projet | `tpl3k.toml` à la racine du projet qui hérite : liste ordonnée des couches, versions, réponses. Écrit et commité par l'humain. |
| Lockfile | `tpl3k.lock` : état appliqué au dernier `sync` réussi (commits résolus, réponses effectives, empreinte de chaque fichier). Écrit par l'outil, commité. |
| Couche | Un template appliqué au projet. L'ordre dans le manifeste définit la priorité (la dernière gagne quand la surcharge est autorisée). |
| Variable partagée | Valeur définie une fois dans `[vars]`, visible par toutes les couches qui ont une question du même nom. |
| Rendu | Sortie d'un template pour un commit et des réponses donnés, produite dans un dossier temporaire, jamais directement dans le projet. |
| Base | Rendu correspondant à l'état du lock (ancienne version + anciennes réponses) : l'ancêtre commun du merge à 3 voies. |
| Propriétaire | Couche qui possède un fichier généré. Un seul propriétaire, sauf stratégie de composition. |
| Stratégie | Règle d'écriture d'un fichier : `merge` (défaut), `overwrite`, `create-only`, `deep-merge`, `append`, `ignore`. |
| Conflit | Fichier où changements locaux et changements du template se chevauchent. Écrit avec marqueurs, listé dans le lock jusqu'à résolution. |

---

## Formats de fichiers

Les trois fichiers sont en TOML (voir décision ouverte n° 2 pour le manifeste de template).
`toml_edit` permet de réécrire `tpl3k.toml` en conservant commentaires et ordre.

### Manifeste projet — `tpl3k.toml`

```toml
# Shared values, visible to every layer that declares a question with the same name
[vars]
project_name = "my-app"
owner_group = "infra"

[[layers]]
src = "git+https://gitlab.example.com/infra/templates/base.git"
version = "^2.1"          # semver range, resolved against Git tags

[[layers]]
src = "git+https://gitlab.example.com/infra/templates/python.git"
version = "1.4.0"
[layers.answers]
python_version = "3.12"
use_click = true

[[layers]]
src = "../templates/gitlab-ci"   # local path, for template development
name = "ci"                      # optional alias, defaults to the repo name
[layers.answers]
stages = ["lint", "test", "release"]

# Per-file overrides decided by the project
[files."README.md"]
strategy = "create-only"

[files."docs/**"]
strategy = "ignore"
```

Règles :

- Priorité des réponses : `layers.answers` > `vars` > défaut du template > question interactive (interdite avec `--no-input` ou hors TTY : erreur).
- `version` accepte un tag exact, une plage semver, `branch = "main"` ou `rev = "<sha>"`.
- `[files."<glob>"]` surcharge la stratégie du template, ou ignore des fichiers.

### Manifeste de template — `template.toml`

```toml
[template]
name = "python"
min_tool_version = "0.3"

[questions.project_name]
type = "string"
help = "Project name, used for the package and the CI"
validate = "^[a-z][a-z0-9-]+$"

[questions.python_version]
type = "choice"
choices = ["3.11", "3.12", "3.13"]
default = "3.12"

[questions.use_click]
type = "bool"
default = false

# Computed values, never asked
[computed]
package_name = "{{ project_name | replace('-', '_') }}"

# Values exposed to later layers (readable as layers.python.package_name)
[exports]
package_name = "{{ package_name }}"

# Default strategy per file, overridable by the project
[files."pyproject.toml"]
strategy = "deep-merge"

[files."src/{{ package_name }}/cli.py"]
when = "{{ use_click }}"   # file rendered only if true

# Migrations run when upgrading across versions
[[migrations]]
from = "<2.0"
rename = { "setup.cfg" = "pyproject.toml" }
```

- Arborescence : `template.toml` + `files/` (noms de fichiers et dossiers templatables).
- Seuls les fichiers en `.j2` passent par le moteur ; le suffixe est retiré au rendu. Les autres sont copiés tels quels, ce qui évite d'échapper les `{{ }}` de GitLab CI ou Helm.
- Types de questions : `string`, `int`, `bool`, `choice`, `multichoice`, `list`, `table`.

### Lockfile — `tpl3k.lock`

```toml
version = 1

[[layers]]
name = "python"
src = "git+https://gitlab.example.com/infra/templates/python.git"
resolved_version = "1.4.0"
commit = "9f2c1e7"
answers = { project_name = "my-app", python_version = "3.12", use_click = true }

[files."pyproject.toml"]
owners = ["base", "python"]
strategy = "deep-merge"
source = "pyproject.toml"   # path inside the template, stable across renames
hash = "sha256:..."         # content written at last sync

[files."src/my_app/cli.py"]
owners = ["python"]
strategy = "merge"
source = "src/{{ package_name }}/cli.py.j2"
hash = "sha256:..."
conflict = false
```

Le lock ne stocke pas le contenu des bases : on les reconstruit en rendant à nouveau le commit et les réponses verrouillés (le rendu doit être déterministe).
Un cache local (`directories` → `~/.cache/tpl3k/`) garde les clones et les rendus.

---

## Commandes

`sync` est la seule commande qui écrit dans le projet. Les autres lisent ou modifient le manifeste.

| Commande | Effet | Écrit |
| --- | --- | --- |
| `tpl3k init [src] [--adopt]` | Crée `tpl3k.toml`, pose les questions manquantes, lance `sync` | manifeste, projet, lock |
| `tpl3k add <src> [--version] [--name]` | Ajoute une couche, pose ses questions, enregistre les réponses | manifeste |
| `tpl3k remove <name>` | Retire une couche ; au `sync` suivant, ses fichiers non modifiés sont supprimés, les modifiés sont gardés et signalés | manifeste |
| `tpl3k set <layer>.<key>=<value>` | Modifie une réponse (ou `vars.<key>`) | manifeste |
| `tpl3k sync [--dry-run] [--no-input] [--layer <name>] [--restore <path>]` | Réconcilie le projet avec le manifeste | projet, lock |
| `tpl3k outdated` | Liste les couches qui ont une version plus récente | rien |
| `tpl3k upgrade [<name>] [--latest]` | Monte la version dans le manifeste, puis `sync` | manifeste, projet, lock |
| `tpl3k diff [<path>]` | Montre ce qu'un `sync` changerait (diff unifié) | rien |
| `tpl3k status` | Fichiers générés : propriétaire, modifié localement, en conflit | rien |
| `tpl3k resolve <path>` | Marque un conflit résolu (vérifie l'absence de marqueurs) | lock |
| `tpl3k check` | Code retour non nul en cas de dérive ou de conflit ouvert (pour la CI) | rien |
| `tpl3k render <src> <dest>` | Rendu brut d'un template, sans manifeste ni lock | dest |

- Options globales : `--manifest <path>`, `--offline`, `--verbose`, `--color`, `--format json` (pour `status`, `outdated`, `check`).
- Codes retour : `0` succès, `1` erreur, `2` conflits écrits, `3` dérive détectée par `check`.

---

## Algorithme de `sync`

`sync` ne lit jamais l'historique Git. Pour chaque fichier, il compare trois états : la **base** (reconstruite depuis le lock), la **cible** (rendue depuis le manifeste) et le **local**. Il n'écrit le lock qu'à la fin.

1. **Charger** `tpl3k.toml` et `tpl3k.lock` (lock absent = premier sync, base vide).
2. **Résoudre** chaque couche : contrainte → commit, réponses (manifeste > vars > défaut > question), validation des types et des regex.
3. **Récupérer** les sources : clone ou fetch dans le cache, checkout du commit résolu et du commit verrouillé.
4. **Rendre** la base et la cible, couche par couche, dans des dossiers temporaires.
5. **Composer** les couches de chaque côté selon les stratégies, pour obtenir un arbre base et un arbre cible uniques.
6. **Comparer** base / cible / local pour chaque chemin (table ci-dessous) et écrire le résultat dans un staging.
7. **Valider** : renommages atomiques du staging vers le projet, puis écriture de `tpl3k.lock`.

`--dry-run` s'arrête après l'étape 6 et affiche le plan.

Décision par fichier (B = base, C = cible, L = local) :

| Cas | Action |
| --- | --- |
| C = B | Rien : le template n'a pas changé ce fichier, le local est conservé |
| L = B | Écrire C : seul le template a changé |
| L = C | Rien : les deux côtés convergent, mise à jour de l'empreinte |
| B, C, L tous différents | Merge à 3 voies texte ; si des blocs se chevauchent, marqueurs + conflit |
| Absent de B, présent dans C et L, différents | Conflit d'ajout (« added by both ») |
| Présent dans B, absent de C | Supprimer si L = B ; sinon conserver, détacher du lock, avertir |
| Présent dans B, absent de L | Suppression locale respectée, marquée `deleted` |

---

## Composition multi-templates

Pour chaque chemin, on calcule d'abord le **rendu composé** de toutes les couches, puis on fusionne ce résultat avec le fichier local. Composition et merge à 3 voies sont deux étapes séparées.

### Variables partagées

- Une question de même nom dans plusieurs couches reçoit la valeur de `[vars]`.
- Une couche expose des valeurs aux suivantes via `[exports]`, lisibles sous `layers.<name>.<key>`.
- Lire l'export d'une couche absente ou placée après = erreur de validation.

### Stratégies

| Stratégie | Plusieurs couches ? | Comportement |
| --- | --- | --- |
| `merge` (défaut) | Non | Merge à 3 voies texte |
| `overwrite` | Oui, la dernière gagne | Le rendu remplace le fichier ; avertissement si le local avait dérivé |
| `create-only` | Non | Écrit une fois, jamais mis à jour |
| `deep-merge` | Oui | Fusion structurelle TOML ou JSON : tables récursives, dernier scalaire gagnant, listes `replace` / `append` / `union` |
| `append` | Oui | Chaque couche ajoute un bloc géré délimité par des marqueurs ; le contenu local hors blocs est conservé |
| `ignore` | — | Choisi par le projet : jamais écrit ni suivi |

Bloc géré pour `append` :

```text
# >>> tpl3k:python (managed, do not edit inside)
__pycache__/
.venv/
# <<< tpl3k:python
```

### Collisions

- Deux couches écrivent le même chemin en `merge` ou `create-only` : erreur **avant toute écriture**, avec les deux couches nommées. La résolution se fait dans le manifeste (`strategy = "overwrite"` ou `owner = "<layer>"`).
- Deux couches déclarent des stratégies différentes pour un même chemin : erreur, sauf surcharge par le projet.

### YAML

Pas de `deep-merge` YAML en v1 : les crates Rust ne préservent pas les commentaires YAML de façon fiable.
Motif recommandé : chaque couche possède son fichier (`.gitlab/ci/python.yml`), et `.gitlab-ci.yml` les inclut via `include:` dans un bloc `append`.

---

## Architecture du code

Workspace Cargo à deux crates :

```text
crates/
  tpl3k-core/src/
    model/       # Manifest, Lock, TemplateSpec, Question, Strategy
    resolve.rs   # version constraints -> commit, answer precedence, validation
    source.rs    # trait Source + cache layout
    render.rs    # minijinja env (sandboxed), path rendering, .j2 handling
    compose.rs   # layer stacking, deep-merge, append blocks, collisions
    reconcile.rs # base / target / local decision, 3-way text merge
    plan.rs      # Plan, Action, Conflict (pure values)
    error.rs     # thiserror enums + miette diagnostics
  tpl3k-cli/src/
    main.rs, commands/, prompt.rs, output.rs
    adapters/    # GitSource, OsFs, apply()
tests/fixtures/  # sample templates, turned into Git repos at test time
```

**Règle stricte** : aucune I/O dans `tpl3k-core` (pas de `std::fs`, pas de `std::process`, pas de terminal). Tout passe par des traits.

### Abstractions

- `trait Source` : `resolve(src, constraint) -> Commit`, `checkout(src, commit) -> PathBuf`. Implémentations : `GitSource` (sous-processus `git`), `LocalSource`, `FakeSource` (tests).
- `trait Fs` : lecture du projet local (`read`, `exists`, `walk`). Implémentations : `OsFs`, `MemFs` (tests).
- `Tree` : rendu en mémoire, `BTreeMap<RelPath, FileEntry>`. `FileEntry` porte le contenu, le chemin source dans le template, la couche propriétaire et la stratégie.
- `Plan` : `Vec<Action>` (`Write`, `Delete`, `Merge`, `Conflict`, `Skip`) + le nouveau `Lock`. `apply` est la seule fonction qui écrit.

### Crates

| Besoin | Crate |
| --- | --- |
| CLI | `clap` (derive), `clap_complete` |
| Erreurs | `thiserror`, `miette` |
| Config | `serde`, `toml`, `toml_edit` |
| Templates | `minijinja` (aucun loader de fichiers hors du template) |
| Versions | `semver` |
| Merge et diff | `diffy` (merge à 3 voies, à valider par un spike au jalon 4), `similar` (affichage) |
| JSON | `serde_json` |
| Fichiers | `globset`, `walkdir`, `tempfile`, `sha2` |
| Prompts | `inquire` (désactivés hors TTY) |
| Chemins système | `directories` |
| Logs | `tracing` |
| Tests | `insta`, `assert_cmd`, `proptest` |

Git : un sous-processus `git` en v1 plutôt que `gix`, pour hériter de l'authentification (SSH, credential helpers GitLab). `gix` reste possible derrière `Source`.

---

## Cas limites

| Situation | Comportement attendu |
| --- | --- |
| Un changement de réponse renomme un fichier (`src/old/` → `src/new/`) | Les fichiers sont identifiés par leur **chemin source dans le template**. On détecte le déplacement, on merge sur le nouveau chemin, et on supprime l'ancien s'il n'a pas de changement local. |
| L'utilisateur a supprimé un fichier généré | Suppression respectée, marquée `deleted` ; `sync --restore <path>` le recrée. |
| Le template ne génère plus un fichier | Supprimé si non modifié ; sinon conservé, détaché du lock, signalé. |
| Binaire modifié des deux côtés | Pas de merge : le local est gardé, la nouvelle version est écrite en `<file>.tpl3k-new`, conflit ouvert. |
| CRLF sous Windows | Normalisation en LF pour le merge, puis restitution de la fin de ligne locale. |
| Bit exécutable, symlinks | Bit exécutable reproduit depuis le template ; symlinks refusés en v1. |
| `sync` interrompu | Staging + renommages atomiques, lock écrit en dernier : le `sync` peut être rejoué. |
| Projet existant non généré par l'outil | `init --adopt` : base vide, chaque fichier existant et différent devient un conflit à résoudre une fois. |

## Sécurité

- Chemins rendus validés : refus des chemins absolus, des `..` et de toute sortie de la racine.
- Moteur en bac à sable : pas d'accès au système de fichiers ni à l'environnement depuis les templates, sauf variables d'environnement explicitement autorisées par le projet.
- Hooks désactivés par défaut ; activés seulement pour les sources de `trusted_sources` (`~/.config/tpl3k/config.toml`) et affichés avant exécution.
- Authentification Git déléguée au `git` système ; l'outil ne stocke aucun secret.

## Tests

- **Unitaires** : résolution des réponses, semver, merge à 3 voies, `deep-merge`, blocs `append`, validation des chemins.
- **Snapshots** (`insta`) : rendus de fixtures, sorties de `diff` et `status`.
- **Intégration** (`assert_cmd` + `tempfile`) : fixtures transformées en dépôts Git à la volée ; scénario complet init → modification locale → upgrade → conflit → resolve.
- **Propriétés** (`proptest`) : idempotence, et aucun changement local perdu en stratégie `merge`.
- **CI** : matrice Linux, macOS, Windows.
- **Fixture réelle** : porter le template Copier existant de Philippe (Taskfile + GitLab CI) pour valider un cas concret.

---

## Roadmap

Un jalon = une branche, avec tests verts avant de passer au suivant.

1. **Squelette** : CLI `clap`, erreurs `miette`, lecture/écriture de `tpl3k.toml` avec `toml_edit`, modèle de données. *Fini quand* `tpl3k init` produit un manifeste valide.
2. **Rendu** : `template.toml`, questions et validation, `minijinja`, noms de fichiers templatables, `.j2`. *Fini quand* `tpl3k render <local dir> <dest>` fonctionne.
3. **Sync simple** : une couche locale, lock, création et `overwrite`, staging atomique, idempotence. *Fini quand* deux `sync` d'affilée n'écrivent rien.
4. **Merge à 3 voies** : reconstruction des bases, `merge`, conflits, `status`, `diff`, `resolve`, `check`. *Fini quand* une modification locale survit à un changement de réponse.
5. **Sources Git** : clone et cache, tags semver, `outdated`, `upgrade`, `--offline`. *Fini quand* un upgrade depuis GitLab fonctionne.
6. **Multi-couches** : `vars`, `exports`, propriété, collisions, `deep-merge`, `append`, `remove`. *Fini quand* base + python + ci composent sans conflit.
7. **Finitions** : migrations, renommages, hooks opt-in, adoption, binaires de release, installation via mise.

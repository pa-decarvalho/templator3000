use miette::Diagnostic;
use thiserror::Error;

#[derive(Debug, Error, Diagnostic)]
pub enum Error {
    #[error("invalid manifest")]
    #[diagnostic(code(tpl3k::manifest::invalid))]
    Manifest(#[from] toml::de::Error),

    #[error("invalid manifest")]
    #[diagnostic(code(tpl3k::manifest::invalid))]
    ManifestSyntax(#[from] toml_edit::TomlError),

    #[error("[vars] is now [shared]")]
    #[diagnostic(
        code(tpl3k::manifest::invalid),
        help("rename the table [vars] to [shared] in .tpl3k/project.toml")
    )]
    OldVars,

    #[error("layer {0:?} is declared twice")]
    #[diagnostic(
        code(tpl3k::manifest::duplicate_layer),
        help("give one of them another `name`")
    )]
    DuplicateLayer(String),

    #[error("layer {0:?} sets more than one of `version`, `branch` and `rev`")]
    #[diagnostic(code(tpl3k::manifest::layer_ref))]
    LayerRef(String),

    #[error("invalid .tpl3k/template.toml")]
    #[diagnostic(code(tpl3k::template::invalid))]
    TemplateSpec {
        #[source]
        source: toml::de::Error,
        #[help]
        help: Option<&'static str>,
    },

    #[error("invalid {path}")]
    #[diagnostic(code(tpl3k::template::invalid))]
    TemplatePart {
        path: String,
        #[source]
        source: Box<toml::de::Error>,
        #[help]
        help: Option<&'static str>,
    },

    #[error("invalid template: {0}")]
    #[diagnostic(code(tpl3k::template::invalid))]
    InvalidTemplate(String),

    #[error("{src}: {reason}")]
    #[diagnostic(
        code(tpl3k::layer::version),
        help(
            "version is a tag or a semver range (\"^2.1\"), else give branch or rev, one of the three"
        )
    )]
    LayerVersion { src: String, reason: String },

    #[error("the template needs tpl3k {required} or later, this is {current}")]
    #[diagnostic(code(tpl3k::template::tool_version))]
    ToolVersion { required: String, current: String },

    #[error("no answer for {0:?}")]
    #[diagnostic(
        code(tpl3k::answer::missing),
        help(
            "set it in the layer's answers or in [shared]; in a terminal, answer its prompt (a table answer is never asked)"
        )
    )]
    MissingAnswer(String),

    #[error("invalid answer for {name:?}: {reason}")]
    #[diagnostic(code(tpl3k::answer::invalid))]
    InvalidAnswer { name: String, reason: String },

    #[error("the template {template:?} refuses these answers:{}", .reasons.iter().map(|r| format!("\n- {r}")).collect::<String>())]
    #[diagnostic(
        code(tpl3k::answer::refused),
        help(
            "change them in .tpl3k/project.toml, then run the command again (`tpl3k sync` after \
             `init` or `set`)"
        )
    )]
    RefusedAnswers {
        template: String,
        reasons: Vec<String>,
    },

    #[error("cannot render {at}")]
    #[diagnostic(code(tpl3k::render))]
    Render {
        at: String,
        #[source]
        source: minijinja::Error,
    },

    #[error("{0}: a .j2 file must be UTF-8")]
    #[diagnostic(code(tpl3k::render::not_utf8))]
    NotUtf8(String),

    #[error("rendered path {0:?} leaves the project, is malformed or is tpl3k's own")]
    #[diagnostic(
        code(tpl3k::render::path),
        help(
            "a rendered path is relative, `/` separated, without `.`, `..` or empty parts, and \
              not under .tpl3k/"
        )
    )]
    InvalidPath(String),

    #[error("{first} and {second} both render to {path}")]
    #[diagnostic(code(tpl3k::render::collision))]
    PathCollision {
        path: String,
        first: String,
        second: String,
    },

    #[error("layers {first:?} and {second:?} both render {path}")]
    #[diagnostic(
        code(tpl3k::layers::collision),
        help(
            "give it to one of them in .tpl3k/project.toml: [files.\"{path}\"] owner = \"{first}\""
        )
    )]
    LayerCollision {
        path: String,
        first: String,
        second: String,
    },

    #[error("layers {first:?} and {second:?} give {path} different strategies")]
    #[diagnostic(
        code(tpl3k::layers::strategy),
        help("set one in .tpl3k/project.toml: [files.\"{path}\"] strategy = \"append\"")
    )]
    StrategyMismatch {
        path: String,
        first: String,
        second: String,
    },

    #[error("layers {first:?} and {second:?} give {path} different list modes")]
    #[diagnostic(
        code(tpl3k::layers::lists),
        help("set one in .tpl3k/project.toml: [files.\"{path}\"] lists = \"union\"")
    )]
    ListsMismatch {
        path: String,
        first: String,
        second: String,
    },

    #[error("[files.{glob:?}] owner = {owner:?}: {reason}")]
    #[diagnostic(code(tpl3k::manifest::owner))]
    Owner {
        glob: String,
        owner: String,
        reason: String,
    },

    #[error("invalid .tpl3k/project.lock: {0}")]
    #[diagnostic(
        code(tpl3k::lock::invalid),
        help(".tpl3k/project.lock is written by tpl3k: restore it from git rather than edit it")
    )]
    Lock(#[source] toml::de::Error),

    #[error("invalid glob {glob:?} in [files]: {source}")]
    #[diagnostic(code(tpl3k::manifest::glob))]
    Glob {
        glob: String,
        #[source]
        source: globset::Error,
    },

    #[error("{0} is not a generated file deleted locally: nothing to restore")]
    #[diagnostic(
        code(tpl3k::sync::restore),
        help("tpl3k status lists the generated files")
    )]
    NothingToRestore(String),
    #[error("{path}: {reason}")]
    #[diagnostic(code(tpl3k::resolve))]
    CannotResolve { path: String, reason: &'static str },
}

use miette::Diagnostic;
use thiserror::Error;

#[derive(Debug, Error, Diagnostic)]
pub enum Error {
    #[error("invalid manifest: {0}")]
    #[diagnostic(code(tpl3k::manifest::invalid))]
    Manifest(#[from] toml::de::Error),

    #[error("invalid manifest: {0}")]
    #[diagnostic(code(tpl3k::manifest::invalid))]
    ManifestSyntax(#[from] toml_edit::TomlError),

    #[error("layer {0:?} is declared twice")]
    #[diagnostic(
        code(tpl3k::manifest::duplicate_layer),
        help("give one of them another `name`")
    )]
    DuplicateLayer(String),

    #[error("layer {0:?} sets more than one of `version`, `branch` and `rev`")]
    #[diagnostic(code(tpl3k::manifest::layer_ref))]
    LayerRef(String),

    #[error("invalid template.toml: {0}")]
    #[diagnostic(code(tpl3k::template::invalid))]
    TemplateSpec(#[source] toml::de::Error),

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
            "set it in the layer's answers or in [vars]; in a terminal, answer its prompt (a table answer is never asked)"
        )
    )]
    MissingAnswer(String),

    #[error("invalid answer for {name:?}: {reason}")]
    #[diagnostic(code(tpl3k::answer::invalid))]
    InvalidAnswer { name: String, reason: String },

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
              not tpl3k.toml, tpl3k.lock or under .tpl3k/"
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

    #[error("invalid tpl3k.lock: {0}")]
    #[diagnostic(
        code(tpl3k::lock::invalid),
        help("tpl3k.lock is written by tpl3k: restore it from git rather than edit it")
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

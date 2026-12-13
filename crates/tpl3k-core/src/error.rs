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
}

//! Answers: their precedence and their validation.

use crate::Error;
use crate::model::{Question, QuestionType, TemplateSpec};

/// The answer of each question: the layer's answers, then the shared `vars`, then the
/// template's default, then `ask` (the CLI's prompt; `None` when it cannot ask).
pub fn resolve_answers(
    spec: &TemplateSpec,
    answers: &toml::Table,
    vars: &toml::Table,
    mut ask: impl FnMut(&str, &Question) -> Option<toml::Value>,
) -> Result<toml::Table, Error> {
    let mut resolved = toml::Table::new();
    for (name, q) in &spec.questions {
        let value = match answers
            .get(name)
            .or_else(|| vars.get(name))
            .or(q.default.as_ref())
        {
            Some(v) => v.clone(),
            None => ask(name, q).ok_or_else(|| Error::MissingAnswer(name.clone()))?,
        };
        check(name, q, &value)?;
        resolved.insert(name.clone(), value);
    }
    Ok(resolved)
}

pub(crate) fn check(name: &str, q: &Question, value: &toml::Value) -> Result<(), Error> {
    let invalid = |reason: String| {
        Err(Error::InvalidAnswer {
            name: name.to_owned(),
            reason,
        })
    };
    let ok = match q.kind {
        QuestionType::String => value.is_str(),
        QuestionType::Int => value.is_integer(),
        QuestionType::Bool => value.is_bool(),
        QuestionType::Choice => q.choices.contains(value),
        QuestionType::Multichoice => value
            .as_array()
            .is_some_and(|a| a.iter().all(|v| q.choices.contains(v))),
        QuestionType::List => value.is_array(),
        QuestionType::Table => value.is_table(),
    };
    if !ok {
        return invalid(format!("{value} is not a valid {:?}", q.kind));
    }
    if let (Some(re), Some(s)) = (&q.validate, value.as_str()) {
        // Checked by TemplateSpec::parse.
        if !regex::Regex::new(re).expect("valid regex").is_match(s) {
            return invalid(format!("{s:?} does not match {re}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = r#"
[template]
name = "t"

[questions.name]
type = "string"
validate = "^[a-z][a-z0-9-]+$"

[questions.version]
type = "choice"
choices = ["3.11", "3.12"]
default = "3.12"

[questions.tags]
type = "multichoice"
choices = ["a", "b"]
default = ["a"]
"#;

    fn table(s: &str) -> toml::Table {
        toml::from_str(s).unwrap()
    }

    #[test]
    fn precedence_answers_vars_default_ask() {
        let spec = TemplateSpec::parse(SPEC).unwrap();
        let asked = |_: &str, _: &Question| Some(toml::Value::from("asked"));
        let r = resolve_answers(&spec, &table(""), &table(""), asked).unwrap();
        assert_eq!(r["name"].as_str(), Some("asked"));
        assert_eq!(r["version"].as_str(), Some("3.12"));
        let vars = table("name = \"from-vars\"\nversion = \"3.11\"");
        let r = resolve_answers(&spec, &table(""), &vars, |_, _| None).unwrap();
        assert_eq!(r["name"].as_str(), Some("from-vars"));
        assert_eq!(r["version"].as_str(), Some("3.11"));
        let r = resolve_answers(&spec, &table("name = \"layer\""), &vars, |_, _| None).unwrap();
        assert_eq!(r["name"].as_str(), Some("layer"));
        // Questions come back in declaration order.
        assert_eq!(r.keys().collect::<Vec<_>>(), ["name", "version", "tags"]);
    }

    #[test]
    fn missing_or_invalid_answers() {
        let spec = TemplateSpec::parse(SPEC).unwrap();
        let none = |_: &str, _: &Question| None;
        assert!(matches!(
            resolve_answers(&spec, &table(""), &table(""), none),
            Err(Error::MissingAnswer(n)) if n == "name"
        ));
        for bad in [
            "name = \"Bad Name\"",
            "name = 3",
            "name = \"ok\"\nversion = \"2.7\"",
            "name = \"ok\"\ntags = [\"c\"]",
        ] {
            let r = resolve_answers(&spec, &table(bad), &table(""), none);
            assert!(matches!(r, Err(Error::InvalidAnswer { .. })), "{bad}");
        }
    }

    #[test]
    fn rejects_bad_specs() {
        let no_choices = "[template]\nname = \"t\"\n[questions.x]\ntype = \"choice\"\n";
        assert!(matches!(
            TemplateSpec::parse(no_choices),
            Err(Error::InvalidTemplate(_))
        ));
        let bad_re =
            "[template]\nname = \"t\"\n[questions.x]\ntype = \"string\"\nvalidate = \"(\"\n";
        assert!(matches!(
            TemplateSpec::parse(bad_re),
            Err(Error::InvalidTemplate(_))
        ));
        let too_new = "[template]\nname = \"t\"\nmin_tool_version = \"99.0\"\n";
        assert!(matches!(
            TemplateSpec::parse(too_new),
            Err(Error::ToolVersion { .. })
        ));
        assert!(
            TemplateSpec::parse("[template]\nname = \"t\"\nmin_tool_version = \"0.0\"\n").is_ok()
        );
        let bad_default = "[template]\nname = \"t\"\n[questions.x]\ntype = \"choice\"\nchoices = [\"a\"]\ndefault = \"b\"\n";
        assert!(matches!(
            TemplateSpec::parse(bad_default),
            Err(Error::InvalidTemplate(_))
        ));
        let both =
            "[template]\nname = \"t\"\n[questions.x]\ntype = \"string\"\n[computed]\nx = \"y\"\n";
        assert!(matches!(
            TemplateSpec::parse(both),
            Err(Error::InvalidTemplate(_))
        ));
        let unknown = "[template]\nname = \"t\"\n[exports]\nx = \"1\"\n";
        assert!(matches!(
            TemplateSpec::parse(unknown),
            Err(Error::TemplateSpec(_))
        ));
    }
}

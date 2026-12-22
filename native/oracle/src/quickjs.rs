use std::path::PathBuf;

use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::{CaughtError, Ctx, Module};

const EMBEDDED: &[(&str, &str)] = &[
    ("host.js", include_str!("../js/host.js")),
    (
        "core/conductor.js",
        include_str!("../../../core/conductor.js"),
    ),
    (
        "core/director.js",
        include_str!("../../../core/director.js"),
    ),
    ("core/engine.js", include_str!("../../../core/engine.js")),
    ("core/reader.js", include_str!("../../../core/reader.js")),
    (
        "core/scheduler.js",
        include_str!("../../../core/scheduler.js"),
    ),
    (
        "core/settings.js",
        include_str!("../../../core/settings.js"),
    ),
    ("core/text.js", include_str!("../../../core/text.js")),
    ("core/yarn.js", include_str!("../../../core/yarn.js")),
];

#[derive(Debug, Clone, Default)]
pub struct Modules {
    root: Option<PathBuf>,
    aliases: Vec<(String, String)>,
}

impl Modules {
    pub fn embedded() -> Modules {
        Modules::default()
    }

    pub fn disk(root: impl Into<PathBuf>) -> Modules {
        Modules {
            root: Some(root.into()),
            aliases: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_alias(mut self, name: &str, file: &str) -> Modules {
        self.aliases.push((name.to_string(), file.to_string()));
        self
    }
}

impl Resolver for Modules {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<String> {
        Ok(join(base, name))
    }
}

impl Loader for Modules {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<Module<'js>> {
        let file = self
            .aliases
            .iter()
            .find(|(known, _)| known == name)
            .map_or(name, |(_, file)| file.as_str());
        let source = match &self.root {
            Some(root) => std::fs::read_to_string(root.join(file)).ok(),
            None => EMBEDDED
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, source)| source.to_string()),
        };
        let source = source.ok_or_else(|| rquickjs::Error::new_loading(name))?;
        let module = Module::declare(ctx.clone(), name, source)?;
        module.meta()?.set("url", name)?;
        Ok(module)
    }
}

pub fn join(base: &str, name: &str) -> String {
    if !name.starts_with('.') {
        return name.to_string();
    }
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    for segment in name.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

pub fn describe(error: CaughtError<'_>) -> String {
    match error {
        CaughtError::Exception(exception) => {
            let stack = exception.stack().unwrap_or_default();
            format!("{}\n{}", exception.message().unwrap_or_default(), stack)
                .trim_end()
                .to_string()
        }
        CaughtError::Value(value) => format!("thrown value: {value:?}"),
        CaughtError::Error(error) => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::join;

    #[test]
    fn module_names_resolve_like_paths() {
        assert_eq!(join("host.js", "./core/conductor.js"), "core/conductor.js");
        assert_eq!(join("core/conductor.js", "./engine.js"), "core/engine.js");
        assert_eq!(
            join("tests/core/run.js", "../../core/text.js"),
            "core/text.js"
        );
        assert_eq!(join("tests/core/run.js", "gi://GLib"), "gi://GLib");
    }
}

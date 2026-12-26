use include_dir::{Dir, DirEntry, include_dir};
use interpreter::interpreter::module_source::{MemorySource, ModuleSource};
use std::{
    collections::HashSet,
    path::{Component, Path, PathBuf},
};

static PRELUDE: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../prelude");

pub const BAKED_ROOT: &str = "/prelude";

pub fn baked_prelude() -> MemorySource {
    collect(&PRELUDE, MemorySource::new())
}

fn module_path(name: &str) -> Result<PathBuf, String> {
    let relative = Path::new(name);
    let plain = !name.is_empty()
        && relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
    if plain {
        Ok(Path::new(BAKED_ROOT).join(format!("{name}.b2")))
    } else {
        Err(format!("invalid module name {name:?}"))
    }
}

pub fn source_with(modules: &[(String, String)]) -> Result<MemorySource, String> {
    let baked = baked_prelude();
    let mut taken = HashSet::new();
    modules
        .iter()
        .try_fold(baked.clone(), |source, (name, contents)| {
            let path = module_path(name)?;
            if baked.is_file(&path) {
                return Err(format!(
                    "module {name} collides with a built-in prelude module"
                ));
            }
            if !taken.insert(path.clone()) {
                return Err(format!("module {name} was supplied more than once"));
            }
            Ok(source.with_file(path, contents.as_str()))
        })
}

fn collect(dir: &Dir<'static>, source: MemorySource) -> MemorySource {
    dir.entries()
        .iter()
        .fold(source, |source, entry| match entry {
            DirEntry::Dir(inner) => collect(inner, source),
            DirEntry::File(file) => match file.contents_utf8() {
                Some(text) if file.path().extension().is_some_and(|ext| ext == "b2") => {
                    source.with_file(Path::new(BAKED_ROOT).join(file.path()), text)
                }
                _ => source,
            },
        })
}

use include_dir::{Dir, DirEntry, include_dir};
use interpreter::interpreter::module_source::MemorySource;
use std::path::Path;

static PRELUDE: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../prelude");

pub const BAKED_ROOT: &str = "/prelude";

pub fn baked_prelude() -> MemorySource {
    collect(&PRELUDE, MemorySource::new())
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

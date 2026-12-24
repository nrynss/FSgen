//! Walking a directory and drawing it as a tree.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Which entries to leave out. A skipped directory hides everything below it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub skip_dirs: Vec<OsString>,
    pub skip_files: Vec<OsString>,
    pub hide_files: bool,
}

impl Filter {
    fn keeps(&self, entry: &Entry) -> bool {
        if entry.is_dir {
            !self.skip_dirs.contains(&entry.name)
        } else {
            !self.hide_files && !self.skip_files.contains(&entry.name)
        }
    }
}

struct Entry {
    name: OsString,
    is_dir: bool,
}

/// Writes the tree below `root`, starting with the name of `root` itself.
pub fn write_tree(root: &Path, filter: &Filter, out: &mut impl Write) -> io::Result<()> {
    let name = root.file_name().and_then(|name| name.to_str());
    writeln!(out, "{}", name.unwrap_or("."))?;
    write_dir(root, filter, &mut String::new(), out)
}

fn write_dir(
    dir: &Path,
    filter: &Filter,
    prefix: &mut String,
    out: &mut impl Write,
) -> io::Result<()> {
    let entries = match sorted_entries(dir) {
        Ok(entries) => entries,
        Err(error) => return writeln!(out, "{prefix}├── Error reading directory: {error}"),
    };
    for (index, entry) in entries.iter().enumerate() {
        if !filter.keeps(entry) {
            continue;
        }
        // The last entry is the last one on disk, even when the filter hides it.
        let (connector, indent) = if index + 1 == entries.len() {
            ("└── ", "    ")
        } else {
            ("├── ", "│   ")
        };
        writeln!(out, "{prefix}{connector}{}", entry.name.display())?;
        if entry.is_dir {
            let parent_len = prefix.len();
            prefix.push_str(indent);
            write_dir(&dir.join(&entry.name), filter, prefix, out)?;
            prefix.truncate(parent_len);
        }
    }
    Ok(())
}

/// The entries of `dir`: directories first, then everything else, each in byte order.
/// A symbolic link counts as a file, so the walk never follows one.
fn sorted_entries(dir: &Path) -> io::Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = fs::read_dir(dir)?
        .flatten()
        .map(|entry| Entry {
            is_dir: entry.file_type().is_ok_and(|kind| kind.is_dir()),
            name: entry.file_name(),
        })
        .collect();
    entries.sort_unstable_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A directory under the system temp folder that is removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("fsgen-{}-{name}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn file(&self, path: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }

        /// The tree without its first line, which is the temp folder's own name.
        fn tree(&self, filter: &Filter) -> String {
            let mut out = Vec::new();
            write_tree(&self.0, filter, &mut out).unwrap();
            let text = String::from_utf8(out).unwrap();
            text.split_once('\n').unwrap().1.to_owned()
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn draws_directories_first_in_byte_order() {
        let temp = TempDir::new("order");
        for path in ["b.txt", "A.txt", "z/one", "z/two", "m/deep/leaf"] {
            temp.file(path);
        }
        assert_eq!(
            temp.tree(&Filter::default()),
            "├── m\n│   └── deep\n│       └── leaf\n├── z\n│   ├── one\n│   └── two\n├── A.txt\n└── b.txt\n"
        );
    }

    #[test]
    fn filters_directories_and_files() {
        let temp = TempDir::new("filter");
        for path in ["a", "b", "skip/hidden", "keep/a"] {
            temp.file(path);
        }
        let filter = Filter {
            skip_dirs: vec!["skip".into()],
            skip_files: vec!["a".into()],
            hide_files: false,
        };
        assert_eq!(temp.tree(&filter), "├── keep\n└── b\n");
        let dirs_only = Filter {
            hide_files: true,
            ..Filter::default()
        };
        assert_eq!(temp.tree(&dirs_only), "├── keep\n├── skip\n");
    }

    #[test]
    fn reports_a_directory_it_cannot_read() {
        let missing = Path::new("/no/such/dir");
        let error = fs::read_dir(missing).unwrap_err(); // The wording depends on the system.
        let mut out = Vec::new();
        write_tree(missing, &Filter::default(), &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("dir\n├── Error reading directory: {error}\n")
        );
    }
}

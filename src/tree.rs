//! Walking a directory and drawing it as a tree.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::vec;

use rayon::prelude::*;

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

/// What one directory holds, in the order it is drawn, or why it could not be read.
type Listing = io::Result<Vec<Entry>>;

/// Listings read before drawing: one queue per level of the tree, in the order they are drawn.
type Ahead = Vec<vec::IntoIter<Listing>>;

/// Writes the tree below `root`, starting with the name of `root` itself.
///
/// With one thread, each directory is read when it is drawn. With more, all of them are read first.
pub fn write_tree(
    root: &Path,
    filter: &Filter,
    threads: usize,
    out: &mut impl Write,
) -> io::Result<()> {
    let mut ahead = if threads > 1 {
        read_ahead(root, filter, threads)?
    } else {
        Ahead::new()
    };
    let name = root.file_name().and_then(|name| name.to_str());
    writeln!(out, "{}", name.unwrap_or("."))?;
    write_dir(root, filter, &mut ahead, 0, &mut String::new(), out)
}

/// Reads every directory that will be drawn, one level at a time, sharing each level between
/// `threads` threads.
fn read_ahead(root: &Path, filter: &Filter, threads: usize) -> io::Result<Ahead> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(io::Error::other)?;
    let mut ahead = Ahead::new();
    let mut dirs = vec![root.to_path_buf()];
    while !dirs.is_empty() {
        let level: Vec<Listing> =
            pool.install(|| dirs.par_iter().map(|dir| sorted_entries(dir)).collect());
        let mut next = Vec::new();
        for (dir, listing) in dirs.iter().zip(&level) {
            for entry in listing.iter().flatten() {
                if entry.is_dir && filter.keeps(entry) {
                    next.push(dir.join(&entry.name));
                }
            }
        }
        ahead.push(level.into_iter());
        dirs = next;
    }
    Ok(ahead)
}

fn write_dir(
    dir: &Path,
    filter: &Filter,
    ahead: &mut Ahead,
    depth: usize,
    prefix: &mut String,
    out: &mut impl Write,
) -> io::Result<()> {
    let read = ahead.get_mut(depth).and_then(Iterator::next);
    let entries = match read.unwrap_or_else(|| sorted_entries(dir)) {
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
            write_dir(
                &dir.join(&entry.name),
                filter,
                ahead,
                depth + 1,
                prefix,
                out,
            )?;
            prefix.truncate(parent_len);
        }
    }
    Ok(())
}

/// The entries of `dir`: directories first, then everything else, each in byte order.
/// A symbolic link counts as a file, so the walk never follows one.
fn sorted_entries(dir: &Path) -> Listing {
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

    /// The tree as text, which must be the same with one thread and with several.
    fn tree_of(root: &Path, filter: &Filter) -> String {
        let [one, four] = [1, 4].map(|threads| {
            let mut out = Vec::new();
            write_tree(root, filter, threads, &mut out).unwrap();
            String::from_utf8(out).unwrap()
        });
        assert_eq!(one, four);
        one
    }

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
            let text = tree_of(&self.0, filter);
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
        assert_eq!(
            tree_of(missing, &Filter::default()),
            format!("dir\n├── Error reading directory: {error}\n")
        );
    }
}

# FSgen

A small learning project: the same command-line tool written in Rust and in [Blood](https://github.com/anomalyco/blood).

FSgen writes a folder's structure to a text file. It began as a way to learn Rust and to get folder listings on Windows. The Rust version has since been rewritten in the 2024 edition and ported to Blood, so you can read the two side by side.

The program is small enough to read in one sitting, but it covers arguments, files, recursion, sorting, errors, tests, threads and performance. For everyday use, try `tree` or `eza --tree`, which do more.

```
$ fsgen -i myapp -s node_modules -o structure.txt
$ cat structure.txt
myapp
├── docs
│   └── setup.md
├── src
│   ├── routes
│   │   └── users.js
│   └── app.js
├── README.md
└── package.json
```

## Compare the code

| Part | Rust | Blood |
|---|---|---|
| Start, messages and exit codes | [`src/main.rs`](src/main.rs) | [`blood/main.blood`](blood/main.blood) |
| Command-line arguments | [`src/cli.rs`](src/cli.rs) | [`blood/args.blood`](blood/args.blood) |
| Walking and drawing the tree | [`src/tree.rs`](src/tree.rs) | [`blood/tree.blood`](blood/tree.blood) |

Both use the same design and have tests beside the code. The original version is in the [v0.1.0 source](https://github.com/nrynss/FSgen/blob/v0.1.0/src/main.rs).

Some differences to look for:

- **Side effects:** a Blood function lists what it touches, such as `needs { std.sys.Fs }`. In Rust you find out by reading the body.
- **Testing files:** the Blood tests swap in an in-memory file system. The Rust tests create real temporary folders.
- **Errors:** Rust wraps the return value and the error in a `Result`. Blood keeps the plain return type and lists the errors beside it, as in `fails { std.sys.IoError }`.
- **Threads:** Rust uses the [rayon](https://github.com/rayon-rs/rayon) package to read folders in parallel. Blood has this built in, and a function that uses it says so with `needs { std.tasks.Tasks }`.

## Build and test

**Rust:** with [rustup](https://rustup.rs), the right version (1.100.1) is picked for you.

```bash
cargo test
cargo build --release    # target/release/fsgen
```

**Blood:** written for Blood 0.0.22. Blood is pre-alpha, so newer versions may need changes.

```bash
cd blood
blood test
blood build -o build/fsgen
```

The [v0.1.0 release](https://github.com/nrynss/FSgen/releases/tag/v0.1.0) has ready-made binaries for Windows, macOS and Linux, built from the original version.

## Usage

```
fsgen [-i <input_directory>] [-s <skip_dir1> <skip_dir2> ...] [-f <skip_file1> <skip_file2> ...] [-o <output_file>] [-j <threads>] [--no-files]
```

- `-i <input_directory>`: folder to list (default: current folder)
- `-s <skip_dir1> <skip_dir2> ...`: folder names to skip, with everything inside them
- `-f <skip_file1> <skip_file2> ...`: file names to skip
- `-o <output_file>`: file to write (default: `output.txt`)
- `-j <threads>`: how many folders to read at once, from 1 to 256 (default: 1)
- `--no-files`: show folders only

```bash
# List the current folder without node_modules and .git
fsgen -s node_modules .git

# Skip both folders and files
fsgen -i ~/projects/myapp -s node_modules .git -f package.json .env -o myapp_structure.txt

# Read a large folder faster, using more memory
fsgen -i ~/projects -j 4
```

Good to know:

- Names must match exactly. There are no patterns, and `.gitignore` is not read.
- Folders come first, then files, each sorted by byte order, so `README.md` comes before `package.json`.
- Links are listed but not followed.
- The output file lists itself if it is inside the folder being listed.
- If the last item in a folder is skipped, the item before it still gets `├──` instead of `└──`.

## Speed

| | Original | Rust | Blood | Rust, `-j 4` | Blood, `-j 4` |
|---|---|---|---|---|---|
| One folder with 3,000 files | 25.0 ms | 10.9 ms | 9.9 ms | 10.0 ms | 10.5 ms |
| 323,000 files and folders | 2.53 s | 0.42 s | 0.40 s | 0.19 s | 0.18 s |
| Peak memory on the large tree | 187 MB | 3 MB | 3 MB | 26 MB | 27 MB |

These are medians on an Apple M3 Pro, with all the Rust code built by Rust 1.100.1. The Rust and Blood versions ran in shuffled order, and the original ran separately on the large tree.

Without `-j`, the gaps between Rust and Blood are too small to tell from noise. With `-j 4`, Blood was about 5% faster on the large tree in each of three batches.

What the numbers taught:

- **Buffer your writes.** The original sent each line to the file in several small writes. Changing only that made it 3.5 times faster on the large tree.
- **Then look at the sort.** The original asked for each item's type again on every comparison. The rewrite asks once per item.
- **Then use more threads, but not too many.** Four threads halve the time on the large tree, but use more memory because everything is read before drawing starts. They don't help with a single folder, and on this machine twelve threads were slower than four.
- **The language mattered least.** With the same design, Rust and Blood finish close together.

## License

[Apache License 2.0](LICENSE)

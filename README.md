# finderhop

A fast fuzzy finder for files and folders on macOS, written in Rust for the
fish shell. Type a few letters of a name to jump to a folder, open a file in
Vim or list the matches. It finds places you've never visited, and learns
which ones you use most.

```fish
f fndr        # cd ~/code/finder
f -v crgtml   # vim Cargo.toml
```

## Commands

| Command | What it does |
| --- | --- |
| `f <words>` | Jump to the best matching folder |
| `f -v <words>` | Open the best matching file in Vim |
| `f -l <words>` | List the best 10 files and folders |
| `f -p <words>` | Jump to a folder in the current git project |
| `f -vp <words>` | Open a file from the current git project |
| `f -lp <words>` | List matches from the current git project |
| `f` | Go to your home folder |

Press Tab after `f`, `f -v` or `f -p` to choose from the closest matches.

Letters must be in order but can have gaps, and case doesn't matter. Extra
words narrow the search, parent folder first: `f config nvim`.

## Install

You need macOS, [Rust](https://rustup.rs), [fish](https://fishshell.com) and
Vim. In fish:

```fish
git clone https://github.com/CheckToSee/finderhop.git
cd finderhop
cargo install --path .
fish_add_path ~/.cargo/bin

mkdir -p ~/.config/fish/functions ~/.config/fish/conf.d
ln -s $PWD/fish/f.fish ~/.config/fish/functions/f.fish
ln -s $PWD/fish/finder.fish ~/.config/fish/conf.d/finder.fish
```

Then open a new terminal. The installed program is called `finder`.

The links point into the cloned folder, so keep it where it is. To update:

```fish
git pull
cargo install --path .
```

## How it works

- The first search scans your home folder and saves the paths, so later
  searches are quick. A saved index older than 5 minutes is refreshed in the
  background after a search.
- A new file can be missing from the first search after you create it. Run
  `finder index` to rescan straight away. Searches with `-p` always scan the
  project, so they're never out of date.
- Folders named `.git`, `node_modules`, `target` and `Library` are skipped.
- Folders you visit often and recently rank higher.

Everything stays on your Mac: the index is in `~/.cache/finder`, and the
history of folders you visit is in `~/.local/share/finder`.

## Using `finder` directly

`f` is a small wrapper around `finder`, which also works in scripts:

```fish
finder search --files --limit 5 notes
```

| Option | What it does |
| --- | --- |
| `--files`, `--folders` | Return only files or only folders |
| `--project` | Search only the current git project |
| `--limit <n>` | Return at most `n` results |
| `--times` | Print how long the search took |

## Uninstall

```fish
cargo uninstall finderhop
rm ~/.config/fish/functions/f.fish ~/.config/fish/conf.d/finder.fish
rm -r ~/.cache/finder ~/.local/share/finder
```

The last line deletes the saved index and your visit history.

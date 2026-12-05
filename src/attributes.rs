//! Which files `.gitattributes` marks `linguist-generated` or `linguist-vendored`, read as git
//! reads it: every `.gitattributes` from the file's directory up to the repository root (the first
//! directory holding `.git`), the deeper file first, then the last line naming the attribute. A line
//! with a field git refuses, such as a trailing `# comment`, sets nothing. As linguist reads values,
//! `attr` and `attr=<anything but false>` mark; `-attr`, `attr=false` and `!attr` do not. Not read:
//! macros, negative patterns and a symlinked `.gitattributes`, which git ignores, and
//! `.git/info/attributes` and the global file, which GitHub never sees. A symlinked source takes
//! its target's attributes. [`Attributes::repository`] places a file below the same root.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ignore::gitignore::{Gitignore, GitignoreBuilder};

#[derive(Default)]
pub(crate) struct Attributes {
    canonical: HashMap<PathBuf, Option<PathBuf>>,
    /// Deepest `.gitattributes` first.
    chains: HashMap<PathBuf, Rc<[Rc<Marks>]>>,
    roots: HashMap<PathBuf, Option<Rc<Path>>>,
}

/// The marks of one `.gitattributes`, one matcher per attribute: an unmarking line is a whitelist
/// glob, so [`Gitignore::matched`] returns the state of the last line that names the attribute.
struct Marks {
    generated: Gitignore,
    vendored: Gitignore,
}

impl Attributes {
    /// Whether `file` is marked `linguist-generated` or `linguist-vendored`.
    pub(crate) fn marked(&mut self, file: &Path) -> bool {
        let Some(path) = self.resolve(file) else {
            return false;
        };
        let Some(directory) = path.parent() else {
            return false;
        };
        let chain = self.chain(directory);
        let decided = |attribute: fn(&Marks) -> &Gitignore| {
            chain
                .iter()
                .map(|marks| attribute(marks).matched(&path, false))
                .find(|state| !state.is_none())
                .is_some_and(|state| state.is_ignore())
        };
        decided(|marks| &marks.generated) || decided(|marks| &marks.vendored)
    }

    /// The root of the repository holding `file` and its path below it, or `None` outside one.
    pub(crate) fn repository(&mut self, file: &Path) -> Option<(Rc<Path>, PathBuf)> {
        let path = self.resolve(file)?;
        let root = self.root(path.parent()?)?;
        let relative = path.strip_prefix(&root).ok()?.to_path_buf();
        Some((root, relative))
    }

    /// A symlink answers for its target, so the spelling of a file the walk kept cannot matter.
    fn resolve(&mut self, file: &Path) -> Option<PathBuf> {
        if file.is_symlink() {
            return std::fs::canonicalize(file).ok();
        }
        let (parent, name) = (file.parent()?, file.file_name()?);
        let directory = self
            .canonical
            .entry(parent.to_path_buf())
            // `canonicalize("")` fails: a bare file name lives in the working directory.
            .or_insert_with(|| std::fs::canonicalize(parent.join(".")).ok())
            .as_ref()?;
        Some(directory.join(name))
    }

    /// The nearest directory at or above canonical `directory` that holds `.git`.
    fn root(&mut self, directory: &Path) -> Option<Rc<Path>> {
        if let Some(root) = self.roots.get(directory) {
            return root.clone();
        }
        let root = if directory.join(".git").exists() {
            Some(Rc::from(directory))
        } else {
            directory.parent().and_then(|parent| self.root(parent))
        };
        self.roots.insert(directory.to_path_buf(), root.clone());
        root
    }

    /// The marks that apply in canonical `directory`, deepest first.
    fn chain(&mut self, directory: &Path) -> Rc<[Rc<Marks>]> {
        if let Some(chain) = self.chains.get(directory) {
            return Rc::clone(chain);
        }
        let own = read_marks(directory);
        let above = match directory.parent() {
            Some(parent) if !directory.join(".git").exists() => self.chain(parent),
            _ => Rc::from([]),
        };
        let chain: Rc<[Rc<Marks>]> = own.into_iter().chain(above.iter().cloned()).collect();
        self.chains
            .insert(directory.to_path_buf(), Rc::clone(&chain));
        chain
    }
}

/// The linguist marks of `directory`'s own `.gitattributes`, or `None` without one that names them.
fn read_marks(directory: &Path) -> Option<Rc<Marks>> {
    let file = directory.join(".gitattributes");
    if !std::fs::symlink_metadata(&file).is_ok_and(|metadata| metadata.is_file()) {
        return None;
    }
    let bytes = std::fs::read(&file).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut generated = GitignoreBuilder::new(directory);
    let mut vendored = GitignoreBuilder::new(directory);
    let mut named = false;
    for line in text.strip_prefix('\u{feff}').unwrap_or(&text).lines() {
        let line = line.trim_start_matches([' ', '\t', '\r']);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (pattern, fields) = split_pattern(line);
        let Some(states) = fields
            .split_ascii_whitespace()
            .map(state_of)
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if pattern.starts_with('!') || pattern.starts_with("[attr]") {
            continue;
        }
        let glob = gitignore_glob(&pattern);
        for (attribute, marks) in states {
            let builder = match attribute {
                "linguist-generated" => &mut generated,
                "linguist-vendored" => &mut vendored,
                _ => continue,
            };
            named = true;
            let line = if marks {
                glob.clone()
            } else {
                format!("!{glob}")
            };
            let _ = builder.add_line(None, &line);
        }
    }
    if !named {
        return None;
    }
    Some(Rc::new(Marks {
        generated: generated.build().ok()?,
        vendored: vendored.build().ok()?,
    }))
}

/// The pattern and the rest of the line. A pattern opening with `"` is C-quoted, as git writes
/// names with spaces or non-ASCII bytes; one that does not unquote is a plain field, as in git.
fn split_pattern(line: &str) -> (String, &str) {
    if let Some(quoted) = line.strip_prefix('"')
        && let Some(unquoted) = unquote(quoted)
    {
        return unquoted;
    }
    let end = line.find([' ', '\t']).unwrap_or(line.len());
    (line[..end].to_owned(), &line[end..])
}

/// Git's `unquote_c_style` after the opening quote: the name, and what follows the closing quote.
fn unquote(quoted: &str) -> Option<(String, &str)> {
    let mut bytes = Vec::new();
    let mut chars = quoted.char_indices();
    while let Some((index, char)) = chars.next() {
        match char {
            '"' => {
                let name = String::from_utf8_lossy(&bytes).into_owned();
                return Some((name, &quoted[index + 1..]));
            }
            '\\' => {
                let byte = match chars.next()?.1 {
                    'a' => 0x07,
                    'b' => 0x08,
                    'f' => 0x0c,
                    'n' => b'\n',
                    'r' => b'\r',
                    't' => b'\t',
                    'v' => 0x0b,
                    '\\' => b'\\',
                    '"' => b'"',
                    first @ '0'..='3' => {
                        let mut value = first.to_digit(8)?;
                        for _ in 0..2 {
                            value = value * 8 + chars.next()?.1.to_digit(8)?;
                        }
                        u8::try_from(value).ok()?
                    }
                    _ => return None,
                };
                bytes.push(byte);
            }
            _ => bytes.extend_from_slice(char.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    None
}

/// An attribute field's name and whether it marks, or `None` for a name git refuses, which voids
/// the whole line.
fn state_of(field: &str) -> Option<(&str, bool)> {
    let (field, unmarked) = field
        .strip_prefix(['-', '!'])
        .map_or((field, false), |rest| (rest, true));
    let (name, value) = field
        .split_once('=')
        .map_or((field, None), |(name, value)| (name, Some(value)));
    let valid = !name.is_empty()
        && !name.starts_with('-')
        && !name.starts_with("builtin_")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte));
    valid.then_some((name, !unmarked && value != Some("false")))
}

/// A git pattern in the gitignore dialect [`GitignoreBuilder`] reads: braces escaped, since git
/// has no alternation, and a leading `#`, which gitignore reads as a comment.
fn gitignore_glob(pattern: &str) -> String {
    let mut glob = String::with_capacity(pattern.len() + 1);
    if pattern.starts_with('#') {
        glob.push('\\');
    }
    let mut chars = pattern.chars();
    while let Some(char) = chars.next() {
        match char {
            '\\' => {
                glob.push(char);
                glob.extend(chars.next());
            }
            '{' | '}' => {
                glob.push('\\');
                glob.push(char);
            }
            _ => glob.push(char),
        }
    }
    glob
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch tree outside any repository, canonicalised against macOS's `/var` symlink.
    struct Tree(PathBuf);

    impl Tree {
        fn new(name: &str, files: &[(&str, &str)]) -> Self {
            let root = std::fs::canonicalize(std::env::temp_dir())
                .expect("the system temporary directory exists")
                .join(format!(
                    "tooprolix-attributes-{name}-{}",
                    std::process::id()
                ));
            let _ = std::fs::remove_dir_all(&root);
            for (relative, contents) in files {
                let path = root.join(relative);
                std::fs::create_dir_all(path.parent().expect("a file has a parent"))
                    .expect("a scratch directory is creatable");
                std::fs::write(&path, contents).expect("a scratch file is writable");
            }
            Self(root)
        }

        /// The listed paths, created empty, that come out marked, in the order given.
        fn marked<'a>(&self, paths: &[&'a str]) -> Vec<&'a str> {
            for path in paths {
                let path = self.0.join(path);
                std::fs::create_dir_all(path.parent().expect("a file has a parent"))
                    .expect("a scratch directory is creatable");
                std::fs::write(&path, "").expect("a scratch file is writable");
            }
            let mut attributes = Attributes::default();
            paths
                .iter()
                .copied()
                .filter(|path| attributes.marked(&self.0.join(path)))
                .collect()
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_set_or_valued_attribute_marks_and_false_unset_or_unspecified_do_not() {
        let tree = Tree::new(
            "values",
            &[(
                ".gitattributes",
                "\u{feff}a.py linguist-generated\r\n\
                 b.py linguist-generated=true\n\
                 c.py text eol=lf linguist-vendored\n\
                 d.py linguist-generated=yes\n\
                 e.py linguist-generated=false\n\
                 f.py -linguist-generated\n\
                 g.py !linguist-vendored\n\
                 h.py linguist-documentation linguist-detectable=false\n\
                 # i.py linguist-generated\n\
                 j.py linguist-generated # a field git refuses voids the line\n\
                 k.py linguist-vendored builtin_objectmode\n\
                 l.py -linguist-generated=true\n",
            )],
        );

        let all = [
            "a.py", "b.py", "c.py", "d.py", "e.py", "f.py", "g.py", "h.py", "i.py", "j.py", "k.py",
            "l.py",
        ];
        assert_eq!(tree.marked(&all), ["a.py", "b.py", "c.py", "d.py"]);
    }

    #[test]
    fn the_last_line_naming_an_attribute_wins_and_a_deeper_file_beats_a_shallower_one() {
        let tree = Tree::new(
            "precedence",
            &[
                (
                    ".gitattributes",
                    "*.py linguist-generated\n\
                     keep.py -linguist-generated\n\
                     keep.py text\n\
                     both.py linguist-vendored\n\
                     both.py -linguist-generated\n\
                     !neg.py linguist-generated\n\
                     !keep.py linguist-generated\n",
                ),
                ("unmarked/.gitattributes", "*.py linguist-generated=false\n"),
                ("silent/.gitattributes", "*.py text\n"),
            ],
        );

        let all = [
            "x.py",
            "keep.py",
            "both.py",
            "neg.py",
            "unmarked/y.py",
            "unmarked/deeper/z.py",
            "silent/w.py",
        ];
        assert_eq!(
            tree.marked(&all),
            ["x.py", "both.py", "neg.py", "silent/w.py"]
        );
    }

    #[test]
    fn patterns_are_anchored_as_git_anchors_them() {
        let tree = Tree::new(
            "anchoring",
            &[
                (
                    ".gitattributes",
                    "gen/** linguist-generated\n\
                     api.py linguist-generated\n\
                     docs/ linguist-generated\n\
                     pkg/*.py linguist-generated\n\
                     /top.py linguist-vendored\n\
                     brace_{x,y}.py linguist-generated\n\
                     \"gen files/*.py\" linguist-generated\n\
                     \"q\\\"uote.py\"linguist-vendored\n\
                     \"#hash.py\" linguist-generated\n\
                     \"caf\\303\\251.py\" linguist-generated\n",
                ),
                ("nested/.gitattributes", "client/*.py linguist-generated\n"),
            ],
        );

        let all = [
            "gen/a/b.py",
            "other/gen/c.py",
            "deep/x/api.py",
            "docs/d.py",
            "pkg/a.py",
            "pkg/sub/b.py",
            "top.py",
            "sub/top.py",
            "nested/client/c.py",
            "client/c.py",
            "brace_x.py",
            "brace_{x,y}.py",
            "gen files/c.py",
            "q\"uote.py",
            "#hash.py",
            "caf\u{e9}.py",
        ];
        assert_eq!(
            tree.marked(&all),
            [
                "gen/a/b.py",
                "deep/x/api.py",
                "pkg/a.py",
                "top.py",
                "nested/client/c.py",
                "brace_{x,y}.py",
                "gen files/c.py",
                "q\"uote.py",
                "#hash.py",
                "caf\u{e9}.py",
            ]
        );
    }

    #[test]
    fn attributes_above_the_repository_root_do_not_apply() {
        let tree = Tree::new(
            "repository-root",
            &[
                (".gitattributes", "*.py linguist-generated\n"),
                ("repo/.git/HEAD", "ref: refs/heads/main\n"),
                ("repo/.gitattributes", "own.py linguist-vendored\n"),
                ("worktree/.git", "gitdir: /elsewhere\n"),
            ],
        );

        let all = ["plain/y.py", "repo/x.py", "repo/own.py", "worktree/z.py"];
        assert_eq!(tree.marked(&all), ["plain/y.py", "repo/own.py"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_attributes_file_is_not_read_and_a_symlinked_source_follows_its_target() {
        let tree = Tree::new(
            "symlinks",
            &[
                ("real/.gitattributes", "*.py linguist-generated\n"),
                ("linked/x.py", ""),
                (
                    "src/.gitattributes",
                    "alias.py linguist-generated\ntarget.py linguist-generated\n",
                ),
                ("src/real.py", ""),
                ("src/target.py", ""),
            ],
        );
        let link = |target: &str, link: &str| {
            std::os::unix::fs::symlink(target, tree.0.join(link)).expect("a symlink is creatable");
        };
        link("../real/.gitattributes", "linked/.gitattributes");
        link("real.py", "src/alias.py");
        link("target.py", "src/follows.py");

        let all = ["real/y.py", "linked/x.py", "src/alias.py", "src/follows.py"];
        assert_eq!(tree.marked(&all), ["real/y.py", "src/follows.py"]);
    }

    #[test]
    fn a_file_is_placed_below_its_repository_root_and_nowhere_outside_one() {
        let tree = Tree::new(
            "relative",
            &[
                ("repo/.git/HEAD", "ref: refs/heads/main\n"),
                ("repo/app/migrations/0001.py", ""),
                ("worktree/.git", "gitdir: /elsewhere\n"),
                ("worktree/examples/a.py", ""),
                ("plain/examples/b.py", ""),
            ],
        );
        let mut attributes = Attributes::default();
        let mut relative = |path: &str| {
            attributes
                .repository(&tree.0.join(path))
                .map(|(root, relative)| (root.to_path_buf(), relative))
        };

        assert_eq!(
            relative("repo/app/migrations/0001.py").map(|(root, _)| root),
            Some(tree.0.join("repo"))
        );
        assert_eq!(
            relative("repo/app/./migrations/0001.py").map(|(_, relative)| relative),
            Some(PathBuf::from("app/migrations/0001.py"))
        );
        assert_eq!(
            relative("worktree/examples/a.py").map(|(_, relative)| relative),
            Some(PathBuf::from("examples/a.py"))
        );
        assert_eq!(relative("plain/examples/b.py"), None);
    }

    #[test]
    fn dot_segments_resolve_and_a_missing_directory_is_not_marked() {
        let tree = Tree::new(
            "dot-segments",
            &[
                (".gitattributes", "gen/** linguist-generated\n"),
                ("gen/c.py", ""),
            ],
        );
        let mut attributes = Attributes::default();
        let typed = tree.0.join("gen/./../gen/c.py");

        assert!(attributes.marked(&typed), "{}", typed.display());
        assert!(!attributes.marked(Path::new("no/such/dir/c.py")));
    }
}

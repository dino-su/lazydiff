use anyhow::{Context, Result, bail};
use std::collections::HashSet;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub repo_dir: String,
    pub status: String,
    pub path: String,
    pub renamed_from: Option<String>,
}

impl Change {
    pub fn path_from_root(&self) -> String {
        format!("{}{}", self.repo_dir, self.path)
    }

    pub fn is_same_file(&self, other: &Change) -> bool {
        self.repo_dir == other.repo_dir && self.path == other.path
    }

    pub fn is_untracked(&self) -> bool {
        self.status == "??"
    }

    pub fn is_partly_staged(&self) -> bool {
        let is_conflict = self.status.contains('U') || ["AA", "DD"].contains(&self.status.as_str());
        !is_conflict && !self.is_untracked() && !self.status.contains(' ')
    }

    pub fn has_unstaged(&self) -> bool {
        !self.status.ends_with(' ')
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Branch {
    pub name: String,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub last_commit: Option<String>,
}

pub struct Status {
    // The repository's folder from the outer root, such as "wiki/"; empty for the outer repository.
    pub dir: String,
    pub branch: Branch,
    pub changes: Vec<Change>,
}

pub struct DiffLine {
    pub text: String,
    // Set only in a partly staged file, where staged and unstaged lines need telling apart.
    pub is_marked_unstaged: bool,
}

impl DiffLine {
    pub fn unmarked(text: &str) -> Vec<DiffLine> {
        text.lines().map(|line| DiffLine { text: line.to_string(), is_marked_unstaged: false }).collect()
    }
}

pub enum Staging {
    Staged,
    Unstaged,
}

// The outer repository first, then each nested repository found when lazydiff started.
pub struct Repos {
    repos: Vec<Repo>,
}

impl Repos {
    pub fn open(dir: &Path) -> Result<Repos> {
        let outer = Repo::open(dir)?;
        let mut repos = vec![];
        for dir in outer.nested_dirs()? {
            repos.push(Repo::at(outer.root.join(&dir), dir)?);
        }
        repos.insert(0, outer);
        Ok(Repos { repos })
    }

    pub fn root(&self) -> &Path {
        &self.repos[0].root
    }

    // A linked worktree keeps its index and branches outside its own folder.
    pub fn folders_to_watch(&self) -> Vec<&Path> {
        let mut folders = vec![self.root()];
        for repo in &self.repos {
            if !folders.iter().any(|folder| repo.git_dir.starts_with(folder)) {
                folders.push(&repo.git_dir);
            }
        }
        folders
    }

    pub fn status(&self) -> Result<Vec<Status>> {
        let mut statuses = self.repos.iter().map(Repo::status).collect::<Result<Vec<_>>>()?;
        // An untracked nested repository would also show as one "??" row of the outer repository.
        statuses[0].changes.retain(|c| !self.repos.iter().any(|r| r.dir == c.path));
        Ok(statuses)
    }

    pub fn diff(&self, change: &Change) -> Result<Vec<DiffLine>> {
        self.holder(change).diff(change)
    }

    pub fn toggle_stage(&self, change: &Change) -> Result<Staging> {
        self.holder(change).toggle_stage(change)
    }

    pub fn discard(&self, change: &Change) -> Result<()> {
        self.holder(change).discard(&change.path)
    }

    pub fn affects_status(&self, paths: &[PathBuf]) -> bool {
        // Writes inside a git directory count, because commits, checkouts and fetches happen there.
        if paths.is_empty() || paths.iter().any(|p| self.repos.iter().any(|r| p.starts_with(&r.git_dir))) {
            return true;
        }
        let mut left: Vec<PathBuf> = paths.to_vec();
        // Nested repositories first, so each path goes to the deepest repository that holds it.
        for repo in self.repos.iter().rev() {
            let (mine, rest) = left.into_iter().partition::<Vec<_>, _>(|p| p.starts_with(&repo.root));
            if !mine.is_empty() && repo.affects_status(&mine) {
                return true;
            }
            left = rest;
        }
        false
    }

    fn holder(&self, change: &Change) -> &Repo {
        let holder = self.repos.iter().find(|r| r.dir == change.repo_dir);
        holder.expect("every change comes from one of these repositories")
    }
}

struct Repo {
    root: PathBuf,
    // The folder from the outer root, such as "wiki/"; empty for the outer repository.
    dir: String,
    // Shared by all worktrees of the repository, so it also holds each linked worktree's index.
    git_dir: PathBuf,
}

impl Repo {
    fn open(dir: &Path) -> Result<Repo> {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .context("cannot run git")?;
        if !out.status.success() {
            bail!("{} is not inside a git repository", dir.display());
        }
        Repo::at(String::from_utf8(out.stdout)?.trim_end().into(), String::new())
    }

    fn at(root: PathBuf, dir: String) -> Result<Repo> {
        let mut repo = Repo { root, dir, git_dir: PathBuf::new() };
        let git_dir = repo.root.join(repo.git(&["rev-parse", "--git-common-dir"])?.trim_end());
        // The watcher reports real paths, so a path through a symlink would never match them.
        repo.git_dir = git_dir.canonicalize().with_context(|| format!("cannot open {}", git_dir.display()))?;
        Ok(repo)
    }

    // Only folders that git reports whole count, so a repository inside an ignored folder
    // such as node_modules/ stays out, and git need not list the files inside them.
    fn nested_dirs(&self) -> Result<Vec<String>> {
        let out = self.git(&["status", "--porcelain=v1", "-z", "--ignored", "--untracked-files=normal"])?;
        let mut dirs: Vec<String> = out
            .split('\0')
            .filter_map(|entry| entry.strip_prefix("!! ").or_else(|| entry.strip_prefix("?? ")))
            .filter(|path| path.ends_with('/') && self.root.join(path).join(".git").exists())
            .map(str::to_string)
            .collect();
        // Git lists untracked folders before ignored ones; sorting keeps the sections in path order.
        dirs.sort();
        Ok(dirs)
    }

    fn status(&self) -> Result<Status> {
        // A copy listed with its source would let an action on the copy reach the source too.
        let only_renames = ["-c", "status.renames=true"];
        let status = ["status", "--porcelain=v1", "-z", "--branch", "--untracked-files=all"];
        let out = self.git(&[&only_renames[..], &status[..]].concat())?;
        let mut fields = out.split('\0').filter(|f| !f.is_empty());
        let mut branch = Branch::default();
        let mut changes = Vec::new();
        while let Some(entry) = fields.next() {
            if let Some(header) = entry.strip_prefix("## ") {
                branch = parse_branch(header);
                continue;
            }
            if entry.len() < 4 {
                continue;
            }
            let status = entry[..2].to_string();
            let path = entry[3..].to_string();
            let renamed_from = status.contains('R').then(|| fields.next().map(str::to_string)).flatten();
            changes.push(Change { repo_dir: self.dir.clone(), status, path, renamed_from });
        }
        changes.sort_by(|a, b| a.path.cmp(&b.path));
        branch.last_commit = self.git(&["log", "-1", "--format=%h %s"]).ok().map(|s| s.trim_end().to_string());
        Ok(Status { dir: self.dir.clone(), branch, changes })
    }

    fn diff(&self, change: &Change) -> Result<Vec<DiffLine>> {
        if change.is_untracked() {
            let text = self.git_any_exit(&["diff", "--no-index", "--", "/dev/null", &change.path])?;
            return Ok(DiffLine::unmarked(&text));
        }
        let whole = self.diff_with(&[self.diff_base()], change)?;
        if !change.is_partly_staged() {
            return Ok(DiffLine::unmarked(&whole));
        }
        let index_to_work_tree = self.diff_with(&[], change)?;
        let head_to_index = self.diff_with(&["--cached"], change)?;
        let mut lines = staged_but_gone(&whole, &index_to_work_tree, &head_to_index);
        lines.extend(mark_unstaged(&whole, &index_to_work_tree, &head_to_index));
        Ok(lines)
    }

    fn diff_with(&self, sides: &[&str], change: &Change) -> Result<String> {
        let mut args = vec!["diff", "-M"];
        args.extend(sides);
        args.push("--");
        args.extend(change.renamed_from.as_deref());
        args.push(&change.path);
        self.git(&args)
    }

    fn toggle_stage(&self, change: &Change) -> Result<Staging> {
        if change.has_unstaged() {
            // Only the new path: git refuses an add that names a staged rename's old path.
            self.git(&["add", "--all", "--", &change.path])?;
            return Ok(Staging::Staged);
        }
        let mut args = if self.has_head() {
            vec!["restore", "--staged", "--", &change.path]
        } else {
            vec!["rm", "--cached", "--quiet", "--", &change.path]
        };
        args.extend(change.renamed_from.as_deref());
        self.git(&args)?;
        Ok(Staging::Unstaged)
    }

    // Makes the file match HEAD in the index and the work tree; a file HEAD lacks is deleted.
    // Reads the file's status afresh, because it may have changed since the user asked.
    fn discard(&self, path: &str) -> Result<()> {
        let Some(change) = self.status()?.changes.into_iter().find(|c| c.path == path) else {
            return Ok(());
        };
        if change.is_untracked() {
            return std::fs::remove_file(self.root.join(&change.path))
                .with_context(|| format!("cannot delete {}", change.path));
        }
        if !self.has_head() {
            self.git(&["rm", "--force", "--quiet", "--", &change.path])?;
            return Ok(());
        }
        self.git(&["restore", "--source=HEAD", "--staged", "--worktree", "--", &change.path])?;
        match &change.renamed_from {
            Some(old) => self.bring_back(old),
            None => Ok(()),
        }
    }

    // Undoes the removal half of a rename. A file that took the old name since then is not ours to overwrite.
    fn bring_back(&self, path: &str) -> Result<()> {
        let is_free = matches!(self.root.join(path).symlink_metadata(), Err(err) if err.kind() == ErrorKind::NotFound);
        let mut args = vec!["restore", "--source=HEAD", "--staged"];
        if is_free {
            args.push("--worktree");
        }
        args.extend(["--", path]);
        self.git(&args)?;
        Ok(())
    }

    fn affects_status(&self, paths: &[PathBuf]) -> bool {
        let mut input = Vec::new();
        for path in paths {
            input.extend(path.as_os_str().as_encoded_bytes());
            input.push(0);
        }
        // Exit 1 means none is ignored; any other failure counts as a change, to stay safe.
        match self.run_with_input(&["check-ignore", "--stdin", "-z"], input) {
            Ok(out) if out.status.success() => {
                let ignored = out.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()).count();
                ignored < paths.len()
            }
            _ => true,
        }
    }

    fn diff_base(&self) -> &'static str {
        if self.has_head() { "HEAD" } else { EMPTY_TREE }
    }

    fn has_head(&self) -> bool {
        self.git(&["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok()
    }

    fn git(&self, args: &[&str]) -> Result<String> {
        let out = self.run(args)?;
        if !out.status.success() {
            bail!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn git_any_exit(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.run(args)?.stdout).into_owned())
    }

    fn run(&self, args: &[&str]) -> Result<Output> {
        // A name such as "[id].tsx" must not reach the other files it matches as a pattern.
        self.command(&[&["--literal-pathspecs"], args].concat()).output().context("cannot run git")
    }

    fn run_with_input(&self, args: &[&str], input: Vec<u8>) -> Result<Output> {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("cannot run git")?;
        let mut stdin = child.stdin.take().expect("stdin is piped");
        // Write from another thread: git answers while it reads, and a full stdout pipe would block both.
        let writer = std::thread::spawn(move || stdin.write_all(&input));
        let out = child.wait_with_output()?;
        let _ = writer.join();
        Ok(out)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        // A refresh that wrote .git/index would wake the watcher and refresh again, forever.
        command.arg("--no-optional-locks").arg("-C").arg(&self.root).args(args);
        command
    }
}

// All three diffs share line numbers: the whole diff and the unstaged one end at the work tree,
// and the whole diff and the staged one start at HEAD.
fn mark_unstaged(whole: &str, index_to_work_tree: &str, head_to_index: &str) -> Vec<DiffLine> {
    let unstaged = changed_places(index_to_work_tree);
    let staged = changed_places(head_to_index);
    numbered(whole)
        .map(|(line, place)| DiffLine {
            text: line.to_string(),
            is_marked_unstaged: place.is_some_and(|place| match place {
                Place::Added(_) => unstaged.contains(&place),
                Place::Removed(_) => !staged.contains(&place),
            }),
        })
        .collect()
}

// A commit would include these changes, but the whole diff cannot show them.
fn staged_but_gone(whole: &str, index_to_work_tree: &str, head_to_index: &str) -> Vec<DiffLine> {
    let unstaged = changed_places(index_to_work_tree);
    let shown = changed_places(whole);
    let gone: Vec<&str> = numbered(head_to_index)
        .filter(|(_, place)| match place {
            Some(Place::Added(n)) => unstaged.contains(&Place::Removed(*n)),
            Some(Place::Removed(n)) => !shown.contains(&Place::Removed(*n)),
            None => false,
        })
        .map(|(line, _)| line)
        .collect();
    if gone.is_empty() {
        return Vec::new();
    }
    DiffLine::unmarked(&format!("Staged, but no longer in the work tree:\n{}\n\n", gone.join("\n")))
}

fn changed_places(diff: &str) -> HashSet<Place> {
    numbered(diff).filter_map(|(_, place)| place).collect()
}

// A changed line's number: in the new file when added, in the old file when removed.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Place {
    Added(u32),
    Removed(u32),
}

fn numbered(diff: &str) -> impl Iterator<Item = (&str, Option<Place>)> {
    // The next old and new line numbers; none before the first hunk, where "---" and "+++" are headers.
    let mut next: Option<(u32, u32)> = None;
    diff.lines().map(move |line| {
        if let Some(ranges) = line.strip_prefix("@@ -") {
            next = parse_hunk_start(ranges);
            return (line, None);
        }
        let Some((old, new)) = next.as_mut() else {
            return (line, None);
        };
        let place = match line.chars().next() {
            Some('+') => Some(Place::Added(*new)),
            Some('-') => Some(Place::Removed(*old)),
            // "\ No newline at end of file" is not a line of either file.
            Some('\\') => return (line, None),
            Some('d') => {
                next = None;
                return (line, None);
            }
            _ => None,
        };
        *old += u32::from(!matches!(place, Some(Place::Added(_))));
        *new += u32::from(!matches!(place, Some(Place::Removed(_))));
        (line, place)
    })
}

// Takes the rest of a hunk header after "@@ -", such as "1,5 +1,7 @@".
fn parse_hunk_start(ranges: &str) -> Option<(u32, u32)> {
    let (old, new) = ranges.split_once(" +")?;
    let start = |range: &str| range.split([',', ' ']).next()?.parse().ok();
    Some((start(old)?, start(new)?))
}

// Header forms: "main...origin/main [ahead 1, behind 2]", "HEAD (no branch)", "No commits yet on main".
fn parse_branch(header: &str) -> Branch {
    let (refs, counts) = match header.split_once(" [") {
        Some((refs, rest)) => (refs, rest.trim_end_matches(']')),
        None => (header, ""),
    };
    let refs = refs.strip_prefix("No commits yet on ").unwrap_or(refs);
    let (name, upstream) = match refs.split_once("...") {
        Some((name, upstream)) => (name, Some(upstream.to_string())),
        None => (refs, None),
    };
    let mut branch = Branch { name: name.to_string(), upstream, ..Branch::default() };
    for part in counts.split(", ") {
        if let Some(n) = part.strip_prefix("ahead ") {
            branch.ahead = n.parse().unwrap_or(0);
        } else if let Some(n) = part.strip_prefix("behind ") {
            branch.behind = n.parse().unwrap_or(0);
        }
    }
    branch
}

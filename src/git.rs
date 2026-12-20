use anyhow::{Context, Result, bail};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub status: String,
    pub path: String,
    pub renamed_from: Option<String>,
}

impl Change {
    pub fn is_untracked(&self) -> bool {
        self.status == "??"
    }

    fn has_unstaged(&self) -> bool {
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
    pub branch: Branch,
    pub changes: Vec<Change>,
}

pub enum Staging {
    Staged,
    Unstaged,
}

pub struct Repo {
    root: PathBuf,
}

impl Repo {
    pub fn open(dir: &Path) -> Result<Repo> {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .context("cannot run git")?;
        if !out.status.success() {
            bail!("{} is not inside a git repository", dir.display());
        }
        let root = String::from_utf8(out.stdout)?.trim_end().into();
        Ok(Repo { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn status(&self) -> Result<Status> {
        let out = self.git(&["status", "--porcelain=v1", "-z", "--branch", "--untracked-files=all"])?;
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
            let renamed_from = status.contains(['R', 'C']).then(|| fields.next().map(str::to_string)).flatten();
            changes.push(Change { status, path, renamed_from });
        }
        changes.sort_by(|a, b| a.path.cmp(&b.path));
        branch.last_commit = self.git(&["log", "-1", "--format=%h %s"]).ok().map(|s| s.trim_end().to_string());
        Ok(Status { branch, changes })
    }

    pub fn diff(&self, change: &Change) -> Result<String> {
        if change.is_untracked() {
            return self.git_any_exit(&["diff", "--no-index", "--", "/dev/null", &change.path]);
        }
        let mut args = vec!["diff", "-M", self.diff_base(), "--"];
        args.extend(change.renamed_from.as_deref());
        args.push(&change.path);
        self.git(&args)
    }

    pub fn toggle_stage(&self, change: &Change) -> Result<Staging> {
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
    pub fn discard(&self, path: &str) -> Result<()> {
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
        let mut args = vec!["restore", "--source=HEAD", "--staged", "--worktree", "--", &change.path];
        args.extend(change.renamed_from.as_deref());
        self.git(&args)?;
        Ok(())
    }

    // Writes inside .git count, because commits, checkouts and fetches happen there.
    pub fn affects_status(&self, paths: &[PathBuf]) -> bool {
        let git_dir = self.root.join(".git");
        if paths.is_empty() || paths.iter().any(|p| p.starts_with(&git_dir)) {
            return true;
        }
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
        self.command(args).output().context("cannot run git")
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

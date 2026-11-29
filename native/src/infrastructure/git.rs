use super::herdr::command;
use anyhow::{ensure, Context, Result};
use std::{
    ffi::OsStr,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Stdio,
};
use uuid::Uuid;

fn run(directory: &Path, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Result<String> {
    let output = command("git")
        .current_dir(directory)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .context("could not start Git")?;
    ensure!(
        output.status.success(),
        "Git: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned())
}

pub(crate) struct Worktree {
    directory: PathBuf,
    branch: String,
}

impl Worktree {
    pub fn create(repository: &Path, home: &Path, bot: &str) -> Result<Self> {
        let suffix = Uuid::new_v4();
        let root = home.join("worktrees");
        fs::create_dir_all(&root)?;
        let directory = std::path::absolute(&root)?.join(format!("{bot}-{suffix}"));
        let branch = format!("herdr/{bot}-{suffix}");
        run(
            repository,
            [
                OsStr::new("worktree"),
                OsStr::new("add"),
                OsStr::new("-b"),
                branch.as_ref(),
                directory.as_os_str(),
                "HEAD".as_ref(),
            ],
        )?;
        Ok(Self { directory, branch })
    }
    pub fn directory(&self) -> &Path {
        &self.directory
    }
    pub fn discard_unused(&self, repo: &Path) -> Result<()> {
        run(
            repo,
            [
                OsStr::new("worktree"),
                OsStr::new("remove"),
                self.directory.as_os_str(),
            ],
        )?;
        run(repo, ["branch", "-d", &self.branch])?;
        Ok(())
    }
}

/// Show tracked edits (including staged changes) and the names of untracked files.
pub(crate) fn changes(directory: &Path) -> Result<String> {
    let status = run(
        directory,
        [
            "-c",
            "core.quotepath=false",
            "status",
            "--short",
            "--branch",
            "--untracked-files=normal",
        ],
    )?;
    let has_head = command("git")
        .current_dir(directory)
        .args(["rev-parse", "--verify", "HEAD"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?
        .success();
    let mut cmd = command("git");
    cmd.current_dir(directory).args([
        "--no-pager",
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
    ]);
    if has_head {
        cmd.arg("HEAD");
    } else {
        let empty_tree = run(directory, ["hash-object", "-t", "tree", "--stdin"])?;
        cmd.arg(empty_tree);
    }
    cmd.arg("--");
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
    let mut bytes = Vec::new();
    const LIMIT: usize = 256 * 1024;
    child
        .stdout
        .take()
        .context("Git diff stdout")?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)?;
    let truncated = bytes.len() > LIMIT;
    if truncated {
        let _ = child.kill();
        bytes.truncate(LIMIT);
    }
    ensure!(child.wait()?.success() || truncated, "Git diff failed");
    let patch = String::from_utf8_lossy(&bytes);
    let tail = if truncated { "\n… (256 KiB)" } else { "" };
    Ok(format!("{status}\n\n{patch}{tail}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_checkout_keeps_source_untouched_and_exposes_local_changes() -> Result<()> {
        let original = tempfile::tempdir()?;
        let home = tempfile::tempdir()?;
        let repo = original.path();
        run(repo, ["init"])?;
        fs::write(repo.join("example.txt"), "original\n")?;
        run(repo, ["add", "example.txt"])?;
        assert!(changes(repo)?.contains("+original"));
        run(
            repo,
            [
                "-c",
                "user.name=QA",
                "-c",
                "user.email=qa@example.test",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-m",
                "fixture",
            ],
        )?;
        let tree = Worktree::create(repo, home.path(), "worker")?;
        assert!(run(tree.directory(), ["branch", "--show-current"])?.starts_with("herdr/worker-"));
        fs::write(tree.directory().join("example.txt"), "changed\n")?;
        fs::write(tree.directory().join("new.txt"), "untracked")?;
        let review = changes(tree.directory())?;
        assert!(
            review.contains("+changed") && review.contains("new.txt"),
            "{review}"
        );
        assert!(tree.discard_unused(repo).is_err());
        assert_eq!(fs::read_to_string(repo.join("example.txt"))?, "original\n");
        assert!(!repo.join("new.txt").exists());
        Ok(())
    }
}

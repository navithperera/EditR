//! Owner-initiated desktop actions on a dedicated local worktree.
//! This surface is never registered as an MCP tool.
use anyhow::{Context, Result, bail, ensure};
use editr_core::{
    platform::canonicalize,
    storage::{Store, hash},
};
use serde_json::{Value, json};
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
};
use uuid::Uuid;

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    // Do not run repository hooks, external diff drivers, a pager or inherited
    // credential helpers while preparing a workspace or reviewing changes.
    let mut child = Command::new("git")
        .current_dir(dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_NO_LAZY_FETCH", "1")
        .args([
            "--no-pager",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "submodule.recurse=false",
            "-c",
            "maintenance.auto=false",
            "-c",
            "gc.auto=0",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut data = Vec::new();
    let result = child
        .stdout
        .take()
        .unwrap()
        .take(512001)
        .read_to_end(&mut data);
    if result.is_err() || data.len() > 512000 {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result?;
    ensure!(
        data.len() <= 512000,
        "Too much output to review here. Check the worktree manually."
    );
    ensure!(
        status.success() || (args.contains(&"--no-index") && status.code() == Some(1)),
        "Git could not complete {}. Check the repository and branch.",
        args[0]
    );
    Ok(String::from_utf8_lossy(&data).trim_end().to_owned())
}
fn folder<'a>(s: &Store, path: &'a str) -> Result<&'a Path> {
    let root = Path::new(path);
    ensure!(
        root.is_absolute()
            && root.parent().is_some()
            && root.is_dir()
            && canonicalize(root)? == root,
        "Select a local folder"
    );
    ensure!(
        !s.config
            .vaults
            .iter()
            .any(|v| root.starts_with(&v.path) || v.path.starts_with(root)),
        "Choose a folder outside your vaults"
    );
    let support = canonicalize(&s.home)?;
    ensure!(
        !root.starts_with(&support) && !support.starts_with(root),
        "Private folder"
    );
    Ok(root)
}
fn check_config(repo: &Path) -> Result<()> {
    ensure!(
        repo.join(".git").symlink_metadata()?.is_dir(),
        "Choose the original Git repository"
    );
    let keys = git(
        repo,
        &[
            "config",
            "--local",
            "--no-includes",
            "--name-only",
            "--list",
        ],
    )?;
    for key in keys.lines() {
        let key = key.to_ascii_lowercase();
        ensure!(
            ![
                "filter.",
                "include.",
                "includeif.",
                "extensions.worktreeconfig",
                "core.worktree",
                "core.sparsecheckout",
                "core.attributesfile",
                "core.alternaterefscommand",
                "core.fsmonitor",
                "diff.external",
                "core.sshcommand",
                "url.",
                "credential.",
                "http.",
                "push.",
                "remote.origin.pushurl",
                "remote.origin.receivepack",
                "remote.origin.mirror"
            ]
            .iter()
            .any(|k| key.starts_with(k)),
            "This repository uses unsupported Git settings"
        );
    }
    ensure!(
        Path::new(&git(repo, &["rev-parse", "--show-toplevel"])?) == repo,
        "Select the repository root"
    );
    Ok(())
}
fn diff(dir: &Path, scope: &str, base: &str) -> Result<String> {
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--ignore-submodules=all",
    ];
    match scope {
        "branch" => args.push(base),
        "staged" => args.push("--cached"),
        "unstaged" => {}
        _ => bail!("Unknown diff"),
    }
    args.push("--");
    git(dir, &args)
}
pub fn run(s: &Store, cmd: &str, a: &Value) -> Result<Value> {
    ensure!(
        a.get("_client").is_none(),
        "Choose Code mode on the desktop"
    );
    let arg = |k: &str| a[k].as_str().with_context(|| format!("Missing {k}"));
    let repo = folder(s, arg("path")?)?;
    let parent = folder(s, arg("parent")?)?;
    ensure!(
        !parent.starts_with(repo),
        "Choose a worktree location outside the repository"
    );
    check_config(repo)?;
    let id = Uuid::parse_str(arg("id")?)?;
    let name = format!("editr-{id}");
    let branch = format!("editr/{id}");
    let target = parent.join(&name);
    let path = target.to_str().context("Invalid worktree path")?;
    if cmd == "code create" {
        ensure!(
            target.symlink_metadata().is_err(),
            "This location is in use"
        );
        let base = git(repo, &["rev-parse", "--verify", "HEAD^{commit}"])?;
        git(repo, &["worktree", "add", "-b", &branch, "--", path, &base])?;
        return Ok(json!({"base":base,"path":path,"branch":branch}));
    }
    let base = arg("base")?;
    ensure!(
        matches!(base.len(), 40 | 64) && base.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid base revision"
    );
    ensure!(
        folder(s, path)?.join(".git").symlink_metadata()?.is_file(),
        "Worktree missing"
    );
    ensure!(
        git(&target, &["symbolic-ref", "--short", "HEAD"])? == branch
            && canonicalize(Path::new(&git(
                &target,
                &["rev-parse", "--git-common-dir"]
            )?))?
                == repo.join(".git"),
        "Worktree changed"
    );
    let head = git(&target, &["rev-parse", "HEAD"])?;
    match cmd {
        "code review" => review(&target, base, &head),
        "code publish" => publish(&target, base, &head, &branch, arg("content")?),
        "code changes" => {
            let scope = arg("scope")?;
            let text = if scope == "turn" {
                let backup = Uuid::parse_str(arg("backup")?)?;
                let stored = s
                    .home
                    .join("ChatBackups")
                    .join(backup.to_string().to_uppercase());
                let file = Path::new(arg("file")?);
                ensure!(
                    stored.symlink_metadata()?.is_file()
                        && file.starts_with(&target)
                        && canonicalize(file)? == file
                        && file.is_file(),
                    "Check the changed file"
                );
                git(
                    &target,
                    &[
                        "diff",
                        "--no-index",
                        "--no-color",
                        "--no-ext-diff",
                        "--no-textconv",
                        "--",
                        stored.to_str().context("Invalid backup")?,
                        arg("file")?,
                    ],
                )?
            } else {
                diff(&target, scope, base)?
            };
            let status = git(&target, &["status", "--short", "--untracked-files=normal"])?;
            Ok(
                json!({"text":text,"status":status,"snapshot":hash(format!("{head}\n{text}").as_bytes())}),
            )
        }
        "code remove" => {
            ensure!(
                head == base
                    // Skip-worktree and assume-unchanged can hide edits from status.
                    && git(&target,&["ls-files","-v","-z"])?.split('\0').all(|row|row.is_empty() || row.starts_with("H "))
                    && git(
                        &target,
                        &[
                            "status",
                            "--porcelain",
                            "--ignored",
                            "--untracked-files=all"
                        ]
                    )?
                    .is_empty(),
                "Kept the worktree. It contains files or commits."
            );
            git(repo, &["worktree", "remove", "--", path])?;
            let deleted = git(repo, &["branch", "-d", "--", &branch]).is_ok();
            Ok(json!({"removed":true,"deletedBranch":deleted}))
        }
        _ => bail!("Unknown code command"),
    }
}

fn destination(dir: &Path) -> Result<(String, &'static str)> {
    let url = git(dir, &["config", "--get", "remote.origin.url"])?;
    let url = url.strip_suffix(".git").unwrap_or(&url);
    for (host, app) in [("github.com", "gh"), ("gitlab.com", "glab")] {
        let Some(slug) = url
            .strip_prefix(&format!("https://{host}/"))
            .or_else(|| url.strip_prefix(&format!("git@{host}:")))
        else {
            continue;
        };
        if slug.len() <= 200
            && slug.split('/').count() == 2
            && slug.split('/').all(|s| {
                !s.is_empty()
                    && !s.starts_with(['-', '.'])
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            })
        {
            return Ok((format!("https://{host}/{slug}"), app));
        }
    }
    bail!("Use an origin on github.com or gitlab.com with an owner and repository name.")
}
fn review(dir: &Path, base: &str, head: &str) -> Result<Value> {
    ensure!(
        head == base,
        "Review existing commits manually before publishing"
    );
    let (url, _) = destination(dir)?;
    let text = git(
        dir,
        &[
            "diff",
            "--cached",
            "--full-index",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--ignore-submodules=none",
            "--",
        ],
    )?;
    ensure!(
        !text.is_empty()
            && !text.contains("Binary files ")
            && !text.contains("Subproject commit ")
            && !text.contains('\u{fffd}'),
        "Stage only reviewable text files in the worktree first"
    );
    let tree = git(dir, &["write-tree"])?;
    // Build the preview from the immutable tree itself. A concurrent staging
    // change cannot substitute a different set of files after review.
    let verified = git(
        dir,
        &[
            "diff",
            "--full-index",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--ignore-submodules=none",
            head,
            &tree,
            "--",
        ],
    )?;
    ensure!(verified == text, "Staged files changed. Review again.");
    Ok(
        json!({"url":url,"text":text,"tree":tree,"snapshot":hash(format!("{head}\n{tree}\n{url}").as_bytes())}),
    )
}
fn identity(key: &str) -> Result<String> {
    let out = Command::new("git")
        .args(["config", "--global", "--get", key])
        .stdin(Stdio::null())
        .output()?;
    let value = String::from_utf8(out.stdout)?.trim().to_owned();
    ensure!(
        out.status.success() && !value.is_empty() && !value.contains(char::is_control),
        "Set {key} in Git before publishing."
    );
    Ok(value)
}
fn publish(dir: &Path, base: &str, head: &str, branch: &str, input: &str) -> Result<Value> {
    let request: Value = serde_json::from_str(input)?;
    let shown = review(dir, base, head)?;
    ensure!(
        request["confirmed"] == true && request["snapshot"] == shown["snapshot"],
        "Staged changes or destination changed. Review again."
    );
    let title = request["title"].as_str().unwrap_or("").trim();
    let body = request["body"].as_str().unwrap_or("").trim();
    ensure!(
        !title.is_empty()
            && title.len() <= 180
            && !title.contains(char::is_control)
            && !body.is_empty()
            && body.len() <= 10000
            && !body.contains('\0'),
        "Check the title and description"
    );
    let (url, app) = destination(dir)?;
    ensure!(shown["url"] == url, "Origin changed");
    let tool = ["/opt/homebrew/bin/", "/usr/local/bin/", "/usr/bin/"]
        .iter()
        .map(|p| format!("{p}{app}"))
        .find(|p| Path::new(p).is_file())
        .with_context(|| format!("Install {app} and sign in before publishing."))?;
    let slug = url.rsplit_once(".com/").unwrap().1;
    let home = crate::home_directory().context("Home folder unavailable")?;
    let cli = |args: &[&str]| {
        Command::new(&tool)
            .current_dir(&home)
            .env("GH_PROMPT_DISABLED", "1")
            .env("GLAB_PROMPT_DISABLED", "1")
            .env("NO_COLOR", "1")
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    ensure!(
        cli(&["auth", "status"]),
        "Sign into {app} before publishing"
    );
    let name = identity("user.name")?;
    let email = identity("user.email")?;
    let tree = shown["tree"].as_str().unwrap();
    let commit = git(
        dir,
        &[
            "-c",
            &format!("user.name={name}"),
            "-c",
            &format!("user.email={email}"),
            "commit-tree",
            tree,
            "-p",
            head,
            "-m",
            title,
        ],
    )?;
    git(
        dir,
        &["update-ref", &format!("refs/heads/{branch}"), &commit, head],
    )?;
    // Git delegates credential exchange to the owner's CLI. EditR never handles
    // tokens. Push only the reviewed commit to a new, non-forced remote ref.
    let pushed = Command::new("git")
        .current_dir(dir)
        .env_clear()
        .env("HOME", &home)
        .env("PATH", "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "https")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "credential.helper=",
            "-c",
            &format!("credential.helper=!{tool} auth git-credential"),
            "-c",
            "http.followRedirects=false",
            "push",
            "--no-follow-tags",
            "--recurse-submodules=no",
            "--",
            &url,
            &format!("{commit}:refs/heads/{branch}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    ensure!(
        pushed.is_ok_and(|s| s.success()),
        "Committed locally. Push failed. Check {branch} and your login."
    );
    let opened = if app == "gh" {
        cli(&[
            "pr",
            "create",
            "--repo",
            slug,
            "--head",
            branch,
            &format!("--title={title}"),
            &format!("--body={body}"),
        ])
    } else {
        cli(&[
            "mr",
            "create",
            "--repo",
            slug,
            "--source-branch",
            branch,
            &format!("--title={title}"),
            &format!("--description={body}"),
            "--yes",
        ])
    };
    ensure!(
        opened,
        "Pushed {branch}. Create the review request manually."
    );
    Ok(json!({"message":format!("Published {branch} and opened a review request.")}))
}

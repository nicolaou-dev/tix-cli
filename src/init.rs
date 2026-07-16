use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};

use crate::git::{GitError, run_git};

const TIX_MD_TEMPLATE: &str = include_str!("../templates/tix.md");

// Seeded read aliases, stored with a leading `!` so alias dispatch runs them as
// shell (see alias.rs). They run from the project root, so paths are relative to
// `.tix/`. `ls` derives status/priority from the marker filenames (`s=w`, `p=z`)
// via globs and reads the title with `read` — no per-ticket subprocesses.
const ALIAS_LS: &str = r#"!for d in .tix/*/; do id=${d#.tix/}; id=${id%/}; set -- "$d"s=*; st=${1##*/}; set -- "$d"p=*; pr=${1##*/}; IFS= read -r t < "$d/title.md"; printf '%s | %s | %s | %s\n' "$id" "$st" "$pr" "$t"; done"#;
const ALIAS_SHOW: &str = r#"!id=$1; d=".tix/$id"; IFS= read -r title < "$d/title.md"; set -- "$d"/s=*; s=${1##*/s=}; set -- "$d"/p=*; p=${1##*/p=}; case $s in b) st=backlog;; t) st=todo;; w) st=doing;; d) st=done;; *) st=$s;; esac; printf 'ID: %s\nTitle: %s\nStatus: %s\nPriority: %s\nBody:\n' "$id" "$title" "$st" "$p"; cat "$d/body.md""#;
const ALIAS_LOG: &str = "!git -C .tix log";

#[derive(Debug, thiserror::Error)]
pub enum InitError {
    #[error("file system error: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Git(#[from] GitError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitOutcome {
    Initialized,
    Reinitialized,
}

/// Removes a freshly-created `.tix` if init fails partway, so a retry starts
/// clean instead of finding a half-built workspace. Call `defuse` once setup
/// succeeds. Mirrors the library's `errdefer if (!git_exists) deleteTree(".tix")`.
struct WorkspaceGuard {
    armed: bool,
}

impl WorkspaceGuard {
    fn defuse(&mut self) {
        self.armed = false;
    }
}

impl Drop for WorkspaceGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_dir_all(".tix");
        }
    }
}

pub fn init(name: String, email: String) -> Result<InitOutcome, InitError> {
    let already_exists = match std::fs::create_dir(".tix") {
        Ok(()) => false,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => true,
        Err(e) => return Err(e.into()),
    };

    // Only clean up .tix if we created it in this call; disarmed on success.
    let mut guard = WorkspaceGuard {
        armed: !already_exists,
    };

    run_git(&["init"])?;
    run_git(&["config", "user.name", &name])?;
    run_git(&["config", "user.email", &email])?;

    let tix_ignored = fs::read_to_string(".gitignore")
        .map(|c| c.lines().any(|l| l.trim() == ".tix"))
        .unwrap_or(false);

    if !tix_ignored {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(".gitignore")?;

        writeln!(file, "\n.tix")?;
    }

    let tix_md = std::path::Path::new("tix.md");
    if !tix_md.exists() {
        std::fs::write(tix_md, TIX_MD_TEMPLATE)?;
    }

    if !already_exists {
        run_git(&["config", "tix.alias.ls", ALIAS_LS])?;
        run_git(&["config", "tix.alias.show", ALIAS_SHOW])?;
        run_git(&["config", "tix.alias.log", ALIAS_LOG])?;
    }

    let outcome = if already_exists {
        InitOutcome::Reinitialized
    } else {
        InitOutcome::Initialized
    };

    guard.defuse();
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use crate::git;
    use crate::init::{InitOutcome, init};
    use sealed_test::prelude::*;

    fn run_init() -> InitOutcome {
        init("Ada Lovelace".to_string(), "ada@example.com".to_string())
            .expect("init should succeed")
    }

    #[sealed_test]
    fn init_creates_new_workspace() {
        let outcome = run_init();
        assert_eq!(outcome, InitOutcome::Initialized);

        assert!(
            std::path::Path::new(".tix/.git").exists(),
            ".tix/.git should exist"
        );
        assert!(
            std::path::Path::new("tix.md").exists(),
            "tix.md should exist"
        );

        let gitignore = std::fs::read_to_string(".gitignore").expect(".gitignore should exist");
        assert!(
            gitignore.lines().any(|l| l.trim() == ".tix"),
            ".gitignore should ignore .tix"
        );

        assert_eq!(
            git::run_git(&["config", "user.name"]).unwrap().trim(),
            "Ada Lovelace"
        );
        assert_eq!(
            git::run_git(&["config", "user.email"]).unwrap().trim(),
            "ada@example.com"
        );
    }

    #[sealed_test]
    fn init_seeds_read_aliases() {
        run_init();

        let ls = git::run_git(&["config", "tix.alias.ls"]).unwrap();
        assert!(ls.starts_with("!for d in .tix/*/"), "ls: {ls}");
        assert!(git::run_git(&["config", "tix.alias.show"]).is_ok());
        assert_eq!(
            git::run_git(&["config", "tix.alias.log"]).unwrap().trim(),
            "!git -C .tix log"
        );
    }

    #[sealed_test]
    fn seeded_ls_alias_lists_a_ticket() {
        run_init();

        // Lay down a ticket by hand: a ULID dir with the four marker/content files.
        let id = "01KXKHGJZE5P6JCQF8W7AT0CQY";
        std::fs::create_dir(format!(".tix/{id}")).unwrap();
        std::fs::write(format!(".tix/{id}/title.md"), "Do the thing").unwrap();
        std::fs::write(format!(".tix/{id}/body.md"), "").unwrap();
        std::fs::write(format!(".tix/{id}/s=w"), "").unwrap();
        std::fs::write(format!(".tix/{id}/p=z"), "").unwrap();

        let body = git::run_git(&["config", "tix.alias.ls"])
            .unwrap()
            .trim_end()
            .strip_prefix('!')
            .unwrap()
            .to_string();

        let out = std::process::Command::new("sh")
            .arg("-c")
            .arg(&body)
            .arg("tix")
            .output()
            .expect("ls alias should run");

        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            stdout.trim(),
            format!("{id} | s=w | p=z | Do the thing")
        );
    }

    #[sealed_test]
    fn init_again_reinitializes() {
        run_init();

        let outcome = init("Ada Lovelace".to_string(), "ada@example.com".to_string())
            .expect("reinit should succeed");
        assert_eq!(outcome, InitOutcome::Reinitialized);
    }

    #[sealed_test]
    fn init_appends_to_existing_gitignore() {
        std::fs::write(".gitignore", "node_modules\ndist\n").unwrap();

        run_init();

        let gitignore = std::fs::read_to_string(".gitignore").unwrap();
        assert!(gitignore.contains("node_modules"));
        assert!(gitignore.contains("dist"));
        assert!(gitignore.lines().any(|l| l.trim() == ".tix"));
    }

    #[sealed_test]
    fn init_gitignore_is_idempotent() {
        run_init();
        init("Ada Lovelace".to_string(), "ada@example.com".to_string())
            .expect("reinit should succeed");

        let gitignore = std::fs::read_to_string(".gitignore").unwrap();
        let count = gitignore.lines().filter(|l| l.trim() == ".tix").count();
        assert_eq!(count, 1, ".tix should appear exactly once");
    }

    #[sealed_test]
    fn init_does_not_glue_tix_onto_last_line() {
        // Existing .gitignore with NO trailing newline.
        std::fs::write(".gitignore", "node_modules").unwrap();

        run_init();

        let gitignore = std::fs::read_to_string(".gitignore").unwrap();
        assert!(
            gitignore.lines().any(|l| l.trim() == ".tix"),
            ".tix should be on its own line"
        );
        assert!(
            !gitignore.contains("node_modules.tix"),
            "must not glue .tix onto the previous entry"
        );
    }

    #[sealed_test]
    fn init_removes_tix_when_fresh_init_fails() {
        // A directory at .gitignore makes the gitignore write fail mid-init.
        std::fs::create_dir(".gitignore").unwrap();

        let result = init("Ada Lovelace".to_string(), "ada@example.com".to_string());
        assert!(result.is_err(), "init should fail");
        assert!(
            !std::path::Path::new(".tix").exists(),
            ".tix should be cleaned up after a fresh-init failure"
        );
    }

    #[sealed_test]
    fn init_keeps_tix_when_reinit_fails() {
        run_init();
        std::fs::create_dir(".tix/ticket").unwrap();

        // Force the next init to fail at the .gitignore step.
        std::fs::remove_file(".gitignore").unwrap();
        std::fs::create_dir(".gitignore").unwrap();

        let result = init("Ada Lovelace".to_string(), "ada@example.com".to_string());
        assert!(result.is_err(), "reinit should fail");
        assert!(
            std::path::Path::new(".tix").exists(),
            ".tix must be preserved on reinit failure"
        );
        assert!(
            std::path::Path::new(".tix/ticket").exists(),
            "existing ticket must be preserved"
        );
    }
}

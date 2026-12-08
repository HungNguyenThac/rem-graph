//! Acceptance tests for `document_admission` and project-relative Markdown path
//! normalization (AD-1).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

use rem_graph_extract::{AdmissionError, ExtractOptions, document_admission};

fn sandbox(tag: &str) -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "cg_document_admission_{tag}_{}_{nanos}_{n}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create sandbox");
    dir
}

fn touch(root: &Path, relative: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "# Heading\n\nBody.\n").unwrap();
}

#[cfg(unix)]
fn symlink_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn symlink_dir(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(target, link)
}

#[cfg(unix)]
fn symlink_file(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn symlink_file(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(target, link)
}

#[test]
fn document_admission_admits_markdown_and_ignores_code_index_excludes() {
    let root = sandbox("admits");
    fs::create_dir_all(root.join(".git/info")).unwrap();
    fs::write(root.join(".gitignore"), "ignored/\n*.secret.md\n").unwrap();
    fs::write(root.join(".git/info/exclude"), "local-only/\n").unwrap();

    for file in [
        "docs/a.md",
        "docs/UPPER.MD",
        "docs/page.mdx",
        "docs/Page.MdX",
        "docs/guide.markdown",
        "docs/GUIDE.MARKDOWN",
        ".planning/x/PLAN.md",
        "ignored/hidden.md",
        "docs/notes.secret.md",
        "local-only/scratch.md",
        ".rem-graph-sources/notes.md",
        "src/main/java/com/build/README.md",
    ] {
        touch(&root, file);
    }

    let options = ExtractOptions {
        exclude: vec![".planning/".to_string(), "docs/".to_string()],
        ignore_paths: vec![".planning".to_string()],
        ..ExtractOptions::default()
    };

    for expected in [
        "docs/a.md",
        "docs/UPPER.MD",
        "docs/page.mdx",
        "docs/Page.MdX",
        "docs/guide.markdown",
        "docs/GUIDE.MARKDOWN",
        ".planning/x/PLAN.md",
        "ignored/hidden.md",
        "docs/notes.secret.md",
        "local-only/scratch.md",
        ".rem-graph-sources/notes.md",
        "src/main/java/com/build/README.md",
    ] {
        assert_eq!(
            document_admission(&root, &options, expected),
            Ok(expected.to_string()),
            "expected {expected} to be admitted"
        );
    }

    // Absolute path matching `root` spelling and canonical `root` spelling
    // (on macOS `temp_dir()` goes through `/var` -> `/private/var`).
    let abs_as_root = root.join("docs/a.md");
    assert_eq!(
        document_admission(&root, &options, abs_as_root.to_str().unwrap()),
        Ok("docs/a.md".to_string())
    );
    let canonical_root = root.canonicalize().expect("canonicalize root");
    let abs_canonical = canonical_root.join("docs/a.md");
    assert_eq!(
        document_admission(&root, &options, abs_canonical.to_str().unwrap()),
        Ok("docs/a.md".to_string())
    );

    fs::remove_dir_all(&root).ok();
}

#[test]
fn document_admission_admits_absolute_paths_with_symlink_root_ancestor() {
    let base = sandbox("parent_symlink");
    let real_parent = base.join("real_parent");
    let real_project = real_parent.join("proj");
    touch(&real_project, "docs/a.md");

    let link_parent = base.join("link_parent");
    match symlink_dir(&real_parent, &link_parent) {
        Ok(()) => {
            let symlinked_root = link_parent.join("proj");
            let canonical_root = symlinked_root.canonicalize().expect("canonicalize root");
            let options = ExtractOptions::default();

            let via_symlinked_root = symlinked_root.join("docs/a.md");
            assert_eq!(
                document_admission(
                    &symlinked_root,
                    &options,
                    via_symlinked_root.to_str().unwrap()
                ),
                Ok("docs/a.md".to_string())
            );

            let via_canonical_root = canonical_root.join("docs/a.md");
            assert_eq!(
                document_admission(
                    &symlinked_root,
                    &options,
                    via_canonical_root.to_str().unwrap()
                ),
                Ok("docs/a.md".to_string())
            );
        }
        Err(error) if std::env::var_os("CI").is_some() => {
            panic!("CI must be able to create symlinks: {error}")
        }
        Err(_) => {}
    }

    fs::remove_dir_all(&base).ok();
}

#[test]
fn document_admission_rejects_lexical_escapes_and_outside_root_paths() {
    let root = sandbox("lexical");
    let outside = sandbox("lexical_outside");
    let sibling = root.with_file_name(format!(
        "{}_other",
        root.file_name().unwrap().to_str().unwrap()
    ));
    touch(&root, "docs/a.md");
    touch(&outside, "secret.md");
    touch(&sibling, "a.md");

    let options = ExtractOptions::default();

    for invalid in [
        "",
        ".",
        "..",
        "./docs/a.md",
        "docs/./a.md",
        "../secret.md",
        "docs/../docs/a.md",
        "docs/a.md/",
        "docs/a\0.md",
    ] {
        assert_eq!(
            document_admission(&root, &options, invalid),
            Err(AdmissionError::InvalidPath),
            "expected InvalidPath for {invalid:?}"
        );
    }

    let abs_with_dot = format!("{}/./docs/a.md", root.display());
    assert_eq!(
        document_admission(&root, &options, &abs_with_dot),
        Err(AdmissionError::InvalidPath)
    );
    let abs_with_dotdot = format!("{}/docs/../docs/a.md", root.display());
    assert_eq!(
        document_admission(&root, &options, &abs_with_dotdot),
        Err(AdmissionError::InvalidPath)
    );

    let outside_file = outside.join("secret.md");
    assert_eq!(
        document_admission(&root, &options, outside_file.to_str().unwrap()),
        Err(AdmissionError::OutsideRoot)
    );
    // Sibling path that shares the same string prefix must not bypass `strip_prefix`.
    let sibling_file = sibling.join("a.md");
    assert_eq!(
        document_admission(&root, &options, sibling_file.to_str().unwrap()),
        Err(AdmissionError::OutsideRoot)
    );

    fs::remove_dir_all(&root).ok();
    fs::remove_dir_all(&outside).ok();
    fs::remove_dir_all(&sibling).ok();
}

#[test]
fn document_admission_rejects_symlinks_at_any_component() {
    let root = sandbox("symlinks");
    let outside = sandbox("symlinks_outside");
    touch(&root, "docs/real.md");
    touch(&outside, "external.md");

    let options = ExtractOptions::default();

    let dir_in = symlink_dir(&root.join("docs"), &root.join("linked_in"));
    let dir_out = symlink_dir(&outside, &root.join("linked_out"));
    let file_in = symlink_file(&root.join("docs/real.md"), &root.join("docs/link_in.md"));
    let file_out = symlink_file(&outside.join("external.md"), &root.join("docs/link_out.md"));
    let broken = symlink_file(
        &root.join("docs/does_not_exist.md"),
        &root.join("docs/broken.md"),
    );

    match (dir_in, dir_out, file_in, file_out, broken) {
        (Ok(()), Ok(()), Ok(()), Ok(()), Ok(())) => {
            assert_eq!(
                document_admission(&root, &options, "linked_in/real.md"),
                Err(AdmissionError::Symlink {
                    component: "linked_in".to_string()
                })
            );
            assert_eq!(
                document_admission(&root, &options, "linked_out/external.md"),
                Err(AdmissionError::Symlink {
                    component: "linked_out".to_string()
                })
            );
            assert_eq!(
                document_admission(&root, &options, "docs/link_in.md"),
                Err(AdmissionError::Symlink {
                    component: "docs/link_in.md".to_string()
                })
            );
            assert_eq!(
                document_admission(&root, &options, "docs/link_out.md"),
                Err(AdmissionError::Symlink {
                    component: "docs/link_out.md".to_string()
                })
            );
            assert_eq!(
                document_admission(&root, &options, "docs/broken.md"),
                Err(AdmissionError::Symlink {
                    component: "docs/broken.md".to_string()
                })
            );

            // Absolute paths through symlinks must also be rejected — `arg`
            // must NOT be canonicalized before component symlink checks.
            let abs_dir_in = root.join("linked_in/real.md");
            assert_eq!(
                document_admission(&root, &options, abs_dir_in.to_str().unwrap()),
                Err(AdmissionError::Symlink {
                    component: "linked_in".to_string()
                })
            );
            let abs_file_in = root.join("docs/link_in.md");
            assert_eq!(
                document_admission(&root, &options, abs_file_in.to_str().unwrap()),
                Err(AdmissionError::Symlink {
                    component: "docs/link_in.md".to_string()
                })
            );

            let canonical_root = root.canonicalize().expect("canonicalize root");
            let abs_canonical_dir_in = canonical_root.join("linked_in/real.md");
            assert_eq!(
                document_admission(&root, &options, abs_canonical_dir_in.to_str().unwrap()),
                Err(AdmissionError::Symlink {
                    component: "linked_in".to_string()
                })
            );
            let abs_canonical_file_in = canonical_root.join("docs/link_in.md");
            assert_eq!(
                document_admission(&root, &options, abs_canonical_file_in.to_str().unwrap()),
                Err(AdmissionError::Symlink {
                    component: "docs/link_in.md".to_string()
                })
            );
        }
        (a, b, c, d, e) => {
            if std::env::var_os("CI").is_some() {
                panic!("CI must be able to create symlinks: {a:?} {b:?} {c:?} {d:?} {e:?}");
            }
        }
    }

    fs::remove_dir_all(&root).ok();
    fs::remove_dir_all(&outside).ok();
}

#[test]
fn document_admission_rejects_pruned_dirs_non_files_non_markdown_and_missing() {
    let root = sandbox("rejections");
    for file in [
        ".git/x.md",
        ".rem-graph/x.md",
        "node_modules/p/README.md",
        "build/README.md",
        "docs/a.md",
        "src/app.ts",
        "docs/notes.txt",
        "README",
        "docs/README.md.bak",
    ] {
        touch(&root, file);
    }
    fs::create_dir_all(root.join("dir.md")).unwrap();

    let options = ExtractOptions::default();

    // Structural prunes
    assert_eq!(
        document_admission(&root, &options, ".git/x.md"),
        Err(AdmissionError::Pruned {
            component: ".git".to_string()
        })
    );
    assert_eq!(
        document_admission(&root, &options, ".rem-graph/x.md"),
        Err(AdmissionError::Pruned {
            component: ".rem-graph".to_string()
        })
    );
    assert_eq!(
        document_admission(&root, &options, "node_modules/p/README.md"),
        Err(AdmissionError::Pruned {
            component: "node_modules".to_string()
        })
    );
    assert_eq!(
        document_admission(&root, &options, "build/README.md"),
        Err(AdmissionError::Pruned {
            component: "build".to_string()
        })
    );

    // Directories (including a directory named `dir.md` and `root` itself)
    for dir in ["docs", "docs/", "dir.md", root.to_str().unwrap()] {
        assert_eq!(
            document_admission(&root, &options, dir),
            Err(AdmissionError::NotAFile),
            "expected NotAFile for directory {dir:?}"
        );
    }

    // Non-Markdown regular files
    for non_md in [
        "src/app.ts",
        "docs/notes.txt",
        "README",
        "docs/README.md.bak",
    ] {
        assert_eq!(
            document_admission(&root, &options, non_md),
            Err(AdmissionError::NotMarkdown),
            "expected NotMarkdown for {non_md:?}"
        );
    }

    // Missing files and paths traversing through a regular file
    for missing in ["docs/missing.md", "no_such_dir/a.md", "docs/a.md/child.md"] {
        assert_eq!(
            document_admission(&root, &options, missing),
            Err(AdmissionError::NotFound),
            "expected NotFound for {missing:?}"
        );
    }

    // Each rejection category produces a distinct, non-empty human-readable reason.
    let samples = [
        AdmissionError::InvalidPath,
        AdmissionError::OutsideRoot,
        AdmissionError::Symlink {
            component: "linked".to_string(),
        },
        AdmissionError::Pruned {
            component: ".git".to_string(),
        },
        AdmissionError::NotAFile,
        AdmissionError::NotMarkdown,
        AdmissionError::NotFound,
        AdmissionError::MetadataError {
            component: "docs".to_string(),
        },
    ];
    let messages: Vec<String> = samples.iter().map(ToString::to_string).collect();
    for (i, message) in messages.iter().enumerate() {
        assert!(!message.is_empty());
        for (j, other) in messages.iter().enumerate() {
            if i != j {
                assert_ne!(message, other, "error messages should distinguish reasons");
            }
        }
    }

    fs::remove_dir_all(&root).ok();
}

//! Shared hook installer for Claude Code, Antigravity, and Codex.
//!
//! Installs three project-local hooks:
//! 1. `search-method-guard` (redirects structural search / large dumps to rem-graph)
//! 2. `large-read-guard` (bounds oversized file reads & prints markdown outlines)
//! 3. `ponytail` (self-contained coding-discipline hook with global-install dedupe)

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::shared::{read_json_file, write_json_file};
use super::types::{FileAction, FileWrite, InstallContext};

const CORE_HOOK_FILES: &[(&str, &str)] = &[
    (
        "project.mjs",
        include_str!("../../../../editors/claude-read-guard/hooks/project.mjs"),
    ),
    (
        "shell-parse.mjs",
        include_str!("../../../../editors/claude-read-guard/hooks/shell-parse.mjs"),
    ),
    (
        "read.mjs",
        include_str!("../../../../editors/claude-read-guard/hooks/read.mjs"),
    ),
    (
        "search-method-guard.mjs",
        include_str!("../../../../editors/claude-read-guard/hooks/search-method-guard.mjs"),
    ),
    (
        "ponytail.mjs",
        include_str!("../../../../editors/claude-read-guard/hooks/ponytail.mjs"),
    ),
];

const ANTIGRAVITY_ADAPTER: (&str, &str) = (
    "antigravity-adapter.mjs",
    include_str!("../../../../editors/claude-read-guard/hooks/antigravity-adapter.mjs"),
);

const CURSOR_ADAPTER: (&str, &str) = (
    "cursor-adapter.mjs",
    include_str!("../../../../editors/claude-read-guard/hooks/cursor-adapter.mjs"),
);

const CLAUDE_HOOK_MARKER: &str = ".claude/hooks/rem-graph/";
const CODEX_HOOK_MARKER: &str = ".codex/hooks/rem-graph/";
const CURSOR_HOOK_MARKER: &str = ".cursor/hooks/rem-graph/";
const CURSOR_EVENTS: &[&str] = &["sessionStart", "beforeSubmitPrompt", "preToolUse"];
const AGY_HOOK_KEYS: &[&str] = &[
    "rem-graph-search-guard",
    "rem-graph-read-guard",
    "rem-graph-ponytail",
];

const CLAUDE_LIKE_EVENTS: &[&str] = &[
    "PreToolUse",
    "SessionStart",
    "UserPromptSubmit",
    "SubagentStart",
];

pub fn claude_hook_dir(ctx: &InstallContext) -> PathBuf {
    ctx.cwd.join(".claude/hooks/rem-graph")
}

pub fn codex_hook_dir(ctx: &InstallContext) -> PathBuf {
    ctx.cwd.join(".codex/hooks/rem-graph")
}

pub fn codex_hooks_json_path(ctx: &InstallContext) -> PathBuf {
    ctx.cwd.join(".codex/hooks.json")
}

pub fn antigravity_hook_dir(ctx: &InstallContext) -> PathBuf {
    ctx.cwd.join(".agents/hooks/rem-graph")
}

pub fn antigravity_hooks_json_path(ctx: &InstallContext) -> PathBuf {
    ctx.cwd.join(".agents/hooks.json")
}

pub fn cursor_hook_dir(ctx: &InstallContext) -> PathBuf {
    ctx.cwd.join(".cursor/hooks/rem-graph")
}

pub fn cursor_hooks_json_path(ctx: &InstallContext) -> PathBuf {
    ctx.cwd.join(".cursor/hooks.json")
}

fn write_hook_files(dir: &Path, files: &[(&str, &str)]) -> Vec<FileWrite> {
    let mut writes = Vec::with_capacity(files.len());
    for (name, contents) in files {
        let path = dir.join(name);
        let existed = path.exists();
        let action = if existed && fs::read_to_string(&path).ok().as_deref() == Some(*contents) {
            FileAction::Unchanged
        } else {
            let _ = fs::create_dir_all(dir);
            let _ = fs::write(&path, contents);
            if existed {
                FileAction::Updated
            } else {
                FileAction::Created
            }
        };
        writes.push(FileWrite { path, action });
    }
    writes
}

fn remove_hook_files(dir: &Path, files: &[(&str, &str)]) -> Vec<FileWrite> {
    let mut removed = Vec::new();
    for (name, _) in files {
        let path = dir.join(name);
        if path.exists() && fs::remove_file(&path).is_ok() {
            removed.push(FileWrite {
                path,
                action: FileAction::Removed,
            });
        }
    }
    let _ = fs::remove_dir(dir);
    removed
}

fn expected_claude_like_entries(
    cmd_prefix: &str,
    client: &str,
    include_subagent: bool,
) -> Vec<(&'static str, Vec<Value>)> {
    let mut events = vec![
        (
            "PreToolUse",
            vec![
                json!({
                    "matcher": "Read",
                    "hooks": [{
                        "type": "command",
                        "command": format!("node \"{cmd_prefix}/read.mjs\""),
                        "timeout": 5
                    }]
                }),
                json!({
                    "matcher": "Bash|Grep|mcp__rem-graph__rem_graph_explore|mcp__rem-graph__rem_graph_semantic",
                    "hooks": [{
                        "type": "command",
                        "command": format!("node \"{cmd_prefix}/search-method-guard.mjs\""),
                        "timeout": 10
                    }]
                }),
            ],
        ),
        (
            "SessionStart",
            vec![json!({
                "matcher": "startup|resume|clear|compact",
                "hooks": [{
                    "type": "command",
                    "command": format!("node \"{cmd_prefix}/ponytail.mjs\" --client={client} session-start"),
                    "timeout": 5
                }]
            })],
        ),
        (
            "UserPromptSubmit",
            vec![json!({
                "hooks": [{
                    "type": "command",
                    "command": format!("node \"{cmd_prefix}/ponytail.mjs\" --client={client} user-prompt-submit"),
                    "timeout": 5
                }]
            })],
        ),
    ];
    if include_subagent {
        events.push((
            "SubagentStart",
            vec![json!({
                "hooks": [{
                    "type": "command",
                    "command": format!("node \"{cmd_prefix}/ponytail.mjs\" --client={client} subagent-start"),
                    "timeout": 5
                }]
            })],
        ));
    }
    events
}

fn install_claude_like_hooks(
    settings_path: PathBuf,
    hook_dir: &Path,
    marker: &str,
    cmd_prefix: &str,
    client: &str,
    include_subagent: bool,
) -> Vec<FileWrite> {
    let mut files = write_hook_files(hook_dir, CORE_HOOK_FILES);
    let created = !settings_path.exists();
    let mut value = read_json_file(&settings_path);
    let before = value.clone();

    let hooks = value.entry("hooks").or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }
    let hooks_obj = hooks.as_object_mut().expect("hooks is object");

    for (event, expected_groups) in
        expected_claude_like_entries(cmd_prefix, client, include_subagent)
    {
        let groups = hooks_obj.entry(event).or_insert_with(|| json!([]));
        if !groups.is_array() {
            *groups = json!([]);
        }
        let arr = groups.as_array_mut().expect("event hooks is array");
        let existing_ours: Vec<&Value> = arr
            .iter()
            .filter(|g| g.to_string().contains(marker))
            .collect();
        let expected_refs: Vec<&Value> = expected_groups.iter().collect();
        if existing_ours == expected_refs {
            continue;
        }
        arr.retain(|g| !g.to_string().contains(marker));
        arr.extend(expected_groups);
    }

    let action = if !created && value == before {
        FileAction::Unchanged
    } else {
        let _ = write_json_file(&settings_path, &value);
        if created {
            FileAction::Created
        } else {
            FileAction::Updated
        }
    };
    files.push(FileWrite {
        path: settings_path,
        action,
    });
    files
}

fn uninstall_claude_like_hooks(
    settings_path: PathBuf,
    hook_dir: &Path,
    marker: &str,
    delete_if_empty: bool,
) -> Vec<FileWrite> {
    let mut files = Vec::new();
    if settings_path.exists() {
        let mut value = read_json_file(&settings_path);
        let mut changed = false;
        if let Some(hooks_obj) = value.get_mut("hooks").and_then(Value::as_object_mut) {
            for event in CLAUDE_LIKE_EVENTS {
                if let Some(arr) = hooks_obj.get_mut(*event).and_then(Value::as_array_mut) {
                    let before = arr.len();
                    arr.retain(|g| !g.to_string().contains(marker));
                    if arr.len() != before {
                        changed = true;
                    }
                    if arr.is_empty() {
                        hooks_obj.remove(*event);
                    }
                }
            }
            if hooks_obj.is_empty() {
                value.remove("hooks");
            }
        }
        if changed {
            if delete_if_empty && value.is_empty() {
                let _ = fs::remove_file(&settings_path);
            } else {
                let _ = write_json_file(&settings_path, &value);
            }
            files.push(FileWrite {
                path: settings_path,
                action: FileAction::Removed,
            });
        }
    }
    files.extend(remove_hook_files(hook_dir, CORE_HOOK_FILES));
    files
}

pub fn install_claude_hooks(ctx: &InstallContext, settings_path: PathBuf) -> Vec<FileWrite> {
    install_claude_like_hooks(
        settings_path,
        &claude_hook_dir(ctx),
        CLAUDE_HOOK_MARKER,
        "$CLAUDE_PROJECT_DIR/.claude/hooks/rem-graph",
        "claude",
        true,
    )
}

pub fn uninstall_claude_hooks(ctx: &InstallContext, settings_path: PathBuf) -> Vec<FileWrite> {
    uninstall_claude_like_hooks(
        settings_path,
        &claude_hook_dir(ctx),
        CLAUDE_HOOK_MARKER,
        false,
    )
}

pub fn install_codex_hooks(ctx: &InstallContext) -> Vec<FileWrite> {
    install_claude_like_hooks(
        codex_hooks_json_path(ctx),
        &codex_hook_dir(ctx),
        CODEX_HOOK_MARKER,
        ".codex/hooks/rem-graph",
        "codex",
        false,
    )
}

pub fn uninstall_codex_hooks(ctx: &InstallContext) -> Vec<FileWrite> {
    uninstall_claude_like_hooks(
        codex_hooks_json_path(ctx),
        &codex_hook_dir(ctx),
        CODEX_HOOK_MARKER,
        true,
    )
}

fn antigravity_entries() -> Vec<(&'static str, Value)> {
    vec![
        (
            "rem-graph-search-guard",
            json!({
                "PreToolUse": [{
                    "matcher": "run_command|grep_search|.*rem_graph_explore|.*rem_graph_semantic",
                    "hooks": [{
                        "type": "command",
                        "command": "node ./hooks/rem-graph/antigravity-adapter.mjs search-method-guard",
                        "timeout": 10
                    }]
                }]
            }),
        ),
        (
            "rem-graph-read-guard",
            json!({
                "PreToolUse": [{
                    "matcher": "read_file|view_file",
                    "hooks": [{
                        "type": "command",
                        "command": "node ./hooks/rem-graph/antigravity-adapter.mjs large-read-guard",
                        "timeout": 5
                    }]
                }]
            }),
        ),
        (
            "rem-graph-ponytail",
            json!({
                "SessionStart": [{
                    "type": "command",
                    "command": "node ./hooks/rem-graph/ponytail.mjs --client=antigravity session-start",
                    "timeout": 5
                }],
                "PreInvocation": [{
                    "type": "command",
                    "command": "node ./hooks/rem-graph/ponytail.mjs --client=antigravity pre-invocation",
                    "timeout": 5
                }]
            }),
        ),
    ]
}

pub fn install_antigravity_hooks(ctx: &InstallContext) -> Vec<FileWrite> {
    let dir = antigravity_hook_dir(ctx);
    let mut all_scripts: Vec<(&str, &str)> = CORE_HOOK_FILES.to_vec();
    all_scripts.push(ANTIGRAVITY_ADAPTER);
    let mut files = write_hook_files(&dir, &all_scripts);

    let hooks_path = antigravity_hooks_json_path(ctx);
    let created = !hooks_path.exists();
    let mut value: Map<String, Value> = read_json_file(&hooks_path);
    let before = value.clone();

    for (key, entry) in antigravity_entries() {
        value.insert(key.to_string(), entry);
    }

    let action = if !created && value == before {
        FileAction::Unchanged
    } else {
        let _ = write_json_file(&hooks_path, &value);
        if created {
            FileAction::Created
        } else {
            FileAction::Updated
        }
    };
    files.push(FileWrite {
        path: hooks_path,
        action,
    });
    files
}

pub fn uninstall_antigravity_hooks(ctx: &InstallContext) -> Vec<FileWrite> {
    let mut files = Vec::new();
    let hooks_path = antigravity_hooks_json_path(ctx);
    if hooks_path.exists() {
        let mut value: Map<String, Value> = read_json_file(&hooks_path);
        let mut changed = false;
        for key in AGY_HOOK_KEYS {
            if value.remove(*key).is_some() {
                changed = true;
            }
        }
        if changed {
            if value.is_empty() {
                let _ = fs::remove_file(&hooks_path);
            } else {
                let _ = write_json_file(&hooks_path, &value);
            }
            files.push(FileWrite {
                path: hooks_path,
                action: FileAction::Removed,
            });
        }
    }

    let mut all_scripts: Vec<(&str, &str)> = CORE_HOOK_FILES.to_vec();
    all_scripts.push(ANTIGRAVITY_ADAPTER);
    files.extend(remove_hook_files(&antigravity_hook_dir(ctx), &all_scripts));
    files
}

fn cursor_entries() -> Vec<(&'static str, Vec<Value>)> {
    vec![
        (
            "sessionStart",
            vec![json!({
                "command": "node .cursor/hooks/rem-graph/ponytail.mjs --client=cursor session-start",
                "timeout": 5
            })],
        ),
        (
            "beforeSubmitPrompt",
            vec![json!({
                "command": "node .cursor/hooks/rem-graph/ponytail.mjs --client=cursor user-prompt-submit",
                "timeout": 5
            })],
        ),
        (
            "preToolUse",
            vec![
                json!({
                    "matcher": "Read",
                    "command": "node .cursor/hooks/rem-graph/cursor-adapter.mjs large-read-guard",
                    "timeout": 5
                }),
                json!({
                    "matcher": "Shell|Bash|Grep|MCP:.*rem_graph_explore|MCP:.*rem_graph_semantic|.*rem_graph_explore|.*rem_graph_semantic",
                    "command": "node .cursor/hooks/rem-graph/cursor-adapter.mjs search-method-guard",
                    "timeout": 10
                }),
            ],
        ),
    ]
}

pub fn install_cursor_hooks(ctx: &InstallContext) -> Vec<FileWrite> {
    let dir = cursor_hook_dir(ctx);
    let mut all_scripts: Vec<(&str, &str)> = CORE_HOOK_FILES.to_vec();
    all_scripts.push(CURSOR_ADAPTER);
    let mut files = write_hook_files(&dir, &all_scripts);

    let hooks_path = cursor_hooks_json_path(ctx);
    let created = !hooks_path.exists();
    let mut value: Map<String, Value> = read_json_file(&hooks_path);
    let before = value.clone();

    value.entry("version").or_insert_with(|| json!(1));
    let hooks = value.entry("hooks").or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }
    let hooks_obj = hooks.as_object_mut().expect("hooks is object");

    for (event, expected_entries) in cursor_entries() {
        let entries = hooks_obj.entry(event).or_insert_with(|| json!([]));
        if !entries.is_array() {
            *entries = json!([]);
        }
        let arr = entries.as_array_mut().expect("event hooks is array");
        let existing_ours: Vec<&Value> = arr
            .iter()
            .filter(|e| e.to_string().contains(CURSOR_HOOK_MARKER))
            .collect();
        let expected_refs: Vec<&Value> = expected_entries.iter().collect();
        if existing_ours == expected_refs {
            continue;
        }
        arr.retain(|e| !e.to_string().contains(CURSOR_HOOK_MARKER));
        arr.extend(expected_entries);
    }

    let action = if !created && value == before {
        FileAction::Unchanged
    } else {
        let _ = write_json_file(&hooks_path, &value);
        if created {
            FileAction::Created
        } else {
            FileAction::Updated
        }
    };
    files.push(FileWrite {
        path: hooks_path,
        action,
    });
    files
}

pub fn uninstall_cursor_hooks(ctx: &InstallContext) -> Vec<FileWrite> {
    let mut files = Vec::new();
    let hooks_path = cursor_hooks_json_path(ctx);
    if hooks_path.exists() {
        let mut value: Map<String, Value> = read_json_file(&hooks_path);
        let mut changed = false;
        if let Some(hooks_obj) = value.get_mut("hooks").and_then(Value::as_object_mut) {
            for event in CURSOR_EVENTS {
                if let Some(arr) = hooks_obj.get_mut(*event).and_then(Value::as_array_mut) {
                    let before = arr.len();
                    arr.retain(|e| !e.to_string().contains(CURSOR_HOOK_MARKER));
                    if arr.len() != before {
                        changed = true;
                    }
                    if arr.is_empty() {
                        hooks_obj.remove(*event);
                    }
                }
            }
            if hooks_obj.is_empty() {
                value.remove("hooks");
            }
        }
        if changed {
            let only_version =
                value.is_empty() || (value.len() == 1 && value.contains_key("version"));
            if only_version {
                let _ = fs::remove_file(&hooks_path);
            } else {
                let _ = write_json_file(&hooks_path, &value);
            }
            files.push(FileWrite {
                path: hooks_path,
                action: FileAction::Removed,
            });
        }
    }

    let mut all_scripts: Vec<(&str, &str)> = CORE_HOOK_FILES.to_vec();
    all_scripts.push(CURSOR_ADAPTER);
    files.extend(remove_hook_files(&cursor_hook_dir(ctx), &all_scripts));
    files
}

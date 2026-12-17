//! End-to-end tests for `rem-graph install` / `rem-graph uninstall`.
//!
//! Each test runs the built `rem-graph` binary as a subprocess with an isolated
//! `HOME` and working directory (temp dirs), then asserts the written config
//! files match the per-agent shapes the upstream targets produce — install →
//! re-install (no dup) → uninstall (removed, siblings kept).

#[path = "support/temp_root.rs"]
mod temp_root;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn bin() -> PathBuf {
    // CARGO_BIN_EXE_<name> points at the freshly built binary under test.
    PathBuf::from(env!("CARGO_BIN_EXE_rem-graph"))
}

struct Fixture {
    root: PathBuf,
    home: PathBuf,
    project: PathBuf,
}

impl Fixture {
    fn new(label: &str) -> Self {
        let root = temp_root::temp_root().join(format!(
            "rem-graph-installer-test-{label}-{}-{}",
            std::process::id(),
            now_nanos()
        ));
        let home = root.join("home");
        let project = root.join("project");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&project).unwrap();
        Self {
            root,
            home,
            project,
        }
    }

    fn run(&self, args: &[&str]) -> String {
        let output = Command::new(bin())
            .args(args)
            .current_dir(&self.project)
            .env("HOME", &self.home)
            // Pin the opencode/hermes env inputs so the test is hermetic and
            // never reads the developer's real ~/.config or $HERMES_HOME.
            .env("XDG_CONFIG_HOME", self.root.join("xdg"))
            .env("HERMES_HOME", self.root.join("hermes"))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CODEX_HOME")
            .env_remove("APPDATA")
            .output()
            .expect("run rem-graph");
        assert!(
            output.status.success(),
            "command {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn now_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn claude_local_install_idempotent_then_uninstall() {
    let fx = Fixture::new("claude");
    let mcp = fx.project.join(".mcp.json");
    let settings = fx.project.join(".claude/settings.json");
    let claude_md = fx.project.join(".claude/CLAUDE.md");

    // install writes the three files
    fx.run(&["install", "--target=claude", "--local", "--yes"]);
    let entry = &read_json(&mcp)["mcpServers"]["rem-graph"];
    assert_eq!(entry["command"], "rem-graph");
    assert_eq!(entry["args"], serde_json::json!(["serve", "--mcp"]));
    assert_eq!(entry["type"], "stdio");
    assert_eq!(entry["alwaysLoad"], true);
    assert!(settings.exists());
    let allow = read_json(&settings)["permissions"]["allow"].clone();
    assert!(
        allow
            .as_array()
            .unwrap()
            .contains(&Value::String("mcp__rem-graph__rem_graph_explore".into()))
    );
    assert!(
        fs::read_to_string(&claude_md)
            .unwrap()
            .contains("<!-- REM_GRAPH_START -->")
    );

    // a sibling MCP server the user owns must survive every operation
    let mut config = read_json(&mcp);
    config["mcpServers"]["other"] = serde_json::json!({ "command": "foo" });
    fs::write(&mcp, serde_json::to_string_pretty(&config).unwrap()).unwrap();

    // re-install: no duplication, sibling preserved
    fx.run(&["install", "--target=claude", "--local", "--yes"]);
    let servers = read_json(&mcp)["mcpServers"].clone();
    let keys: Vec<&str> = servers
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys.len(), 2, "exactly rem-graph + other, got {keys:?}");
    assert!(keys.contains(&"rem-graph") && keys.contains(&"other"));

    // uninstall: rem-graph entry gone, sibling kept, CLAUDE.md removed
    fx.run(&["uninstall", "--target=claude", "--local"]);
    let servers = read_json(&mcp)["mcpServers"].clone();
    assert!(servers.get("rem-graph").is_none());
    assert!(servers.get("other").is_some());
    assert!(
        !claude_md.exists(),
        "CLAUDE.md should be deleted when emptied"
    );
    let allow = read_json(&settings).get("permissions").cloned();
    assert!(allow.is_none(), "permissions key removed on uninstall");
}

#[test]
fn cursor_local_injects_path_arg() {
    let fx = Fixture::new("cursor");
    let mcp = fx.project.join(".cursor/mcp.json");
    fx.run(&["install", "--target=cursor", "--local", "--yes"]);
    let args = read_json(&mcp)["mcpServers"]["rem-graph"]["args"].clone();
    let args = args.as_array().unwrap();
    assert_eq!(args[0], "serve");
    assert_eq!(args[1], "--mcp");
    assert_eq!(args[2], "--path");
    let configured = std::path::Path::new(args[3].as_str().expect("project path argument"));
    assert!(configured.is_absolute());
    assert_eq!(
        configured.canonicalize().unwrap(),
        fx.project.canonicalize().unwrap()
    );

    fx.run(&["uninstall", "--target=cursor", "--local"]);
    assert!(read_json(&mcp)["mcpServers"].get("rem-graph").is_none());
}

#[test]
fn codex_project_writes_toml_idempotent_then_uninstall() {
    let fx = Fixture::new("codex");
    let toml = fx.project.join(".codex/config.toml");

    fx.run(&["install", "--target=codex", "--yes"]);
    let content = fs::read_to_string(&toml).unwrap();
    assert!(content.contains("[mcp_servers.rem-graph]"));
    assert!(content.contains("command = \"rem-graph\""));
    assert!(content.contains("args = [\"serve\", \"--mcp\"]"));

    // a sibling table must survive
    fs::write(
        &toml,
        format!("{content}\n[mcp_servers.other]\ncommand = \"foo\"\n"),
    )
    .unwrap();
    fx.run(&["install", "--target=codex", "--yes"]);
    let content = fs::read_to_string(&toml).unwrap();
    assert_eq!(
        content.matches("[mcp_servers.rem-graph]").count(),
        1,
        "no duplicate rem-graph table"
    );
    assert!(content.contains("[mcp_servers.other]"));

    fx.run(&["uninstall", "--target=codex"]);
    let content = fs::read_to_string(&toml).unwrap();
    assert!(!content.contains("[mcp_servers.rem-graph]"));
    assert!(content.contains("[mcp_servers.other]"));
}

#[test]
fn codex_round_trip_preserves_trailing_array_of_tables() {
    let fx = Fixture::new("codex-array-table");
    let toml = fx.project.join(".codex/config.toml");
    let trailing = "[[mcp_servers.other.env]]\nname = \"KEEP_ME\"\nvalue = \"critical\"\n";

    fx.run(&["install", "--target=codex", "--yes"]);
    let installed = fs::read_to_string(&toml).unwrap();
    assert!(installed.contains("[mcp_servers.rem-graph]"));

    fs::write(&toml, format!("{installed}\n{trailing}")).unwrap();
    let before_reinstall = fs::read_to_string(&toml).unwrap();

    fx.run(&["install", "--target=codex", "--yes"]);
    assert_eq!(
        fs::read_to_string(&toml).unwrap(),
        before_reinstall,
        "re-install must preserve the complete config byte-for-byte"
    );

    fx.run(&["uninstall", "--target=codex"]);
    let uninstalled = fs::read_to_string(&toml).unwrap();
    assert_eq!(uninstalled, trailing);
    assert!(!uninstalled.contains("[mcp_servers.rem-graph]"));
}

#[test]
fn codex_replaces_indented_table_then_uninstalls_it() {
    let fx = Fixture::new("codex-indented-table");
    let toml = fx.project.join(".codex/config.toml");
    let original = concat!(
        "# fixture — valid TOML\n",
        "[[user.tools]]\n",
        "name = \"keep\"\n",
        "\n",
        "  [mcp_servers.rem-graph]\n",
        "  command = \"old\"\n",
    );
    fs::create_dir_all(toml.parent().unwrap()).unwrap();
    fs::write(&toml, original).unwrap();
    toml::from_str::<toml::Value>(original).expect("fixture must be valid TOML");

    fx.run(&["install", "--target=codex", "--yes"]);
    let installed = fs::read_to_string(&toml).unwrap();
    toml::from_str::<toml::Value>(&installed)
        .expect("install must replace the indented table without duplicating it");
    assert_eq!(installed.matches("[mcp_servers.rem-graph]").count(), 1);
    assert!(
        installed
            .lines()
            .any(|line| line == "[mcp_servers.rem-graph]")
    );
    assert!(
        !installed
            .lines()
            .any(|line| line == "  [mcp_servers.rem-graph]")
    );
    assert!(installed.contains("name = \"keep\""));

    fx.run(&["uninstall", "--target=codex"]);
    let uninstalled = fs::read_to_string(&toml).unwrap();
    toml::from_str::<toml::Value>(&uninstalled).expect("uninstall result must be valid TOML");
    assert!(!uninstalled.contains("[mcp_servers.rem-graph]"));
    assert!(uninstalled.contains("name = \"keep\""));
}

#[test]
fn opencode_local_uses_native_v2_mcp_wrapper() {
    let fx = Fixture::new("opencode");
    let cfg = fx.project.join("opencode.jsonc");
    fx.run(&["install", "--target=opencode", "--local", "--yes"]);
    let json = read_json(&cfg);
    assert_eq!(json["$schema"], "https://opencode.ai/config.json");
    let entry = &json["mcp"]["servers"]["rem-graph"];
    assert_eq!(entry["type"], "local");
    assert_eq!(
        entry["command"],
        serde_json::json!(["rem-graph", "serve", "--mcp"])
    );
    assert_eq!(entry["disabled"], false);
    assert_eq!(entry["codemode"], false);
    assert!(json["mcp"].get("rem-graph").is_none());

    fx.run(&["install", "--target=opencode", "--local", "--yes"]);
    fx.run(&["uninstall", "--target=opencode", "--local"]);
    assert!(
        read_json(&cfg)
            .get("mcp")
            .is_none_or(|mcp| mcp.get("servers").is_none())
    );
}

#[test]
fn print_config_does_not_write() {
    let fx = Fixture::new("print");
    let out = fx.run(&["install", "--print-config", "codex"]);
    assert!(out.contains("[mcp_servers.rem-graph]"));
    assert!(!fx.home.join(".codex/config.toml").exists());
}

#[test]
fn codex_local_install_and_uninstall_are_project_scoped() {
    let fx = Fixture::new("codex-local");
    let out = fx.run(&["install", "--target=codex", "--local", "--yes"]);
    assert!(out.contains("trusted"));
    let local_toml = fx.project.join(".codex/config.toml");
    let local_agents = fx.project.join("AGENTS.md");
    let local_skill = fx.project.join(".agents/skills/rem-graph/SKILL.md");
    assert!(
        fs::read_to_string(&local_toml)
            .unwrap()
            .contains("[mcp_servers.rem-graph]")
    );
    assert!(
        fs::read_to_string(&local_agents)
            .unwrap()
            .contains("rem-graph explore")
    );
    assert!(
        !local_skill.exists(),
        "plain install must NOT write SKILL.md without --with-skill"
    );
    assert!(!fx.home.join(".codex/config.toml").exists());

    // Opt-in --with-skill installs SKILL.md locally, and uninstall removes it.
    fx.run(&[
        "install",
        "--target=codex",
        "--local",
        "--with-skill",
        "--yes",
    ]);
    assert!(local_skill.exists());

    fx.run(&["uninstall", "--target=codex", "--local", "--yes"]);
    assert!(!local_toml.exists());
    assert!(!local_skill.exists());
    assert!(!fx.home.join(".codex/config.toml").exists());
}

#[test]
fn antigravity_local_assets_and_skill_skip_messages_match_flags() {
    let fx = Fixture::new("antigravity-flags");
    let hooks_json = fx.project.join(".agents/hooks.json");
    let skill_md = fx.project.join(".agents/skills/rem-graph/SKILL.md");

    // Global-only MCP + --no-hooks without --with-skill reports the flag reason,
    // not "does not support --location=local".
    let skipped = fx.run(&["install", "--target=antigravity", "--no-hooks", "--yes"]);
    assert!(
        skipped.contains("MCP config is global-only (hooks disabled via --no-hooks; pass --with-skill for SKILL.md)"),
        "expected flag-specific global-only skip reason, got:\n{skipped}"
    );
    assert!(!skipped.contains("does not support --location=local"));
    assert!(!hooks_json.exists());
    assert!(!skill_md.exists());

    // Default install writes hooks only and advertises --with-skill.
    let hooks_only = fx.run(&["install", "--target=antigravity", "--yes"]);
    assert!(
        hooks_only.contains("installing project-local hooks (pass --with-skill for SKILL.md)."),
        "expected hooks-only local_assets notice, got:\n{hooks_only}"
    );
    assert!(hooks_json.is_file());
    assert!(!skill_md.exists());

    // --no-hooks --with-skill writes SKILL.md only and reports skills-only.
    let fx_skill = Fixture::new("antigravity-skill-only");
    let skill_only = fx_skill.run(&[
        "install",
        "--target=antigravity",
        "--no-hooks",
        "--with-skill",
        "--yes",
    ]);
    assert!(
        skill_only.contains("installing project-local skills."),
        "expected skills-only local_assets notice, got:\n{skill_only}"
    );
    assert!(!fx_skill.project.join(".agents/hooks.json").exists());
    assert!(
        fx_skill
            .project
            .join(".agents/skills/rem-graph/SKILL.md")
            .is_file()
    );

    // Explicit --with-skill on a skill-less target reports a clear skip notice.
    let zed_out = fx_skill.run(&["install", "--target=zed", "--with-skill", "--yes"]);
    assert!(
        zed_out.contains("Zed: skills skipped — not supported for --location=local."),
        "expected explicit skills-skipped notice for Zed, got:\n{zed_out}"
    );
}

fn user_prompt_groups(settings: &Value) -> Vec<Value> {
    settings["hooks"]["UserPromptSubmit"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn group_is_rem_graph(group: &Value) -> bool {
    group["hooks"]
        .as_array()
        .map(|hooks| {
            hooks.iter().any(|h| {
                h["command"]
                    .as_str()
                    .map(|c| c.contains("prompt-hook"))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

#[test]
fn claude_prompt_hook_is_opt_in_idempotent_then_uninstall() {
    let fx = Fixture::new("claude-hook");
    let settings = fx.project.join(".claude/settings.json");

    // Opt-out (default): a plain install must NOT write the front-load hook.
    fx.run(&["install", "--target=claude", "--local", "--yes"]);
    if settings.exists() {
        assert!(
            user_prompt_groups(&read_json(&settings))
                .iter()
                .all(|g| !group_is_rem_graph(g)),
            "front-load hook must NOT be written without --prompt-hook"
        );
    }

    // A user-owned hook the installer must never touch.
    let mut cfg = read_json(&settings);
    cfg["hooks"]["UserPromptSubmit"] = serde_json::json!([
        { "hooks": [{ "type": "command", "command": "my-own-hook" }] }
    ]);
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, serde_json::to_string_pretty(&cfg).unwrap()).unwrap();

    // Opt-in: --prompt-hook writes exactly one rem-graph UserPromptSubmit group.
    fx.run(&[
        "install",
        "--target=claude",
        "--local",
        "--yes",
        "--prompt-hook",
    ]);
    let groups = user_prompt_groups(&read_json(&settings));
    assert_eq!(
        groups.iter().filter(|g| group_is_rem_graph(g)).count(),
        1,
        "exactly one rem-graph front-load hook, got {groups:?}"
    );
    assert!(
        groups
            .iter()
            .any(|g| g["hooks"][0]["command"] == "my-own-hook"),
        "user's own hook must survive"
    );

    // Re-install with --prompt-hook: idempotent, still exactly one.
    fx.run(&[
        "install",
        "--target=claude",
        "--local",
        "--yes",
        "--prompt-hook",
    ]);
    let groups = user_prompt_groups(&read_json(&settings));
    assert_eq!(
        groups.iter().filter(|g| group_is_rem_graph(g)).count(),
        1,
        "re-install must not duplicate the hook"
    );

    // Uninstall: rem-graph hook gone, user's own hook kept.
    fx.run(&["uninstall", "--target=claude", "--local"]);
    let groups = user_prompt_groups(&read_json(&settings));
    assert!(
        groups.iter().all(|g| !group_is_rem_graph(g)),
        "rem-graph front-load hook removed on uninstall"
    );
    assert!(
        groups
            .iter()
            .any(|g| g["hooks"][0]["command"] == "my-own-hook"),
        "user's own hook preserved through uninstall"
    );
}

#[test]
fn unknown_target_fails() {
    let fx = Fixture::new("unknown");
    let output = Command::new(bin())
        .args(["install", "--target=nope", "--yes"])
        .current_dir(&fx.project)
        .env("HOME", &fx.home)
        .env("XDG_CONFIG_HOME", fx.root.join("xdg"))
        .env("HERMES_HOME", fx.root.join("hermes"))
        .env_remove("APPDATA")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Unknown --target"));
}

// ===================== Copilot targets (#23) =================================
//
// The three Copilot surfaces are additive registry entries, so the end-to-end
// contract is "the id resolves and writes the documented file with the documented
// wrapper key". Before this change all three failed with
// `Unknown target "vscode". Known: claude, cursor, …`.

#[test]
fn vscode_local_install_writes_servers_wrapper_then_uninstalls() {
    let fx = Fixture::new("vscode-local");
    let mcp = fx.project.join(".vscode/mcp.json");

    fx.run(&["install", "--target=vscode", "--local", "--yes"]);
    let config = read_json(&mcp);
    assert!(
        config.get("servers").is_some(),
        "VS Code uses the `servers` wrapper, got {config}"
    );
    assert!(
        config.get("mcpServers").is_none(),
        "must NOT write `mcpServers`: {config}"
    );
    let args = config["servers"]["rem-graph"]["args"].clone();
    let args = args.as_array().unwrap();
    assert!(
        args.contains(&Value::String("--path".into())),
        "the LOCAL entry pins a project path: {args:?}"
    );

    // A sibling server the user owns must survive.
    let mut edited = read_json(&mcp);
    edited["servers"]["other"] = serde_json::json!({ "command": "foo" });
    fs::write(&mcp, serde_json::to_string_pretty(&edited).unwrap()).unwrap();

    fx.run(&["uninstall", "--target=vscode", "--local"]);
    let after = read_json(&mcp);
    assert!(after["servers"].get("rem-graph").is_none());
    assert!(after["servers"].get("other").is_some());
}

/// Every `Code/User/mcp.json` written anywhere under `root`. The user-level base
/// is per-OS (`.config` / `AppData/Roaming` / `Library/Application Support`), and
/// the fixture pins HOME + XDG under `root`, so searching the fixture root keeps
/// the assertion OS-agnostic instead of hardcoding one platform's layout.
fn find_written(root: &Path, needle: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.ends_with(needle) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn all_three_copilot_ids_resolve_in_print_config() {
    let fx = Fixture::new("copilot-ids");
    for id in ["vscode", "copilot-cli", "jetbrains"] {
        let out = fx.run(&["install", "--print-config", id]);
        assert!(!out.contains("Unknown target"), "{id} must resolve: {out}");
        assert!(
            out.contains("rem-graph"),
            "{id} must print a rem-graph entry: {out}"
        );
    }
}

#[test]
fn global_location_is_rejected_and_writes_nothing() {
    // rem-graph runs beside the global CodeGraph: it must never write user-wide
    // agent configs, so `--global` / `--location global` is an error.
    let fx = Fixture::new("global-rejected");
    for args in [
        &["install", "--target=claude", "--global", "--yes"][..],
        &["install", "--target=codex", "--location", "global", "--yes"][..],
        &["uninstall", "--target=claude", "--global"][..],
        &["skill", "install", "--target=claude", "--global", "-y"][..],
    ] {
        let output = Command::new(bin())
            .args(args)
            .current_dir(&fx.project)
            .env("HOME", &fx.home)
            .env("XDG_CONFIG_HOME", fx.root.join("xdg"))
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?} must fail");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("never writes user-wide"),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert_eq!(fs::read_dir(&fx.home).unwrap().count(), 0, "HOME untouched");
    assert!(!fx.root.join("xdg").exists(), "XDG_CONFIG_HOME untouched");
    assert_eq!(
        fs::read_dir(&fx.project).unwrap().count(),
        0,
        "the project is untouched too"
    );
}

#[test]
fn install_defaults_to_the_project_and_leaves_home_alone() {
    let fx = Fixture::new("project-only");
    // The default location (no flag) is the current project, for every target.
    fx.run(&["install", "--target=all", "--yes"]);
    assert!(fx.project.join(".mcp.json").is_file());
    assert_eq!(
        fs::read_dir(&fx.home).unwrap().count(),
        0,
        "install must not create anything under HOME"
    );
    assert!(!fx.root.join("xdg").exists());
    assert!(
        find_written(
            &fx.root,
            &PathBuf::from("Code").join("User").join("mcp.json")
        )
        .is_empty(),
        "global-only targets (VS Code user, Copilot CLI, JetBrains) are skipped"
    );
    fx.run(&["uninstall", "--yes"]);
    assert_eq!(fs::read_dir(&fx.home).unwrap().count(), 0);
}

fn tree_snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path.strip_prefix(root).unwrap().display().to_string();
                out.push((rel, fs::read(&path).unwrap()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn an_existing_codegraph_registration_survives_install_and_uninstall() {
    // The machine uses the global CodeGraph in every other repo: its entries,
    // both user-wide (fake HOME) and in this project, must be left alone.
    let fx = Fixture::new("keeps-codegraph");
    let home_claude = fx.home.join(".claude.json");
    fs::write(
        &home_claude,
        r#"{"mcpServers":{"codegraph":{"command":"codegraph","args":["serve","--mcp"]}}}"#,
    )
    .unwrap();
    let home_before = tree_snapshot(&fx.home);

    let mcp = fx.project.join(".mcp.json");
    fs::write(
        &mcp,
        r#"{"mcpServers":{"codegraph":{"command":"codegraph","args":["serve","--mcp"]},"other":{"command":"foo"}}}"#,
    )
    .unwrap();
    let claude_md = fx.project.join(".claude/CLAUDE.md");
    fs::create_dir_all(claude_md.parent().unwrap()).unwrap();
    let theirs =
        "<!-- CODEGRAPH_START -->\n## CodeGraph\nuse codegraph_explore\n<!-- CODEGRAPH_END -->\n";
    fs::write(&claude_md, format!("user text\n\n{theirs}")).unwrap();

    fx.run(&["install", "--target=claude", "--yes"]);
    let servers = read_json(&mcp)["mcpServers"].clone();
    assert_eq!(servers["codegraph"]["command"], "codegraph", "{servers}");
    assert_eq!(servers["other"]["command"], "foo");
    assert_eq!(servers["rem-graph"]["command"], "rem-graph", "{servers}");
    let md = fs::read_to_string(&claude_md).unwrap();
    assert!(
        md.contains(theirs),
        "the CodeGraph marker block must stay:\n{md}"
    );
    assert!(md.contains("<!-- REM_GRAPH_START -->"), "{md}");
    assert_eq!(tree_snapshot(&fx.home), home_before, "install touched HOME");

    fx.run(&["uninstall", "--target=claude", "--yes"]);
    let servers = read_json(&mcp)["mcpServers"].clone();
    assert_eq!(servers["codegraph"]["command"], "codegraph", "{servers}");
    assert_eq!(servers["other"]["command"], "foo");
    assert!(servers.get("rem-graph").is_none(), "{servers}");
    let md = fs::read_to_string(&claude_md).unwrap();
    assert!(
        md.contains(theirs),
        "uninstall removed CodeGraph's block:\n{md}"
    );
    assert!(!md.contains("REM_GRAPH_START"), "{md}");
    assert!(md.contains("user text"));
    assert_eq!(
        tree_snapshot(&fx.home),
        home_before,
        "uninstall touched HOME"
    );
}

#[test]
fn install_warns_about_legacy_parallel_guard_hooks_without_removing_them() {
    let fx = Fixture::new("legacy-hook-warn");
    let claude_settings = fx.project.join(".claude/settings.json");
    let claude_local_settings = fx.project.join(".claude/settings.local.json");
    let agy_hooks = fx.project.join(".agents/hooks.json");
    fs::create_dir_all(claude_settings.parent().unwrap()).unwrap();
    fs::create_dir_all(agy_hooks.parent().unwrap()).unwrap();

    fs::write(
        &claude_settings,
        r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Read",
        "hooks": [{ "type": "command", "command": "node \"$CLAUDE_PROJECT_DIR\"/.claude/hooks/large-read-guard.mjs", "timeout": 5 }]
      },
      {
        "matcher": "Bash",
        "hooks": [{ "type": "command", "command": "node \"$CLAUDE_PROJECT_DIR\"/.claude/hooks/search-method-guard.mjs", "timeout": 10 }]
      }
    ]
  }
}"#,
    )
    .unwrap();
    fs::write(
        &claude_local_settings,
        r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Read",
        "hooks": [{ "type": "command", "command": "node \"$CLAUDE_PROJECT_DIR/.claude/hooks/rem-graph/read.mjs\"", "timeout": 5 }]
      }
    ]
  }
}"#,
    )
    .unwrap();
    fs::write(
        &agy_hooks,
        r#"{
  "large-read-guard": {
    "PreToolUse": [{ "matcher": "read_file", "hooks": [{ "type": "command", "command": "node ./hooks/guard-adapter.mjs large-read-guard", "timeout": 5 }] }]
  },
  "limit-test-runs": {
    "PreToolUse": [{ "matcher": "run_command", "hooks": [{ "type": "command", "command": "node ./hooks/guard-adapter.mjs limit-test-runs", "timeout": 10 }] }]
  }
}"#,
    )
    .unwrap();

    let out = fx.run(&["install", "--target=claude,antigravity", "--yes"]);
    assert!(
        out.contains("warning: legacy guard hook(s) (large-read-guard, search-method-guard)"),
        "expected Claude legacy hook warning:\n{out}"
    );
    assert!(
        out.contains("warning: legacy guard hook(s) (read.mjs) detected in")
            && out.contains("settings.local.json"),
        "expected Claude settings.local.json duplicate hook warning:\n{out}"
    );
    assert!(
        out.contains("warning: legacy guard hook(s) (large-read-guard)"),
        "expected Antigravity legacy hook warning:\n{out}"
    );
    assert!(
        !out.contains("limit-test-runs"),
        "unrelated user hook must not trigger a legacy warning:\n{out}"
    );

    // Fail-closed: legacy user entries must NOT be deleted by install.
    let claude_after = fs::read_to_string(&claude_settings).unwrap();
    assert!(claude_after.contains(".claude/hooks/large-read-guard.mjs"));
    assert!(claude_after.contains(".claude/hooks/search-method-guard.mjs"));
    let claude_local_after = fs::read_to_string(&claude_local_settings).unwrap();
    assert!(claude_local_after.contains(".claude/hooks/rem-graph/read.mjs"));
    let agy_after = read_json(&agy_hooks);
    assert!(agy_after.get("large-read-guard").is_some());
    assert!(agy_after.get("limit-test-runs").is_some());
    assert!(agy_after.get("rem-graph-read-guard").is_some());
}

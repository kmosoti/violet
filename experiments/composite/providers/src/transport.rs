use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::symlink;
use std::process::{Command, Stdio};

use crate::{Error, ProviderResult};

const MAX_TRACE: usize = 512 * 1024;
const DISABLED_FEATURES: &[&str] = &[
    "apps",
    "browser_use",
    "browser_use_external",
    "code_mode",
    "computer_use",
    "goals",
    "hooks",
    "image_generation",
    "incremental_tools",
    "memories",
    "multi_agent",
    "multi_agent_v2",
    "plugin_discovery_prefetch",
    "plugins",
    "shell_snapshot",
    "shell_tool",
    "sleep_tool",
    "standalone_web_search",
    "tool_suggest",
    "unbounded_connection_retries",
    "unified_exec",
    "view_image",
    "workspace_dependencies",
    "fast_mode",
    "ultrafast_mode",
];

pub struct Response {
    pub result: Value,
    pub id: String,
    pub usage: Value,
}

pub struct Prepared {
    _directory: tempfile::TempDir,
    command: Command,
}

impl Prepared {
    pub fn new(schema: &Value, model: &str, effort: &str) -> ProviderResult<Self> {
        let source = std::env::var_os("CODEX_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::home_dir().map(|path| path.join(".codex")))
            .ok_or(Error("auth_home_missing"))?;
        let root = tempfile::Builder::new()
            .prefix("violet-codex-")
            .tempdir_in("/tmp")
            .map_err(|_| Error("isolation_directory_failed"))?;
        let home = root.path().join("home");
        let codex_home = root.path().join("codex");
        let cwd = root.path().join("empty");
        for directory in [&home, &codex_home, &cwd] {
            std::fs::create_dir(directory).map_err(|_| Error("isolation_directory_failed"))?;
        }
        // The installed CLI reads its normal login through this link. The adapter never reads credentials.
        let auth = source.join("auth.json");
        if !auth.is_file() {
            return Err(Error("codex_login_unavailable"));
        }
        symlink(auth, codex_home.join("auth.json"))
            .map_err(|_| Error("codex_login_unavailable"))?;
        let schema_file = root.path().join("schema.json");
        std::fs::write(&schema_file, schema.to_string())
            .map_err(|_| Error("schema_write_failed"))?;
        let mut command = Command::new("timeout");
        command
            .env_clear()
            .env("PATH", std::env::var_os("PATH").ok_or(Error("path_missing"))?)
            .env("HOME", &home)
            .env("CODEX_HOME", &codex_home)
            .env("LANG", "C.UTF-8")
            .current_dir(&cwd)
            .args(["--kill-after=5s", "300s", "codex", "exec", "--ignore-user-config",
                   "--ignore-rules", "--ephemeral", "--json", "--strict-config",
                   "--skip-git-repo-check", "--color", "never", "--sandbox", "read-only", "-m", model])
            .args(["-c", &format!("model_reasoning_effort={effort:?}")])
            .args(["-c", "model_provider=\"openai\"", "-c", "approval_policy=\"never\"",
                   "-c", "web_search=\"disabled\"", "-c", "project_doc_max_bytes=0",
                   "-c", "developer_instructions=\"Respond directly in the requested JSON schema. Do not call any tool.\""])
            .arg("--output-schema")
            .arg(schema_file);
        for feature in DISABLED_FEATURES {
            command.args(["--disable", feature]);
        }
        command
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        Ok(Self {
            _directory: root,
            command,
        })
    }

    pub fn call(mut self, prompt: &str) -> ProviderResult<Response> {
        let mut child = self
            .command
            .spawn()
            .map_err(|_| Error("codex_launch_failed"))?;
        if child
            .stdin
            .take()
            .ok_or(Error("codex_input_failed"))?
            .write_all(prompt.as_bytes())
            .is_err()
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error("codex_input_failed"));
        }
        let stdout = child.stdout.take().ok_or(Error("codex_trace_missing"))?;
        let response = parse_trace(&mut BufReader::new(stdout));
        if response.is_err() {
            let _ = child.kill();
        }
        let status = child.wait().map_err(|_| Error("codex_wait_failed"))?;
        match (response, status.code()) {
            (Err(Error("codex_trace_incomplete")), Some(124)) => Err(Error("codex_timeout")),
            (Err(Error("codex_trace_incomplete")), Some(code)) if code != 0 => {
                Err(Error("codex_failed"))
            }
            (Ok(_), code) if code != Some(0) => Err(Error("codex_failed")),
            (response, _) => response,
        }
    }
}

fn parse_trace(stream: &mut impl BufRead) -> ProviderResult<Response> {
    let mut thread = None;
    let mut result = None;
    let mut usage = None;
    let mut turns = 0;
    let mut line = String::new();
    let mut bytes = 0;
    loop {
        line.clear();
        let count = stream
            .read_line(&mut line)
            .map_err(|_| Error("codex_trace_invalid"))?;
        if count == 0 {
            break;
        }
        bytes += count;
        if bytes > MAX_TRACE {
            return Err(Error("codex_trace_too_large"));
        }
        let event: Value = serde_json::from_str(&line).map_err(|_| Error("codex_trace_invalid"))?;
        match event["type"].as_str() {
            Some("thread.started") if thread.is_none() => {
                thread = Some(
                    event["thread_id"]
                        .as_str()
                        .ok_or(Error("codex_thread_id_missing"))?
                        .to_string(),
                );
            }
            Some("turn.started") if turns == 0 => turns += 1,
            Some("item.started" | "item.updated" | "item.completed") => {
                let item = &event["item"];
                match item["type"].as_str() {
                    Some("reasoning") => (),
                    Some("agent_message") if event["type"] != "item.completed" => (),
                    Some("agent_message") if result.is_none() => {
                        let text = item["text"]
                            .as_str()
                            .ok_or(Error("codex_message_missing"))?;
                        result = Some(
                            serde_json::from_str(text).map_err(|_| Error("result_invalid_json"))?,
                        );
                    }
                    _ => return Err(Error("codex_tool_or_extra_trace_item")),
                }
            }
            Some("turn.completed") if usage.is_none() => {
                let observed = &event["usage"];
                let count = |key: &str| observed[key].as_u64().ok_or(Error("codex_usage_missing"));
                let input = count("input_tokens")?;
                let output = count("output_tokens")?;
                usage = Some(json!({"input_tokens": input, "output_tokens": output,
                    "total_tokens": input.checked_add(output).ok_or(Error("codex_usage_invalid"))?,
                    "cached_tokens": count("cached_input_tokens")?,
                    "reasoning_tokens": observed["reasoning_output_tokens"].as_u64()}));
            }
            Some("error" | "turn.failed") => return Err(Error("codex_failed_or_retried")),
            _ => return Err(Error("codex_unexpected_trace_event")),
        }
    }
    if turns != 1 {
        return Err(Error("codex_trace_incomplete"));
    }
    Ok(Response {
        result: result.ok_or(Error("codex_trace_incomplete"))?,
        id: thread.ok_or(Error("codex_trace_incomplete"))?,
        usage: usage.ok_or(Error("codex_trace_incomplete"))?,
    })
}

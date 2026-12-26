#[cfg(any(unix, test))]
use std::collections::{HashMap, HashSet};
#[cfg(unix)]
use std::sync::{Arc, Mutex};
#[cfg(unix)]
use std::time::Duration;
use std::time::Instant;

use crate::state::SessionInfo;

const DEMO_ENV_VAR: &str = "OH_MY_OPENCODE_SLIM_COMPANION_SHELL_DEMO_SECS";
const COFFEE_SECS: u64 = 5 * 60;
const PIZZA_SECS: u64 = 15 * 60;
const OVERTIME_SECS: u64 = 30 * 60;
#[cfg(unix)]
const POLL_INTERVAL: Duration = Duration::from_millis(2000);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ShellStage {
    None,
    Active,
    Coffee,
    Pizza,
    Overtime,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ShellCommand {
    pub(super) label: String,
    pub(super) elapsed_secs: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ShellActivity {
    pub(super) commands: Vec<ShellCommand>,
    pub(super) max_elapsed_secs: u64,
}

impl ShellActivity {
    pub(super) fn is_running(&self) -> bool {
        !self.commands.is_empty()
    }

    pub(super) fn stage(&self) -> ShellStage {
        if !self.is_running() {
            ShellStage::None
        } else if self.max_elapsed_secs >= OVERTIME_SECS {
            ShellStage::Overtime
        } else if self.max_elapsed_secs >= PIZZA_SECS {
            ShellStage::Pizza
        } else if self.max_elapsed_secs >= COFFEE_SECS {
            ShellStage::Coffee
        } else {
            ShellStage::Active
        }
    }

    pub(super) fn format_elapsed(secs: u64) -> String {
        let hours = secs / 3600;
        let minutes = (secs % 3600) / 60;
        let seconds = secs % 60;
        if hours > 0 {
            format!("{hours}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes:02}:{seconds:02}")
        }
    }

    pub(super) fn hover_text(&self) -> Option<String> {
        if !self.is_running() {
            return None;
        }
        let header = match self.stage() {
            ShellStage::Overtime => "终端命令运行中（加班模式）",
            _ => "终端命令运行中",
        };
        let mut lines = Vec::with_capacity(self.commands.len() + 1);
        lines.push(header.to_string());
        for cmd in &self.commands {
            lines.push(format!(
                "• {} ({})",
                cmd.label,
                Self::format_elapsed(cmd.elapsed_secs)
            ));
        }
        Some(lines.join("\n"))
    }
}

enum WatcherBackend {
    #[cfg(unix)]
    Live {
        pids: Arc<Mutex<Vec<u32>>>,
        activity: Arc<Mutex<ShellActivity>>,
    },
    Demo {
        base_secs: u64,
        started: Instant,
    },
    #[cfg(not(unix))]
    Disabled,
}

pub(super) struct ShellWatcher {
    backend: WatcherBackend,
}

impl ShellWatcher {
    pub(super) fn start(on_change: impl Fn() + Send + 'static) -> Self {
        if let Some(base_secs) = std::env::var(DEMO_ENV_VAR)
            .ok()
            .and_then(|raw| raw.trim().parse::<u64>().ok())
        {
            crate::log::debug(format!("shell watch demo mode base_secs={base_secs}"));
            return Self {
                backend: WatcherBackend::Demo {
                    base_secs,
                    started: Instant::now(),
                },
            };
        }

        #[cfg(unix)]
        {
            let pids: Arc<Mutex<Vec<u32>>> = Arc::new(Mutex::new(Vec::new()));
            let activity: Arc<Mutex<ShellActivity>> =
                Arc::new(Mutex::new(ShellActivity::default()));
            let pids_bg = Arc::clone(&pids);
            let activity_bg = Arc::clone(&activity);
            std::thread::spawn(move || loop {
                let snapshot_pids = pids_bg
                    .lock()
                    .map(|guard| guard.clone())
                    .unwrap_or_default();
                let next = if snapshot_pids.is_empty() {
                    ShellActivity::default()
                } else {
                    poll_ps(&snapshot_pids)
                };
                let changed = if let Ok(mut guard) = activity_bg.lock() {
                    if *guard != next {
                        *guard = next;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if changed {
                    on_change();
                }
                std::thread::sleep(POLL_INTERVAL);
            });
            Self {
                backend: WatcherBackend::Live { pids, activity },
            }
        }

        #[cfg(not(unix))]
        {
            let _ = on_change;
            Self {
                backend: WatcherBackend::Disabled,
            }
        }
    }

    pub(super) fn update_session_pids(&self, sessions: &[SessionInfo]) {
        #[cfg(unix)]
        {
            let WatcherBackend::Live { pids, .. } = &self.backend else {
                return;
            };
            let mut next: Vec<u32> = sessions.iter().filter_map(|s| s.pid).collect();
            next.sort_unstable();
            next.dedup();
            if let Ok(mut guard) = pids.lock() {
                if *guard != next {
                    *guard = next;
                }
            }
        }
        #[cfg(not(unix))]
        {
            let _ = sessions;
        }
    }

    pub(super) fn snapshot(&self) -> ShellActivity {
        match &self.backend {
            #[cfg(unix)]
            WatcherBackend::Live { activity, .. } => activity
                .lock()
                .map(|guard| guard.clone())
                .unwrap_or_default(),
            WatcherBackend::Demo { base_secs, started } => {
                let elapsed = base_secs.saturating_add(started.elapsed().as_secs());
                ShellActivity {
                    commands: vec![ShellCommand {
                        label: "xcodebuild".to_string(),
                        elapsed_secs: elapsed,
                    }],
                    max_elapsed_secs: elapsed,
                }
            }
            #[cfg(not(unix))]
            WatcherBackend::Disabled => ShellActivity::default(),
        }
    }
}

#[cfg(unix)]
fn poll_ps(session_pids: &[u32]) -> ShellActivity {
    let Ok(output) = std::process::Command::new("ps")
        .args(["-axo", "pid=,ppid=,etime=,args="])
        .output()
    else {
        return ShellActivity::default();
    };
    if !output.status.success() {
        return ShellActivity::default();
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_ps_output(&stdout, session_pids)
}

#[cfg(any(unix, test))]
#[derive(Clone, Debug)]
struct ProcEntry {
    pid: u32,
    ppid: u32,
    elapsed_secs: u64,
    args: String,
}

#[cfg(any(unix, test))]
fn parse_etime(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (days, rest) = if let Some((d, r)) = trimmed.split_once('-') {
        (d.parse::<u64>().ok()?, r)
    } else {
        (0, trimmed)
    };
    let parts: Vec<&str> = rest.split(':').collect();
    let secs = match parts.as_slice() {
        [mm, ss] => mm.parse::<u64>().ok()? * 60 + ss.parse::<u64>().ok()?,
        [hh, mm, ss] => {
            hh.parse::<u64>().ok()? * 3600
                + mm.parse::<u64>().ok()? * 60
                + ss.parse::<u64>().ok()?
        }
        _ => return None,
    };
    Some(days * 86_400 + secs)
}

#[cfg(any(unix, test))]
fn exe_basename(token: &str) -> &str {
    token
        .trim_start_matches('-')
        .rsplit('/')
        .next()
        .unwrap_or(token)
}

#[cfg(any(unix, test))]
fn is_shell_exe(args: &str) -> bool {
    let Some(first) = args.split_whitespace().next() else {
        return false;
    };
    matches!(
        exe_basename(first),
        "sh" | "bash" | "zsh" | "fish" | "dash" | "ksh" | "nu" | "ash"
    )
}

#[cfg(any(unix, test))]
fn is_non_interactive_shell(args: &str) -> bool {
    if !is_shell_exe(args) {
        return false;
    }
    args.split_whitespace()
        .skip(1)
        .take(6)
        .any(|tok| tok == "-c" || tok == "-lc" || tok == "-ic" || tok == "-ec")
}

#[cfg(any(unix, test))]
fn is_opencode_pty(args: &str) -> bool {
    let Some(first) = args.split_whitespace().next() else {
        return false;
    };
    exe_basename(first) == "opencode-pty"
}

#[cfg(any(unix, test))]
fn extract_shell_command_label(args: &str) -> Option<String> {
    let tokens: Vec<&str> = args.split_whitespace().collect();
    let c_idx = tokens
        .iter()
        .skip(1)
        .take(6)
        .position(|&t| t == "-c" || t == "-lc" || t == "-ic" || t == "-ec")
        .map(|i| i + 1)?;
    let cmd_tokens = &tokens[c_idx + 1..];
    for &tok in cmd_tokens {
        let cleaned = tok.trim_matches(|c| matches!(c, '\'' | '"' | ';' | '(' | ')' | '{' | '}'));
        if cleaned.is_empty() {
            continue;
        }
        // Skip leading shell boilerplate like `set -e;`, `cd dir;`, `env FOO=bar`.
        if matches!(
            cleaned,
            "set" | "cd" | "export" | "env" | "exec" | "nohup" | "time" | "sudo"
        ) || cleaned.starts_with('-')
            || cleaned.contains('=')
        {
            continue;
        }
        // Handle `foo;bar` or paths like `/usr/bin/cargo`.
        let piece = cleaned.split(';').next().unwrap_or(cleaned);
        let base = exe_basename(piece);
        if !base.is_empty() && !matches!(base, "sh" | "bash" | "zsh") {
            return Some(base.chars().take(24).collect());
        }
    }
    // Second pass: if everything was skipped before a `;`, inspect after `;` inside tokens.
    let joined = cmd_tokens.join(" ");
    for segment in joined.split(&[';', '\n'][..]) {
        let seg = segment.trim();
        let Some(first) = seg.split_whitespace().next() else {
            continue;
        };
        let cleaned = first.trim_matches(|c| matches!(c, '\'' | '"'));
        if matches!(
            cleaned,
            "set" | "cd" | "export" | "env" | "if" | "for" | "while" | "true"
        ) || cleaned.contains('=')
        {
            continue;
        }
        let base = exe_basename(cleaned);
        if !base.is_empty() {
            return Some(base.chars().take(24).collect());
        }
    }
    None
}

#[cfg(any(unix, test))]
fn best_label_for_entry(
    entry: &ProcEntry,
    children_by_ppid: &HashMap<u32, Vec<&ProcEntry>>,
) -> String {
    if let Some(children) = children_by_ppid.get(&entry.pid) {
        if let Some(non_shell) = children
            .iter()
            .find(|c| !is_shell_exe(&c.args) && !c.args.contains("oh-my-opencode-slim-companion"))
        {
            if let Some(first) = non_shell.args.split_whitespace().next() {
                let base = exe_basename(first);
                if !base.is_empty() {
                    return base.chars().take(24).collect();
                }
            }
        }
    }
    if let Some(parsed) = extract_shell_command_label(&entry.args) {
        return parsed;
    }
    entry
        .args
        .split_whitespace()
        .next()
        .map(exe_basename)
        .filter(|s| !s.is_empty())
        .unwrap_or("shell")
        .chars()
        .take(24)
        .collect()
}

#[cfg(any(unix, test))]
fn parse_ps_output(stdout: &str, session_pids: &[u32]) -> ShellActivity {
    let mut entries: Vec<ProcEntry> = Vec::new();
    for line in stdout.lines() {
        let mut iter = line.split_whitespace();
        let (Some(pid_s), Some(ppid_s), Some(etime_s)) = (iter.next(), iter.next(), iter.next())
        else {
            continue;
        };
        let (Ok(pid), Ok(ppid), Some(elapsed_secs)) = (
            pid_s.parse::<u32>(),
            ppid_s.parse::<u32>(),
            parse_etime(etime_s),
        ) else {
            continue;
        };
        let Some(pos) = line.find(etime_s) else {
            continue;
        };
        let args = line[pos + etime_s.len()..].trim().to_string();
        if args.is_empty() {
            continue;
        }
        entries.push(ProcEntry {
            pid,
            ppid,
            elapsed_secs,
            args,
        });
    }

    let mut children_by_ppid: HashMap<u32, Vec<&ProcEntry>> = HashMap::new();
    for entry in &entries {
        children_by_ppid.entry(entry.ppid).or_default().push(entry);
    }

    let mut seen = HashSet::new();
    let mut commands = Vec::new();

    for &root_pid in session_pids {
        let Some(direct_children) = children_by_ppid.get(&root_pid) else {
            continue;
        };
        for child in direct_children {
            if child.args.contains("oh-my-opencode-slim-companion") {
                continue;
            }
            if is_opencode_pty(&child.args) {
                let Some(pty_children) = children_by_ppid.get(&child.pid) else {
                    continue;
                };
                for task in pty_children {
                    if task.args.contains("oh-my-opencode-slim-companion") {
                        continue;
                    }
                    let has_children = children_by_ppid
                        .get(&task.pid)
                        .is_some_and(|list| !list.is_empty());
                    let active = is_non_interactive_shell(&task.args)
                        || (is_shell_exe(&task.args) && has_children)
                        || !is_shell_exe(&task.args);
                    if active && seen.insert(task.pid) {
                        commands.push(ShellCommand {
                            label: best_label_for_entry(task, &children_by_ppid),
                            elapsed_secs: task.elapsed_secs,
                        });
                    }
                }
            } else if is_non_interactive_shell(&child.args) && seen.insert(child.pid) {
                commands.push(ShellCommand {
                    label: best_label_for_entry(child, &children_by_ppid),
                    elapsed_secs: child.elapsed_secs,
                });
            }
        }
    }

    commands.sort_by(|a, b| {
        b.elapsed_secs
            .cmp(&a.elapsed_secs)
            .then_with(|| a.label.cmp(&b.label))
    });
    let max_elapsed_secs = commands.iter().map(|c| c.elapsed_secs).max().unwrap_or(0);
    ShellActivity {
        commands,
        max_elapsed_secs,
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_etime, parse_ps_output, ShellActivity, ShellCommand, ShellStage};

    #[test]
    fn parse_etime_handles_mmss_hhmmss_and_days() {
        assert_eq!(parse_etime("00:05"), Some(5));
        assert_eq!(parse_etime("50:01"), Some(3001));
        assert_eq!(parse_etime("01:02:03"), Some(3723));
        assert_eq!(parse_etime("02-01:00:10"), Some(2 * 86_400 + 3610));
        assert_eq!(parse_etime(""), None);
        assert_eq!(parse_etime("bad"), None);
    }

    #[test]
    fn parse_ps_detects_opencode_pty_active_commands_and_ignores_idle_prompts() {
        let fixture = "\
72348     1 01-09:05:32 /opt/homebrew/bin/opencode serve --service
72438 72348 01-09:04:54 /Users/liwei/.cache/opencode/bin/opencode-pty daemon --name abc
56594 72348 01:20:00 node /some/mcp-server.js
56596 72348 01:20:00 uv tool run blender-mcp
65609 72438       50:01 /bin/zsh +o nomatch -c set -e; cd qin-ios-13; xcodebuild -scheme QinIOS test
65991 65609       49:16 /Applications/Xcode.app/Contents/Developer/usr/bin/xcodebuild -scheme QinIOS test
70001 72438       12:00 /bin/zsh -i
70010 72438       08:30 /bin/zsh -l
70011 70010       00:45 cargo test --locked
70020 72348       00:12 /bin/sh -c pytest -q tests/
70030 72348       00:05 /Users/liwei/.local/share/studio-row/bin/oh-my-opencode-slim-companion
";
        let activity = parse_ps_output(fixture, &[72348]);
        assert!(activity.is_running());
        assert_eq!(activity.stage(), ShellStage::Overtime);
        assert_eq!(activity.max_elapsed_secs, 3001);
        assert_eq!(
            activity.commands,
            vec![
                ShellCommand {
                    label: "xcodebuild".into(),
                    elapsed_secs: 3001,
                },
                ShellCommand {
                    label: "cargo".into(),
                    elapsed_secs: 510,
                },
                ShellCommand {
                    label: "pytest".into(),
                    elapsed_secs: 12,
                },
            ]
        );
        // Idle interactive shell (70001), MCP node/uv, and companion itself must be ignored.
        assert!(parse_ps_output(fixture, &[99999]).commands.is_empty());
    }

    #[test]
    fn shell_stage_thresholds_match_5m_15m_30m() {
        let at = |secs| {
            let commands = if secs == 0 {
                Vec::new()
            } else {
                vec![ShellCommand {
                    label: "cargo".into(),
                    elapsed_secs: secs,
                }]
            };
            ShellActivity {
                commands,
                max_elapsed_secs: secs,
            }
        };
        assert_eq!(at(0).stage(), ShellStage::None);
        assert_eq!(at(1).stage(), ShellStage::Active);
        assert_eq!(at(299).stage(), ShellStage::Active);
        assert_eq!(at(300).stage(), ShellStage::Coffee);
        assert_eq!(at(899).stage(), ShellStage::Coffee);
        assert_eq!(at(900).stage(), ShellStage::Pizza);
        assert_eq!(at(1799).stage(), ShellStage::Pizza);
        assert_eq!(at(1800).stage(), ShellStage::Overtime);
        assert_eq!(ShellActivity::format_elapsed(35), "00:35");
        assert_eq!(ShellActivity::format_elapsed(3725), "1:02:05");
    }
}

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use zellij_tile::prelude::*;

const DEFAULT_STATUSES: &str = "needs_you,done,failed";
const PANE_ID_CONTEXT_KEY: &str = "notification_pane_id";

#[derive(Default)]
struct State {
    command: Option<String>,
    allowed_statuses: HashSet<AttentionStatus>,
    allowed_sources: Option<Result<HashSet<AttentionSource>, String>>,
    pane_titles: HashMap<PaneId, String>,
    last_notified: HashMap<PaneId, (AttentionStatus, String, u64)>,
    recent_logs: Vec<String>,
}

register_plugin!(State);

impl ZellijPlugin for State {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        self.command = configuration
            .get("command")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let statuses_str = configuration
            .get("statuses")
            .map(|s| s.as_str())
            .unwrap_or(DEFAULT_STATUSES);

        self.allowed_statuses = statuses_str
            .split(',')
            .filter_map(|s| AttentionStatus::from_str(s.trim()))
            .collect();

        if self.allowed_statuses.is_empty() {
            self.allowed_statuses = DEFAULT_STATUSES
                .split(',')
                .filter_map(AttentionStatus::from_str)
                .collect();
        }

        self.allowed_sources = configuration.get("sources").map(|raw| parse_sources(raw));
        if let Some(Err(error)) = &self.allowed_sources {
            eprintln!("{error}");
        }

        request_permission(&[
            PermissionType::ReadApplicationState,
            PermissionType::RunCommands,
        ]);

        subscribe(&[
            EventType::PaneAttentionChanged,
            EventType::PaneUpdate,
            EventType::PaneClosed,
            EventType::PermissionRequestResult,
            EventType::RunCommandResult,
        ]);
    }

    fn update(&mut self, event: Event) -> bool {
        match event {
            Event::PaneUpdate(manifest) => {
                self.refresh_pane_titles(manifest);
                false
            }
            Event::PaneAttentionChanged(pane_id, attention) => {
                self.handle_attention(pane_id, attention);
                true
            }
            Event::PaneClosed(pane_id) => {
                self.pane_titles.remove(&pane_id);
                self.last_notified.remove(&pane_id);
                false
            }
            Event::RunCommandResult(exit_code, _, _, context) => {
                let Some(pane_id) = context.get(PANE_ID_CONTEXT_KEY) else {
                    return false;
                };
                let reason = match exit_code {
                    Some(0) => return false,
                    Some(code) => format!("exit code {code}"),
                    None => "no exit code".to_string(),
                };
                let entry = format!("[{pane_id}] notification command failed ({reason})");
                eprintln!("{entry}");
                self.push_log(entry);
                true
            }
            Event::PermissionRequestResult(status) => {
                self.push_log(format!("permission: {:?}", status));
                true
            }
            _ => false,
        }
    }

    fn render(&mut self, _rows: usize, _cols: usize) {
        println!("zellij-notify-hook");
        println!(
            "command: {}",
            self.command.as_deref().unwrap_or("<none (log only)>")
        );
        let statuses: Vec<&str> = self.allowed_statuses.iter().map(|s| s.as_str()).collect();
        println!("statuses: {}", statuses.join(","));
        if let Some(Err(error)) = &self.allowed_sources {
            println!("{error}");
        }
        println!("--- recent events ---");
        for line in self.recent_logs.iter().rev().take(10) {
            println!("{line}");
        }
    }
}

impl State {
    fn refresh_pane_titles(&mut self, manifest: PaneManifest) {
        self.pane_titles.clear();
        for panes in manifest.panes.values() {
            for pane in panes {
                let id = if pane.is_plugin {
                    PaneId::Plugin(pane.id)
                } else {
                    PaneId::Terminal(pane.id)
                };
                self.pane_titles.insert(id, pane.title.clone());
            }
        }
    }

    fn handle_attention(&mut self, pane_id: PaneId, attention: PaneAttention) {
        if attention.is_muted() || attention.seen {
            return;
        }

        let status = attention.effective_status();
        if !self.allowed_statuses.contains(&status) {
            return;
        }

        if let Some(sources) = &self.allowed_sources {
            match (sources, attention.source) {
                (Ok(allowed), Some(src)) if allowed.contains(&src) => {}
                _ => return,
            }
        }

        let dedup_key = (status, attention.text.clone(), attention.changed_ms);
        if self.last_notified.get(&pane_id) == Some(&dedup_key) {
            return;
        }
        self.last_notified.insert(pane_id, dedup_key);

        let pane_title = self
            .pane_titles
            .get(&pane_id)
            .cloned()
            .unwrap_or_else(|| format_pane_id(pane_id));
        let source_str = attention.source.map(|s| s.as_str()).unwrap_or("unknown");

        let title = format!("Zellij ({})", pane_title);
        let body = if attention.text.trim().is_empty() {
            format!("status: {}", status.as_str())
        } else {
            attention.text.trim().to_string()
        };

        self.push_log(format!(
            "[{}] {} ({}): {}",
            format_pane_id(pane_id),
            status.as_str(),
            source_str,
            body
        ));

        let Some(cmd) = &self.command else {
            return;
        };

        let mut envs = BTreeMap::new();
        envs.insert("ZELLIJ_NOTIFY_TITLE".to_string(), title);
        envs.insert("ZELLIJ_NOTIFY_BODY".to_string(), body);
        envs.insert(
            "ZELLIJ_NOTIFY_STATUS".to_string(),
            status.as_str().to_string(),
        );
        envs.insert("ZELLIJ_NOTIFY_SOURCE".to_string(), source_str.to_string());
        envs.insert("ZELLIJ_NOTIFY_PANE_ID".to_string(), format_pane_id(pane_id));
        envs.insert("ZELLIJ_NOTIFY_PANE_TITLE".to_string(), pane_title);

        let context = BTreeMap::from([(PANE_ID_CONTEXT_KEY.to_string(), format_pane_id(pane_id))]);
        run_command_with_env_variables_and_cwd(
            &["sh", "-c", cmd],
            envs,
            PathBuf::from("."),
            context,
        );
    }

    fn push_log(&mut self, entry: String) {
        self.recent_logs.push(entry);
        if self.recent_logs.len() > 50 {
            let excess = self.recent_logs.len() - 50;
            self.recent_logs.drain(0..excess);
        }
    }
}

fn parse_sources(raw: &str) -> Result<HashSet<AttentionSource>, String> {
    raw.split(',')
        .map(str::trim)
        .map(|value| {
            AttentionSource::from_str(value).ok_or_else(|| {
                format!("Invalid sources entry {value:?}. Notifications are disabled.")
            })
        })
        .collect()
}

fn format_pane_id(pane_id: PaneId) -> String {
    match pane_id {
        PaneId::Terminal(id) => format!("terminal_{id}"),
        PaneId::Plugin(id) => format!("plugin_{id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_accepts_whitespace_and_duplicate_values() {
        assert_eq!(
            parse_sources(" bell, notification ,bell").unwrap(),
            HashSet::from([AttentionSource::Bell, AttentionSource::Notification])
        );
    }

    #[test]
    fn sources_rejects_empty_or_unknown_entries() {
        for input in ["", "notificaton", "bell,notificaton", "bell,"] {
            assert!(parse_sources(input).is_err(), "accepted {input:?}");
        }
    }
}

use eframe::egui;

use super::{project_display_name, project_session_indices};
use crate::state::SessionInfo;

struct ScopeEntry {
    cwd: String,
    label: String,
}

fn scope_entries(sessions: &[SessionInfo]) -> Vec<ScopeEntry> {
    let mut entries: Vec<ScopeEntry> = project_session_indices(sessions)
        .into_iter()
        .map(|index| {
            let cwd = sessions[index].cwd.clone();
            let label = project_display_name(&cwd);
            ScopeEntry { cwd, label }
        })
        .collect();
    let labels: Vec<String> = entries.iter().map(|entry| entry.label.clone()).collect();
    for entry in &mut entries {
        if labels.iter().filter(|label| *label == &entry.label).count() > 1 {
            entry.label = entry.cwd.clone();
        }
    }
    entries
}

fn selected_scope_label(entries: &[ScopeEntry], office_project: Option<&str>) -> String {
    match office_project {
        None => "All projects".to_string(),
        Some(cwd) => entries
            .iter()
            .find(|entry| entry.cwd == cwd)
            .map(|entry| entry.label.clone())
            .unwrap_or_else(|| project_display_name(cwd)),
    }
}

pub(super) fn picker(
    ui: &mut egui::Ui,
    sessions: &[crate::state::SessionInfo],
    office_project: &mut Option<String>,
) {
    let entries = scope_entries(sessions);
    let selected = selected_scope_label(&entries, office_project.as_deref());
    ui.horizontal(|ui| {
        ui.label("Office view");
        let combo = egui::ComboBox::from_id_salt("companion-office-scope")
            .selected_text(selected)
            .width(ui.available_width())
            .truncate()
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(office_project.is_none(), "All projects")
                    .clicked()
                {
                    *office_project = None;
                }
                for entry in &entries {
                    let selected = office_project.as_deref() == Some(entry.cwd.as_str());
                    if ui
                        .selectable_label(selected, &entry.label)
                        .on_hover_text(&entry.cwd)
                        .clicked()
                    {
                        *office_project = Some(entry.cwd.clone());
                    }
                }
            });
        if let Some(cwd) = office_project.as_deref() {
            combo.response.on_hover_text(cwd);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{scope_entries, selected_scope_label};
    use crate::state::SessionInfo;

    fn session(id: &str, cwd: &str, status: &str, agents: &[&str]) -> SessionInfo {
        SessionInfo {
            session_id: id.to_string(),
            cwd: cwd.to_string(),
            active_agents: agents.iter().map(|agent| (*agent).to_string()).collect(),
            active_agent_details: Vec::new(),
            active_agent: None,
            status: status.to_string(),
            attention_seq: 0,
            pid: Some(1),
            config: None,
            preset: None,
        }
    }

    #[test]
    fn entries_include_idle_projects_dedupe_cwd_and_separate_duplicate_basenames() {
        let sessions = vec![
            session("busy", "/work/alpha", "busy", &["fixer"]),
            session("idle", "/work/alpha", "idle", &["intro"]),
            session("quiet", "/work/quiet", "idle", &["intro"]),
            session("one", "/one/app", "idle", &["intro"]),
            session("two", "/two/app", "busy", &["fixer"]),
        ];
        let entries = scope_entries(&sessions);
        assert_eq!(entries.len(), 4);
        let labels: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
        assert!(labels.contains(&"alpha"));
        assert!(labels.contains(&"quiet"));
        assert!(labels.contains(&"/one/app"));
        assert!(labels.contains(&"/two/app"));
        assert!(entries.iter().any(|entry| entry.cwd == "/work/quiet"));
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.cwd == "/work/alpha")
                .count(),
            1
        );
    }

    #[test]
    fn selected_label_is_global_for_none_and_matches_exact_cwd_for_projects() {
        let sessions = vec![
            session("one", "/one/app", "idle", &["intro"]),
            session("two", "/two/app", "busy", &["fixer"]),
        ];
        let entries = scope_entries(&sessions);
        assert_eq!(selected_scope_label(&entries, None), "All projects");
        assert_eq!(selected_scope_label(&entries, Some("/one/app")), "/one/app");
        assert_eq!(selected_scope_label(&entries, Some("/two/app")), "/two/app");
        assert_eq!(
            selected_scope_label(&entries, Some("/gone/project")),
            "project"
        );
    }
}

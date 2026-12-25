use std::collections::HashMap;

use crate::state::{CompanionAgentDetail, SessionInfo};

pub(super) mod art;

pub(super) const RESIDENT_COUNT: usize = 7;
pub(super) const VISITOR_COUNT: usize = 4;
const SEAT_COUNT: usize = RESIDENT_COUNT + VISITOR_COUNT;

pub(super) const RESIDENT_AGENTS: [&str; RESIDENT_COUNT] = [
    "orchestrator",
    "observer",
    "council",
    "oracle",
    "designer",
    "explorer",
    "fixer",
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum VisitorKey {
    Detail { agent: String, session_id: String },
    Occurrence { agent: String, occurrence: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Seat {
    pub(super) agent: Option<String>,
    pub(super) source_indices: Vec<usize>,
    pub(super) is_resident: bool,
    visitor_key: Option<VisitorKey>,
}

impl Seat {
    fn resident(name: &'static str) -> Self {
        Self {
            agent: Some(name.to_string()),
            source_indices: Vec::new(),
            is_resident: true,
            visitor_key: None,
        }
    }

    fn empty_visitor() -> Self {
        Self {
            agent: None,
            source_indices: Vec::new(),
            is_resident: false,
            visitor_key: None,
        }
    }

    pub(super) fn is_active(&self) -> bool {
        !self.source_indices.is_empty()
    }
}

pub(super) struct Office {
    seats: [Seat; SEAT_COUNT],
    overflow: usize,
    session_id: Option<String>,
    session_cwd: Option<String>,
    project_key: Option<String>,
}

impl Default for Office {
    fn default() -> Self {
        Self::new()
    }
}

struct IncomingVisitor {
    source_index: usize,
    agent: String,
    key: VisitorKey,
}

fn resident_seat_index(agent: &str) -> Option<usize> {
    let normalized = if agent == "councillor" || agent.starts_with("councillor-") {
        "council"
    } else {
        agent
    };
    RESIDENT_AGENTS
        .iter()
        .position(|resident| *resident == normalized)
}

pub(super) fn matching_detail(
    session: &SessionInfo,
    source_index: usize,
) -> Option<&CompanionAgentDetail> {
    let agent = session.active_agents.get(source_index)?;
    session
        .active_agent_details
        .get(source_index)
        .filter(|detail| detail.agent == *agent)
}

fn visitor_key(
    session: &SessionInfo,
    source_index: usize,
    agent: &str,
    occurrences: &mut HashMap<String, usize>,
) -> VisitorKey {
    if let Some(detail) =
        matching_detail(session, source_index).filter(|detail| !detail.session_id.trim().is_empty())
    {
        VisitorKey::Detail {
            agent: agent.to_string(),
            session_id: detail.session_id.clone(),
        }
    } else {
        let occurrence = occurrences.entry(agent.to_string()).or_insert(0);
        let key = VisitorKey::Occurrence {
            agent: agent.to_string(),
            occurrence: *occurrence,
        };
        *occurrence += 1;
        key
    }
}

impl Office {
    pub(super) fn new() -> Self {
        Self {
            seats: std::array::from_fn(|index| {
                if index < RESIDENT_COUNT {
                    Seat::resident(RESIDENT_AGENTS[index])
                } else {
                    Seat::empty_visitor()
                }
            }),
            overflow: 0,
            session_id: None,
            session_cwd: None,
            project_key: None,
        }
    }

    pub(super) fn update(&mut self, session: &SessionInfo) {
        let session_changed = self.session_id.as_deref() != Some(session.session_id.as_str());
        let cwd_changed = self.session_cwd.as_deref() != Some(session.cwd.as_str());
        if session_changed || cwd_changed {
            let next_project_key = super::canonical_project_key(&session.cwd);
            if session_changed || self.project_key.as_deref() != Some(next_project_key.as_str()) {
                self.reset_visitors();
            }
            self.session_id = Some(session.session_id.clone());
            self.session_cwd = Some(session.cwd.clone());
            self.project_key = Some(next_project_key);
        }

        for seat in &mut self.seats[..RESIDENT_COUNT] {
            seat.source_indices.clear();
        }

        let mut occurrences = HashMap::new();
        let mut incoming_visitors = Vec::new();
        for (source_index, agent) in session.active_agents.iter().enumerate() {
            if matches!(agent.as_str(), "intro" | "input") {
                continue;
            }
            if let Some(seat_index) = resident_seat_index(agent) {
                self.seats[seat_index].source_indices.push(source_index);
                continue;
            }
            let key = visitor_key(session, source_index, agent, &mut occurrences);
            incoming_visitors.push(IncomingVisitor {
                source_index,
                agent: agent.clone(),
                key,
            });
        }

        // Reserve surviving visitor seats before placing newcomers in free slots.
        let mut claimed = vec![false; incoming_visitors.len()];
        for seat in &mut self.seats[RESIDENT_COUNT..] {
            let Some(existing_key) = seat.visitor_key.as_ref() else {
                *seat = Seat::empty_visitor();
                continue;
            };
            if let Some((idx, visitor)) = incoming_visitors
                .iter()
                .enumerate()
                .find(|(idx, visitor)| !claimed[*idx] && visitor.key == *existing_key)
            {
                claimed[idx] = true;
                seat.source_indices.clear();
                seat.source_indices.push(visitor.source_index);
            } else {
                *seat = Seat::empty_visitor();
            }
        }

        self.overflow = 0;
        for (idx, visitor) in incoming_visitors.into_iter().enumerate() {
            if claimed[idx] {
                continue;
            }
            if let Some(seat) = self.seats[RESIDENT_COUNT..]
                .iter_mut()
                .find(|seat| !seat.is_active())
            {
                seat.agent = Some(visitor.agent);
                seat.source_indices.clear();
                seat.source_indices.push(visitor.source_index);
                seat.visitor_key = Some(visitor.key);
            } else {
                self.overflow += 1;
            }
        }
    }

    fn reset_visitors(&mut self) {
        for seat in &mut self.seats[RESIDENT_COUNT..] {
            *seat = Seat::empty_visitor();
        }
        self.overflow = 0;
    }

    pub(super) fn residents(&self) -> &[Seat] {
        &self.seats[..RESIDENT_COUNT]
    }

    pub(super) fn visitors(&self) -> &[Seat] {
        &self.seats[RESIDENT_COUNT..]
    }

    pub(super) fn overflow(&self) -> usize {
        self.overflow
    }
}

#[cfg(test)]
mod tests {
    use super::{matching_detail, Office, RESIDENT_AGENTS, RESIDENT_COUNT, VISITOR_COUNT};
    use crate::state::{CompanionAgentDetail, SessionInfo};

    fn make_session(
        session_id: &str,
        cwd: &str,
        agents: &[&str],
        details: Vec<CompanionAgentDetail>,
    ) -> SessionInfo {
        SessionInfo {
            session_id: session_id.to_string(),
            cwd: cwd.to_string(),
            active_agents: agents.iter().map(|agent| (*agent).to_string()).collect(),
            active_agent_details: details,
            active_agent: None,
            status: "busy".to_string(),
            attention_seq: 0,
            pid: Some(1),
            config: None,
            preset: None,
        }
    }

    fn detail(session_id: &str, agent: &str) -> CompanionAgentDetail {
        CompanionAgentDetail {
            session_id: session_id.to_string(),
            agent: agent.to_string(),
            model: Some(format!("model-{session_id}")),
            variant: None,
        }
    }

    #[test]
    fn empty_session_keeps_seven_idle_residents_and_four_empty_visitors() {
        let mut office = Office::new();
        office.update(&make_session("s1", "/proj-a", &[], vec![]));

        assert_eq!(office.residents().len(), RESIDENT_COUNT);
        assert_eq!(office.visitors().len(), VISITOR_COUNT);
        assert_eq!(
            office.visitors().iter().filter(|s| s.is_active()).count(),
            0
        );
        assert_eq!(office.overflow(), 0);

        for (seat, expected) in office.residents().iter().zip(RESIDENT_AGENTS) {
            assert!(seat.is_resident);
            assert_eq!(seat.agent.as_deref(), Some(expected));
            assert!(!seat.is_active());
            assert_eq!(seat.source_indices, Vec::<usize>::new());
        }

        for seat in office.visitors() {
            assert!(!seat.is_resident);
            assert_eq!(seat.agent, None);
            assert!(!seat.is_active());
            assert_eq!(seat.source_indices, Vec::<usize>::new());
        }
    }

    #[test]
    fn aliases_and_duplicate_residents_share_their_resident_seat() {
        let mut office = Office::new();
        let session = make_session(
            "s1",
            "/proj-a",
            &[
                "fixer",
                "councillor",
                "councillor-alpha",
                "council",
                "councillor-beta",
                "fixer",
                "orchestrator",
            ],
            vec![],
        );

        office.update(&session);

        assert_eq!(office.residents()[0].agent.as_deref(), Some("orchestrator"));
        assert_eq!(office.residents()[0].source_indices, vec![6]);
        assert_eq!(office.residents()[2].agent.as_deref(), Some("council"));
        assert_eq!(office.residents()[2].source_indices, vec![1, 2, 3, 4]);
        assert_eq!(office.residents()[6].agent.as_deref(), Some("fixer"));
        assert_eq!(office.residents()[6].source_indices, vec![0, 5]);
        assert_eq!(
            office.visitors().iter().filter(|s| s.is_active()).count(),
            0
        );
        assert_eq!(office.overflow(), 0);
    }

    #[test]
    fn intro_and_input_are_ignored_without_inventing_visitors() {
        let mut office = Office::new();
        let session = make_session(
            "s1",
            "/proj-a",
            &["intro", "input", "oracle", "intro", "guest-a", "input"],
            vec![
                detail("d0", "intro"),
                detail("d1", "input"),
                detail("d2", "oracle"),
                detail("d3", "intro"),
                detail("d4", "guest-a"),
                detail("d5", "input"),
            ],
        );

        office.update(&session);

        assert_eq!(office.residents()[3].agent.as_deref(), Some("oracle"));
        assert_eq!(office.residents()[3].source_indices, vec![2]);
        assert_eq!(office.visitors()[0].agent.as_deref(), Some("guest-a"));
        assert_eq!(office.visitors()[0].source_indices, vec![4]);
        assert!(office.visitors()[1..].iter().all(|seat| !seat.is_active()));
        assert_eq!(office.overflow(), 0);
    }

    #[test]
    fn reordered_visitors_with_matching_details_retain_seats_and_update_indices() {
        let mut office = Office::new();
        let first = make_session(
            "s1",
            "/proj-a",
            &["acp-a", "acp-b", "acp-c"],
            vec![
                detail("child-a", "acp-a"),
                detail("child-b", "acp-b"),
                detail("child-c", "acp-c"),
            ],
        );
        office.update(&first);

        let second = make_session(
            "s1",
            "/proj-a",
            &["acp-c", "acp-a", "acp-b"],
            vec![
                detail("child-c", "acp-c"),
                detail("child-a", "acp-a"),
                detail("child-b", "acp-b"),
            ],
        );
        office.update(&second);

        assert_eq!(office.visitors()[0].agent.as_deref(), Some("acp-a"));
        assert_eq!(office.visitors()[0].source_indices, vec![1]);
        assert_eq!(second.active_agent_details[1].session_id, "child-a");
        assert_eq!(office.visitors()[1].agent.as_deref(), Some("acp-b"));
        assert_eq!(office.visitors()[1].source_indices, vec![2]);
        assert_eq!(office.visitors()[2].agent.as_deref(), Some("acp-c"));
        assert_eq!(office.visitors()[2].source_indices, vec![0]);
        assert!(!office.visitors()[3].is_active());
        assert_eq!(office.overflow(), 0);
    }

    #[test]
    fn five_visitors_keep_four_seated_and_report_overflow_one() {
        let mut office = Office::new();
        let four = make_session(
            "s1",
            "/proj-a",
            &["v1", "v2", "v3", "v4"],
            vec![
                detail("s-v1", "v1"),
                detail("s-v2", "v2"),
                detail("s-v3", "v3"),
                detail("s-v4", "v4"),
            ],
        );
        office.update(&four);

        let five = make_session(
            "s1",
            "/proj-a",
            &["v5", "v4", "v2", "v3", "v1"],
            vec![
                detail("s-v5", "v5"),
                detail("s-v4", "v4"),
                detail("s-v2", "v2"),
                detail("s-v3", "v3"),
                detail("s-v1", "v1"),
            ],
        );
        office.update(&five);

        assert_eq!(office.residents().len(), 7);
        assert_eq!(
            office.visitors().iter().filter(|s| s.is_active()).count(),
            4
        );
        assert_eq!(office.overflow(), 1);
        assert_eq!(office.visitors()[0].agent.as_deref(), Some("v1"));
        assert_eq!(office.visitors()[0].source_indices, vec![4]);
        assert_eq!(office.visitors()[1].agent.as_deref(), Some("v2"));
        assert_eq!(office.visitors()[1].source_indices, vec![2]);
        assert_eq!(office.visitors()[2].agent.as_deref(), Some("v3"));
        assert_eq!(office.visitors()[2].source_indices, vec![3]);
        assert_eq!(office.visitors()[3].agent.as_deref(), Some("v4"));
        assert_eq!(office.visitors()[3].source_indices, vec![1]);
    }

    #[test]
    fn same_name_visitors_retain_seats_by_detail_session_id_after_reorder_and_leave() {
        let mut office = Office::new();
        office.update(&make_session(
            "s1",
            "/proj-a",
            &["acp", "acp"],
            vec![detail("id-a", "acp"), detail("id-b", "acp")],
        ));
        assert_eq!(office.visitors()[0].source_indices, vec![0]);
        assert_eq!(office.visitors()[1].source_indices, vec![1]);

        let reordered = make_session(
            "s1",
            "/proj-a",
            &["acp", "acp"],
            vec![detail("id-b", "acp"), detail("id-a", "acp")],
        );
        office.update(&reordered);
        assert_eq!(office.visitors()[0].source_indices, vec![1]);
        assert_eq!(
            matching_detail(&reordered, 1).map(|d| d.session_id.as_str()),
            Some("id-a")
        );
        assert_eq!(office.visitors()[1].source_indices, vec![0]);
        assert_eq!(
            matching_detail(&reordered, 0).map(|d| d.session_id.as_str()),
            Some("id-b")
        );

        // When id-a leaves, id-b must stay in seat 1 rather than falling back to seat 0.
        let survivor_only = make_session("s1", "/proj-a", &["acp"], vec![detail("id-b", "acp")]);
        office.update(&survivor_only);
        assert!(!office.visitors()[0].is_active());
        assert_eq!(office.visitors()[1].agent.as_deref(), Some("acp"));
        assert_eq!(office.visitors()[1].source_indices, vec![0]);
        assert_eq!(
            office.visitors().iter().filter(|s| s.is_active()).count(),
            1
        );
        assert_eq!(office.overflow(), 0);
    }

    #[test]
    fn five_new_visitors_at_once_seat_first_four_and_overflow_one() {
        let mut office = Office::new();
        let five = make_session("s1", "/proj-a", &["v1", "v2", "v3", "v4", "v5"], vec![]);
        office.update(&five);

        assert_eq!(office.residents().len(), 7);
        assert_eq!(
            office.visitors().iter().filter(|s| s.is_active()).count(),
            4
        );
        assert_eq!(office.overflow(), 1);
        assert_eq!(office.visitors()[0].source_indices, vec![0]);
        assert_eq!(office.visitors()[1].source_indices, vec![1]);
        assert_eq!(office.visitors()[2].source_indices, vec![2]);
        assert_eq!(office.visitors()[3].source_indices, vec![3]);
    }

    #[test]
    fn mismatched_or_missing_details_fall_back_to_name_and_occurrence() {
        let mut office = Office::new();
        let first = make_session(
            "s1",
            "/proj-a",
            &["guest", "guest", "solo"],
            vec![
                detail("wrong-sid", "other-agent"),
                detail("   ", "guest"),
                // Missing detail for "solo"
            ],
        );
        office.update(&first);

        assert_eq!(office.visitors()[0].agent.as_deref(), Some("guest"));
        assert_eq!(office.visitors()[0].source_indices, vec![0]);
        assert_eq!(office.visitors()[1].agent.as_deref(), Some("guest"));
        assert_eq!(office.visitors()[1].source_indices, vec![1]);
        assert_eq!(office.visitors()[2].agent.as_deref(), Some("solo"));
        assert_eq!(office.visitors()[2].source_indices, vec![2]);

        // Same fallback order across a reordered resident; detail still mismatched so stays fallback.
        let second = make_session(
            "s1",
            "/proj-a",
            &["fixer", "guest", "solo"],
            vec![
                detail("fixer-sid", "fixer"),
                detail("different-wrong", "not-guest"),
            ],
        );
        office.update(&second);

        // First "guest" occurrence survives in seat 0, second occurrence left, "solo" stays in seat 2.
        assert_eq!(office.visitors()[0].agent.as_deref(), Some("guest"));
        assert_eq!(office.visitors()[0].source_indices, vec![1]);
        assert!(!office.visitors()[1].is_active());
        assert_eq!(office.visitors()[2].agent.as_deref(), Some("solo"));
        assert_eq!(office.visitors()[2].source_indices, vec![2]);
        assert_eq!(office.residents()[6].source_indices, vec![0]);
        assert_eq!(office.overflow(), 0);
    }

    #[test]
    fn matching_detail_requires_positional_raw_agent_match_and_supports_aliases() {
        let session = make_session(
            "s1",
            "/proj-a",
            &["councillor", "councillor-alpha", "guest", "missing"],
            vec![
                detail("d0", "councillor"),
                detail("d1", "councillor-alpha"),
                detail("d2", "other-agent"),
            ],
        );

        assert_eq!(
            matching_detail(&session, 0).map(|d| d.session_id.as_str()),
            Some("d0")
        );
        assert_eq!(
            matching_detail(&session, 1).map(|d| d.session_id.as_str()),
            Some("d1")
        );
        assert!(matching_detail(&session, 2).is_none());
        assert!(matching_detail(&session, 3).is_none());
        assert!(matching_detail(&session, 99).is_none());
    }

    #[test]
    fn duplicate_detail_identities_do_not_collapse_into_one_seat() {
        let mut office = Office::new();
        let session = make_session(
            "s1",
            "/proj-a",
            &["acp", "acp"],
            vec![detail("shared-id", "acp"), detail("shared-id", "acp")],
        );
        office.update(&session);

        assert_eq!(office.visitors()[0].source_indices, vec![0]);
        assert_eq!(office.visitors()[1].source_indices, vec![1]);
        assert!(!office.visitors()[2].is_active());
        assert_eq!(office.overflow(), 0);

        office.update(&session);

        assert_eq!(office.visitors()[0].source_indices, vec![0]);
        assert_eq!(office.visitors()[1].source_indices, vec![1]);
        assert_eq!(office.overflow(), 0);
    }

    #[test]
    fn leaving_visitor_frees_its_seat_without_shifting_survivors() {
        let mut office = Office::new();
        office.update(&make_session(
            "s1",
            "/proj-a",
            &["v1", "v2", "v3"],
            vec![detail("c1", "v1"), detail("c2", "v2"), detail("c3", "v3")],
        ));

        office.update(&make_session(
            "s1",
            "/proj-a",
            &["v1", "v3", "v4"],
            vec![detail("c1", "v1"), detail("c3", "v3"), detail("c4", "v4")],
        ));

        assert_eq!(office.visitors()[0].agent.as_deref(), Some("v1"));
        assert_eq!(office.visitors()[1].agent.as_deref(), Some("v4"));
        assert_eq!(office.visitors()[2].agent.as_deref(), Some("v3"));
        assert!(!office.visitors()[3].is_active());
        assert_eq!(office.overflow(), 0);
    }

    #[test]
    fn project_and_session_switch_reset_visitor_seating() {
        let mut office = Office::new();
        office.update(&make_session(
            "s1",
            "/proj-a",
            &["v1", "v2"],
            vec![detail("c1", "v1"), detail("c2", "v2")],
        ));
        assert_eq!(office.visitors()[1].agent.as_deref(), Some("v2"));

        // Project switch resets v2 back to the first free seat instead of retaining seat 1.
        office.update(&make_session(
            "s1",
            "/proj-b",
            &["v2"],
            vec![detail("c2", "v2")],
        ));
        assert_eq!(office.visitors()[0].agent.as_deref(), Some("v2"));
        assert_eq!(office.visitors()[0].source_indices, vec![0]);
        assert!(!office.visitors()[1].is_active());

        // Session switch within the same project also resets seating.
        office.update(&make_session(
            "s1",
            "/proj-b",
            &["v2", "v3"],
            vec![detail("c2", "v2"), detail("c3", "v3")],
        ));
        office.update(&make_session(
            "s2",
            "/proj-b",
            &["v3"],
            vec![detail("c3", "v3")],
        ));
        assert_eq!(office.visitors()[0].agent.as_deref(), Some("v3"));
        assert_eq!(office.visitors()[0].source_indices, vec![0]);
        assert!(!office.visitors()[1].is_active());
    }
}

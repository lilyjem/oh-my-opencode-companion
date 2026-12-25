use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::{
    matching_detail, resident_seat_index, visitor_key, Seat, VisitorIdentity, VisitorKey,
    RESIDENT_AGENTS, RESIDENT_COUNT, SEAT_COUNT,
};
use crate::state::SessionInfo;

const MAX_TRACKED_IDS_PER_ROLE: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct PublisherKey {
    pub(super) cwd: String,
    pub(super) session_id: String,
    pub(super) pid: Option<u32>,
}

impl PublisherKey {
    fn from_session(session: &SessionInfo) -> Self {
        Self {
            cwd: session.cwd.clone(),
            session_id: session.session_id.clone(),
            pid: session.pid,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PendingReport {
    pub(super) seat: usize,
    pub(super) sources: BTreeSet<PublisherKey>,
}

#[derive(Clone, Debug)]
struct RoleSnapshot {
    count: usize,
    /// `None` when any occurrence lacks a matching non-empty detail ID or exceeds the cap.
    ids: Option<BTreeMap<String, usize>>,
}

impl RoleSnapshot {
    fn new_tracked() -> Self {
        Self {
            count: 0,
            ids: Some(BTreeMap::new()),
        }
    }

    fn record(&mut self, detail_id: Option<&str>) {
        self.count += 1;
        let Some(id) = detail_id else {
            self.ids = None;
            return;
        };
        if let Some(ids) = self.ids.as_mut() {
            if let Some(entry) = ids.get_mut(id) {
                *entry += 1;
            } else if ids.len() < MAX_TRACKED_IDS_PER_ROLE {
                ids.insert(id.to_string(), 1);
            } else {
                // Downgrade to count-only so truncation never looks like departures.
                self.ids = None;
            }
        }
    }
}

type RoleMap = BTreeMap<String, RoleSnapshot>;
type VisitorKeyMap = BTreeMap<PublisherKey, BTreeMap<String, Vec<VisitorKey>>>;

#[derive(Default)]
pub(super) struct Reports {
    scope: Option<Option<String>>,
    baseline: BTreeMap<PublisherKey, RoleMap>,
    queue: Vec<PendingReport>,
}

impl Reports {
    pub(super) fn observe(
        &mut self,
        sessions: &[SessionInfo],
        project: Option<&str>,
        seats: &[Seat; SEAT_COUNT],
    ) {
        let (snapshot, next_visitor_keys) = build_snapshot(sessions, project);
        if self.scope.as_ref().map(|s| s.as_deref()) != Some(project) {
            self.reset();
            self.scope = Some(project.map(str::to_string));
            self.baseline = snapshot;
            return;
        }

        // Remove exited publishers before appending new departures in discovery order.
        for item in &mut self.queue {
            item.sources.retain(|src| snapshot.contains_key(src));
        }
        self.queue.retain(|item| !item.sources.is_empty());

        let mut batch: [Option<BTreeSet<PublisherKey>>; SEAT_COUNT] = Default::default();
        let empty_role = RoleSnapshot::new_tracked();
        for (pub_key, prev_roles) in &self.baseline {
            let Some(next_roles) = snapshot.get(pub_key) else {
                continue;
            };
            for (role, prev_role) in prev_roles {
                let next_role = next_roles.get(role).unwrap_or(&empty_role);
                if let Some(seat) = resident_seat_index(role) {
                    if seat > 0 && role_departed(prev_role, next_role) {
                        record_departure(&mut batch, seat, pub_key);
                    }
                } else {
                    let next_keys = next_visitor_keys
                        .get(pub_key)
                        .and_then(|roles| roles.get(role))
                        .map(Vec::as_slice)
                        .unwrap_or(&[]);
                    record_visitor_departures(
                        pub_key, role, prev_role, next_role, next_keys, seats, &mut batch,
                    );
                }
            }
        }

        for (seat, sources) in batch.into_iter().enumerate().skip(1) {
            let Some(sources) = sources else {
                continue;
            };
            if let Some(existing) = self.queue.iter_mut().find(|item| item.seat == seat) {
                existing.sources.extend(sources);
            } else {
                self.queue.push(PendingReport { seat, sources });
            }
        }

        self.baseline = snapshot;
    }

    pub(super) fn reset(&mut self) {
        self.scope = None;
        self.baseline.clear();
        self.queue.clear();
    }

    #[cfg(test)]
    pub(super) fn queue(&self) -> &[PendingReport] {
        &self.queue
    }
}

fn build_snapshot(
    sessions: &[SessionInfo],
    project: Option<&str>,
) -> (BTreeMap<PublisherKey, RoleMap>, VisitorKeyMap) {
    let mut snapshot: BTreeMap<PublisherKey, RoleMap> = BTreeMap::new();
    let mut visitor_keys: VisitorKeyMap = BTreeMap::new();
    for session in sessions {
        if project.is_some_and(|cwd| session.cwd != cwd) {
            continue;
        }
        let pub_key = PublisherKey::from_session(session);
        let roles = snapshot.entry(pub_key.clone()).or_default();
        let mut occurrences = HashMap::new();
        for (raw_index, agent) in session.active_agents.iter().enumerate() {
            if matches!(agent.as_str(), "intro" | "input") {
                continue;
            }
            let detail_id = matching_detail(session, raw_index)
                .map(|detail| detail.session_id.as_str())
                .filter(|id| !id.trim().is_empty());
            if let Some(seat_index) = resident_seat_index(agent) {
                if seat_index == 0 {
                    continue;
                }
                roles
                    .entry(RESIDENT_AGENTS[seat_index].to_string())
                    .or_insert_with(RoleSnapshot::new_tracked)
                    .record(detail_id);
                continue;
            }
            roles
                .entry(agent.clone())
                .or_insert_with(RoleSnapshot::new_tracked)
                .record(detail_id);
            let key = visitor_key(session, raw_index, agent, &mut occurrences);
            visitor_keys
                .entry(pub_key.clone())
                .or_default()
                .entry(agent.clone())
                .or_default()
                .push(key);
        }
    }
    (snapshot, visitor_keys)
}

fn role_departed(prev: &RoleSnapshot, next: &RoleSnapshot) -> bool {
    if let (Some(prev_ids), Some(next_ids)) = (&prev.ids, &next.ids) {
        prev_ids
            .iter()
            .any(|(id, &count)| count > next_ids.get(id).copied().unwrap_or(0))
    } else {
        prev.count > next.count
    }
}

fn record_departure(
    batch: &mut [Option<BTreeSet<PublisherKey>>; SEAT_COUNT],
    seat: usize,
    pub_key: &PublisherKey,
) {
    batch[seat]
        .get_or_insert_with(BTreeSet::new)
        .insert(pub_key.clone());
}

fn record_visitor_departures(
    pub_key: &PublisherKey,
    role: &str,
    prev: &RoleSnapshot,
    next: &RoleSnapshot,
    next_keys: &[VisitorKey],
    seats: &[Seat; SEAT_COUNT],
    batch: &mut [Option<BTreeSet<PublisherKey>>; SEAT_COUNT],
) {
    if let (Some(prev_ids), Some(next_ids)) = (&prev.ids, &next.ids) {
        for (id, &prev_count) in prev_ids {
            let next_count = next_ids.get(id).copied().unwrap_or(0);
            if prev_count <= next_count {
                continue;
            }
            let target = VisitorKey {
                publisher_session_id: pub_key.session_id.clone(),
                publisher_cwd: pub_key.cwd.clone(),
                agent: role.to_string(),
                identity: VisitorIdentity::Detail(id.clone()),
            };
            // Match seated count directly so dropping an unseated duplicate overflow never reports.
            let matching_seats: Vec<usize> = (RESIDENT_COUNT..SEAT_COUNT)
                .rev()
                .filter(|&seat| seats[seat].visitor_key() == Some(&target))
                .collect();
            let departing = matching_seats.len().saturating_sub(next_count);
            for seat in matching_seats.into_iter().take(departing) {
                record_departure(batch, seat, pub_key);
            }
        }
        return;
    }

    if prev.count <= next.count {
        return;
    }
    let drop_count = prev.count - next.count;
    let mut remaining_next: Vec<&VisitorKey> = next_keys.iter().collect();
    let mut unmatched = Vec::new();
    for (offset, seat) in seats[RESIDENT_COUNT..].iter().enumerate() {
        let Some(key) = seat.visitor_key() else {
            continue;
        };
        if key.publisher_cwd != pub_key.cwd
            || key.publisher_session_id != pub_key.session_id
            || key.agent != role
        {
            continue;
        }
        if let Some(pos) = remaining_next.iter().position(|next_key| *next_key == key) {
            remaining_next.swap_remove(pos);
        } else {
            unmatched.push(RESIDENT_COUNT + offset);
        }
    }
    for seat in unmatched.into_iter().rev().take(drop_count) {
        record_departure(batch, seat, pub_key);
    }
}

#[cfg(test)]
mod tests {
    use super::{PublisherKey, Reports, MAX_TRACKED_IDS_PER_ROLE};
    use crate::app::office::{Office, RESIDENT_COUNT};
    use crate::state::{CompanionAgentDetail, SessionInfo};

    fn session(
        session_id: &str,
        cwd: &str,
        pid: Option<u32>,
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
            pid,
            config: None,
            preset: None,
        }
    }

    fn detail(session_id: &str, agent: &str) -> CompanionAgentDetail {
        CompanionAgentDetail {
            session_id: session_id.to_string(),
            agent: agent.to_string(),
            model: None,
            variant: None,
        }
    }

    fn pub_key(cwd: &str, session_id: &str, pid: Option<u32>) -> PublisherKey {
        PublisherKey {
            cwd: cwd.to_string(),
            session_id: session_id.to_string(),
            pid,
        }
    }

    #[test]
    fn report_diff_detects_swap_and_duplicate_id_drop_once() {
        let mut office = Office::new();
        let mut reports = Reports::default();

        // First snapshot establishes baseline only.
        let s1 = vec![session(
            "s1",
            "/proj-a",
            Some(10),
            &["fixer", "fixer"],
            vec![detail("a", "fixer"), detail("b", "fixer")],
        )];
        reports.observe(&s1, None, office.seats());
        office.update_sessions(&s1, None);
        assert!(reports.queue().is_empty());

        // [a, b] -> [b, c] reports once for fixer (seat 6).
        let s2 = vec![session(
            "s1",
            "/proj-a",
            Some(10),
            &["fixer", "fixer"],
            vec![detail("b", "fixer"), detail("c", "fixer")],
        )];
        reports.observe(&s2, None, office.seats());
        office.update_sessions(&s2, None);
        assert_eq!(reports.queue().len(), 1);
        assert_eq!(reports.queue()[0].seat, 6);
        assert_eq!(
            reports.queue()[0].sources,
            [pub_key("/proj-a", "s1", Some(10))].into_iter().collect()
        );

        // [a, a] -> [a] reports once.
        reports.reset();
        let d1 = vec![session(
            "s1",
            "/proj-a",
            Some(10),
            &["oracle", "oracle"],
            vec![detail("a", "oracle"), detail("a", "oracle")],
        )];
        reports.observe(&d1, None, office.seats());
        office.update_sessions(&d1, None);
        assert!(reports.queue().is_empty());

        let d2 = vec![session(
            "s1",
            "/proj-a",
            Some(10),
            &["oracle"],
            vec![detail("a", "oracle")],
        )];
        reports.observe(&d2, None, office.seats());
        office.update_sessions(&d2, None);
        assert_eq!(reports.queue().len(), 1);
        assert_eq!(reports.queue()[0].seat, 3);
    }

    #[test]
    fn report_diff_ignores_reorder_enrichment_pid_replace_orchestrator_and_placeholders() {
        let mut office = Office::new();
        let mut reports = Reports::default();

        let s1 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["orchestrator", "intro", "input", "fixer", "fixer"],
            vec![],
        )];
        reports.observe(&s1, None, office.seats());
        office.update_sessions(&s1, None);
        assert!(reports.queue().is_empty());

        // Detail enrichment (no details -> full details, same count) + reorder: 0 reports.
        let s2 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["fixer", "orchestrator", "fixer", "intro", "input"],
            vec![
                detail("a", "fixer"),
                detail("o1", "orchestrator"),
                detail("b", "fixer"),
            ],
        )];
        reports.observe(&s2, None, office.seats());
        office.update_sessions(&s2, None);
        assert!(reports.queue().is_empty());

        // Pure reorder with full details: 0 reports.
        let s3 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["fixer", "fixer"],
            vec![detail("b", "fixer"), detail("a", "fixer")],
        )];
        reports.observe(&s3, None, office.seats());
        office.update_sessions(&s3, None);
        assert!(reports.queue().is_empty());

        // Same session_id/cwd with replaced PID: 0 reports (publisher restart).
        let s4 = vec![session("s1", "/proj-a", Some(2), &[], vec![])];
        reports.observe(&s4, None, office.seats());
        office.update_sessions(&s4, None);
        assert!(reports.queue().is_empty());
    }

    #[test]
    fn report_diff_counts_missing_detail_drop_and_ignores_cross_project_offset() {
        let mut office = Office::new();
        let mut reports = Reports::default();

        // Missing details: 2 -> 1 reports once.
        let s1 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["explorer", "explorer"],
            vec![],
        )];
        reports.observe(&s1, None, office.seats());
        office.update_sessions(&s1, None);
        assert!(reports.queue().is_empty());

        let s2 = vec![session("s1", "/proj-a", Some(1), &["explorer"], vec![])];
        reports.observe(&s2, None, office.seats());
        office.update_sessions(&s2, None);
        assert_eq!(reports.queue().len(), 1);
        assert_eq!(reports.queue()[0].seat, 5);

        // Cross-project same role does not cancel out.
        reports.reset();
        let cross1 = vec![
            session(
                "s1",
                "/proj-a",
                Some(1),
                &["fixer"],
                vec![detail("a1", "fixer")],
            ),
            session(
                "s2",
                "/proj-b",
                Some(2),
                &["fixer"],
                vec![detail("b1", "fixer")],
            ),
        ];
        reports.observe(&cross1, None, office.seats());
        office.update_sessions(&cross1, None);
        assert!(reports.queue().is_empty());

        let cross2 = vec![
            session("s1", "/proj-a", Some(1), &[], vec![]),
            session(
                "s2",
                "/proj-b",
                Some(2),
                &["fixer", "fixer"],
                vec![detail("b1", "fixer"), detail("b2", "fixer")],
            ),
        ];
        reports.observe(&cross2, None, office.seats());
        office.update_sessions(&cross2, None);
        assert_eq!(reports.queue().len(), 1);
        assert_eq!(reports.queue()[0].seat, 6);
        assert_eq!(
            reports.queue()[0].sources,
            [pub_key("/proj-a", "s1", Some(1))].into_iter().collect()
        );
    }

    #[test]
    fn report_diff_normalizes_council_aliases_and_batches_in_seat_order() {
        let mut office = Office::new();
        let mut reports = Reports::default();

        let s1 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["fixer", "councillor", "councillor-alpha", "observer"],
            vec![
                detail("f1", "fixer"),
                detail("c1", "councillor"),
                detail("c2", "councillor-alpha"),
                detail("o1", "observer"),
            ],
        )];
        reports.observe(&s1, None, office.seats());
        office.update_sessions(&s1, None);

        // Alias rename councillor -> council with same ID: 0 reports; observer & fixer leave.
        let s2 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["council", "councillor-alpha"],
            vec![detail("c1", "council"), detail("c2", "councillor-alpha")],
        )];
        reports.observe(&s2, None, office.seats());
        office.update_sessions(&s2, None);
        let seats: Vec<usize> = reports.queue().iter().map(|p| p.seat).collect();
        assert_eq!(seats, vec![1, 6]);
    }

    #[test]
    fn report_diff_uses_old_visitor_seats_and_ignores_overflow() {
        let mut office = Office::new();
        let mut reports = Reports::default();

        let s1 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["v1", "v2", "v3", "v4", "v5"],
            vec![
                detail("d1", "v1"),
                detail("d2", "v2"),
                detail("d3", "v3"),
                detail("d4", "v4"),
                detail("d5", "v5"),
            ],
        )];
        reports.observe(&s1, None, office.seats());
        office.update_sessions(&s1, None);
        assert!(reports.queue().is_empty());

        // Overflow visitor v5 departs: ignored.
        let s2 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["v1", "v2", "v3", "v4"],
            vec![
                detail("d1", "v1"),
                detail("d2", "v2"),
                detail("d3", "v3"),
                detail("d4", "v4"),
            ],
        )];
        reports.observe(&s2, None, office.seats());
        office.update_sessions(&s2, None);
        assert!(reports.queue().is_empty());

        // Seated visitor v2 (seat 8) departs while v1,v3,v4 reorder and v6 joins.
        let s3 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["v4", "v6", "v1", "v3"],
            vec![
                detail("d4", "v4"),
                detail("d6", "v6"),
                detail("d1", "v1"),
                detail("d3", "v3"),
            ],
        )];
        reports.observe(&s3, None, office.seats());
        office.update_sessions(&s3, None);
        assert_eq!(reports.queue().len(), 1);
        assert_eq!(reports.queue()[0].seat, RESIDENT_COUNT + 1);

        // No-detail visitors: 2 -> 1 reports the trailing occurrence seat.
        reports.reset();
        let u1 = vec![session("s1", "/proj-a", Some(1), &["acp", "acp"], vec![])];
        reports.observe(&u1, None, office.seats());
        office.update_sessions(&u1, None);
        let u2 = vec![session("s1", "/proj-a", Some(1), &["acp"], vec![])];
        reports.observe(&u2, None, office.seats());
        office.update_sessions(&u2, None);
        assert_eq!(reports.queue().len(), 1);
        assert_eq!(reports.queue()[0].seat, RESIDENT_COUNT + 1);
    }

    #[test]
    fn report_diff_ignores_overflow_duplicate_visitor_and_unindexed_overflow() {
        let mut office = Office::new();
        let mut reports = Reports::default();

        // Five identical no-detail visitors: 5 -> 4 drops only overflow.
        let s1 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["acp", "acp", "acp", "acp", "acp"],
            vec![],
        )];
        reports.observe(&s1, None, office.seats());
        office.update_sessions(&s1, None);
        let s2 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["acp", "acp", "acp", "acp"],
            vec![],
        )];
        reports.observe(&s2, None, office.seats());
        office.update_sessions(&s2, None);
        assert!(reports.queue().is_empty());

        // Duplicate detail ID where the 5th copy is overflow: 2 -> 1 keeps seated copy.
        reports.reset();
        let d1 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["v1", "v2", "v3", "v4", "v1"],
            vec![
                detail("dup", "v1"),
                detail("d2", "v2"),
                detail("d3", "v3"),
                detail("d4", "v4"),
                detail("dup", "v1"),
            ],
        )];
        reports.observe(&d1, None, office.seats());
        office.update_sessions(&d1, None);
        let d2 = vec![session(
            "s1",
            "/proj-a",
            Some(1),
            &["v1", "v2", "v3", "v4"],
            vec![
                detail("dup", "v1"),
                detail("d2", "v2"),
                detail("d3", "v3"),
                detail("d4", "v4"),
            ],
        )];
        reports.observe(&d2, None, office.seats());
        office.update_sessions(&d2, None);
        assert!(reports.queue().is_empty());
    }

    #[test]
    fn report_diff_prunes_exited_sources_and_resets_on_scope_change() {
        let mut office = Office::new();
        let mut reports = Reports::default();

        let s1 = vec![
            session(
                "s1",
                "/proj-a",
                Some(1),
                &["fixer"],
                vec![detail("a", "fixer")],
            ),
            session(
                "s2",
                "/proj-b",
                Some(2),
                &["fixer"],
                vec![detail("b", "fixer")],
            ),
        ];
        reports.observe(&s1, None, office.seats());
        office.update_sessions(&s1, None);

        // Both publishers finish fixer -> merged into one queue item with both sources.
        let s2 = vec![
            session("s1", "/proj-a", Some(1), &[], vec![]),
            session("s2", "/proj-b", Some(2), &[], vec![]),
        ];
        reports.observe(&s2, None, office.seats());
        office.update_sessions(&s2, None);
        assert_eq!(reports.queue().len(), 1);
        assert_eq!(reports.queue()[0].sources.len(), 2);

        // s1 exits -> removed from sources, s2 keeps item queued.
        let s3 = vec![session("s2", "/proj-b", Some(2), &[], vec![])];
        reports.observe(&s3, None, office.seats());
        office.update_sessions(&s3, None);
        assert_eq!(reports.queue().len(), 1);
        assert_eq!(
            reports.queue()[0].sources,
            [pub_key("/proj-b", "s2", Some(2))].into_iter().collect()
        );

        // s2 exits -> empty sources cancels the queued item.
        let s4 = vec![];
        reports.observe(&s4, None, office.seats());
        office.update_sessions(&s4, None);
        assert!(reports.queue().is_empty());

        // Scope change clears queue and rebuilds baseline without reporting.
        let p1 = vec![
            session("s1", "/proj-a", Some(1), &["oracle"], vec![]),
            session("s2", "/proj-b", Some(2), &["fixer"], vec![]),
        ];
        reports.observe(&p1, None, office.seats());
        office.update_sessions(&p1, None);
        let p2 = vec![
            session("s1", "/proj-a", Some(1), &[], vec![]),
            session("s2", "/proj-b", Some(2), &["fixer"], vec![]),
        ];
        reports.observe(&p2, None, office.seats());
        office.update_sessions(&p2, None);
        assert_eq!(reports.queue().len(), 1);

        let p3 = vec![session("s2", "/proj-b", Some(2), &[], vec![])];
        reports.observe(&p3, Some("/proj-b"), office.seats());
        office.update_sessions(&p3, Some("/proj-b"));
        assert!(reports.queue().is_empty());
    }

    #[test]
    fn report_diff_bounds_tracked_ids_and_falls_back_to_count() {
        let mut office = Office::new();
        let mut reports = Reports::default();
        let count = MAX_TRACKED_IDS_PER_ROLE + 1;

        let make_many = |role: &str, offset: usize, len: usize| {
            let agents = vec![role; len];
            let details = (offset..offset + len)
                .map(|i| detail(&format!("id-{i}"), role))
                .collect();
            vec![session("s1", "/proj-a", Some(1), &agents, details)]
        };

        let s1 = make_many("fixer", 0, count);
        reports.observe(&s1, None, office.seats());
        office.update_sessions(&s1, None);
        assert!(reports.queue().is_empty());

        // Same count with replaced IDs while over cap falls back to count: 0 reports.
        let s2 = make_many("fixer", 100, count);
        reports.observe(&s2, None, office.seats());
        office.update_sessions(&s2, None);
        assert!(reports.queue().is_empty());

        // Dropping by one while previous snapshot was capped reports once.
        let s3 = make_many("fixer", 100, count - 1);
        reports.observe(&s3, None, office.seats());
        office.update_sessions(&s3, None);
        assert_eq!(reports.queue().len(), 1);
        assert_eq!(reports.queue()[0].seat, 6);

        // Visitor role above cap stores count-only in baseline and drops only seated mismatches.
        let mut visitor_office = Office::new();
        let v1 = make_many("acp", 0, count);
        visitor_office.update_sessions(&v1, None);
        let key = pub_key("/proj-a", "s1", Some(1));
        let stored = &visitor_office.reports.baseline[&key]["acp"];
        assert!(stored.ids.is_none());
        assert_eq!(stored.count, count);
        assert!(visitor_office.reports.queue().is_empty());

        // Replaced IDs at same count while capped: 0 reports.
        let v2 = make_many("acp", 100, count);
        visitor_office.update_sessions(&v2, None);
        assert!(visitor_office.reports.queue().is_empty());

        // Seated visitor id-100 (seat 7) leaves while id-101..164 stay: reports seat 7 once.
        let v3 = make_many("acp", 101, count - 1);
        visitor_office.update_sessions(&v3, None);
        assert_eq!(visitor_office.reports.queue().len(), 1);
        assert_eq!(visitor_office.reports.queue()[0].seat, RESIDENT_COUNT);
    }

    #[test]
    fn report_diff_office_update_sessions_observes_before_reseating_visitors() {
        let mut office = Office::new();

        let initial = vec![session(
            "s1",
            "/proj-a",
            Some(7),
            &["v1", "v2", "v3", "v4"],
            vec![
                detail("d1", "v1"),
                detail("d2", "v2"),
                detail("d3", "v3"),
                detail("d4", "v4"),
            ],
        )];
        office.update_sessions(&initial, None);
        assert!(office.reports.queue().is_empty());

        // v2 (seat 8) departs while v1, v3, v4 reorder and newcomer v5 immediately takes seat 8.
        // If observe ran after reseating, seat 8 would already hold v5 and v2 would go undetected.
        let updated = vec![session(
            "s1",
            "/proj-a",
            Some(7),
            &["v4", "v5", "v1", "v3"],
            vec![
                detail("d4", "v4"),
                detail("d5", "v5"),
                detail("d1", "v1"),
                detail("d3", "v3"),
            ],
        )];
        office.update_sessions(&updated, None);

        assert_eq!(office.visitors()[1].agent.as_deref(), Some("v5"));
        assert_eq!(office.reports.queue().len(), 1);
        assert_eq!(office.reports.queue()[0].seat, RESIDENT_COUNT + 1);
        assert_eq!(
            office.reports.queue()[0].sources,
            [pub_key("/proj-a", "s1", Some(7))].into_iter().collect()
        );
    }
}

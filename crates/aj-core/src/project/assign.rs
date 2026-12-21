//! Applies rule matches to sessions: auto-apply rules assign directly, the rest become suggestions awaiting confirmation.

use std::collections::HashSet;

use aj_store::{AssignmentSource, SessionRow, Store, SuggestionSource};
use anyhow::Result;

use super::git;
use super::matcher::{MatchContext, RuleMatcher};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EvaluateStats {
    pub evaluated: u64,
    /// Sessions an auto-apply rule put into a project they were not already assigned to by rule.
    pub new_assignments: u64,
    /// Sessions that now carry a rule suggestion for a project they were not suggested before;
    /// suggestions still pending from an earlier run are not counted again.
    pub new_suggestions: u64,
}

/// The rules in effect: those of archived projects are paused.
struct ActiveRules {
    matcher: RuleMatcher,
    archived: HashSet<i64>,
    repositories: git::Repositories,
}

impl ActiveRules {
    fn load(store: &Store) -> Result<Self> {
        let archived: HashSet<i64> = store.archived_project_ids()?.into_iter().collect();
        let matcher = RuleMatcher::new(
            store
                .rules()?
                .into_iter()
                .filter(|r| !archived.contains(&r.project_id)),
        );
        Ok(Self {
            matcher,
            archived,
            repositories: git::Repositories::default(),
        })
    }

    fn eligible(&self, session: &SessionRow) -> bool {
        match session.assignment_source {
            AssignmentSource::Manual => false,
            AssignmentSource::Rule => !session
                .project_id
                .is_some_and(|id| self.archived.contains(&id)),
            _ => true,
        }
    }
}

fn evaluate_session(
    store: &Store,
    active: &mut ActiveRules,
    session: &SessionRow,
    cwd: Option<String>,
    first_prompt: Option<&str>,
    stats: &mut EvaluateStats,
) -> Result<()> {
    stats.evaluated += 1;
    // A missing directory or remote must not erase earlier observations.
    let repo = cwd
        .as_deref()
        .and_then(|path| active.repositories.get(path));
    let git_root = repo
        .map(|r| r.root.as_str())
        .or(session.git_root.as_deref());
    let git_remote = repo
        .and_then(|r| r.remote.as_deref())
        .or(session.git_remote.as_deref());
    if git_root != session.git_root.as_deref() || git_remote != session.git_remote.as_deref() {
        store.set_session_git(session.id, git_root, git_remote)?;
    }
    let matched = active.matcher.best_match(&MatchContext {
        cwd: cwd.as_deref(),
        git_root,
        git_remote,
        title: session.title.as_deref(),
        first_prompt,
    });

    if session.assignment_source == AssignmentSource::Rule
        && !matched.as_ref().is_some_and(|m| m.auto_apply)
    {
        store.unassign_rule(session.id)?;
    }
    match matched {
        Some(m) if m.auto_apply => {
            let already = session.assignment_source == AssignmentSource::Rule
                && session.project_id == Some(m.project_id);
            if !already || session.suggested_project_id.is_some() {
                store.assign_by_rule(session.id, m.project_id)?;
            }
            if !already {
                stats.new_assignments += 1;
            }
        }
        Some(m) => {
            if session.suggested_project_id != Some(m.project_id)
                || session.suggestion_source != Some(SuggestionSource::Rule)
                || session.suggestion_reason.as_deref() != Some(&m.reason)
            {
                store.set_suggestion(
                    session.id,
                    Some((m.project_id, SuggestionSource::Rule, &m.reason)),
                )?;
            }
            if session.suggested_project_id != Some(m.project_id) {
                stats.new_suggestions += 1;
            }
        }
        None => {
            // Clear only suggestions produced by rules; suggestions from the model are unaffected by rule changes.
            if session.suggestion_source == Some(SuggestionSource::Rule) {
                store.set_suggestion(session.id, None)?;
            }
        }
    }
    Ok(())
}

/// Re-evaluate every session (call after rules change). `normalized_cwd` is supplied by the caller
/// to consult the adapters; the core layer does not care which agent a session came from.
pub fn evaluate_all(
    store: &Store,
    normalized_cwd: &dyn Fn(&SessionRow) -> Option<String>,
) -> Result<EvaluateStats> {
    let mut active = ActiveRules::load(store)?;
    let mut stats = EvaluateStats::default();
    let mut sessions = store.all_sessions()?;
    sessions.retain(|session| active.eligible(session));
    // Limit the lifetime and number of prompts, including when a folder probe is slow.
    for batch in sessions.chunks(64) {
        let prompts = if active.matcher.needs_prompt() {
            store.first_prompts(batch)?
        } else {
            Default::default()
        };
        for session in batch {
            let prompt = prompts.get(&session.id).map(String::as_str);
            evaluate_session(
                store,
                &mut active,
                session,
                normalized_cwd(session),
                prompt,
                &mut stats,
            )?;
        }
    }
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aj_ir::{AgentId, IrEvent};
    use aj_store::NewRule;

    fn setup() -> (Store, i64) {
        let store = Store::open_in_memory().unwrap();
        let events = vec![
            IrEvent::SessionMeta {
                cwd: Some("/nonexistent/work/app/src".into()),
                git_branch: None,
                agent_version: None,
                parent_session_id: None,
            },
            IrEvent::SessionTitle {
                title: "Paper correctness review".into(),
            },
            IrEvent::TurnStart {
                source_event_id: "u1".into(),
                timestamp: "2026-11-16T01:00:00Z".parse().unwrap(),
                user_prompt: "check the paper".into(),
            },
        ];
        let sid = store
            .ingest(&AgentId::CLAUDE, "s1", &events)
            .unwrap()
            .session_id;
        (store, sid)
    }

    fn second_session(store: &Store) -> i64 {
        store
            .ingest(
                &AgentId::CLAUDE,
                "s2",
                &[IrEvent::TurnStart {
                    source_event_id: "u2".into(),
                    timestamp: "2026-11-16T02:00:00Z".parse().unwrap(),
                    user_prompt: "Paper draft".into(),
                }],
            )
            .unwrap()
            .session_id
    }

    fn info(s: &SessionRow) -> Option<String> {
        s.detected_cwd.clone()
    }

    fn path_rule(auto_apply: bool) -> NewRule<'static> {
        NewRule {
            rule_type: "path_prefix",
            target_field: None,
            pattern: "/nonexistent/work/app",
            auto_apply,
        }
    }

    #[test]
    fn plain_rule_suggests_and_auto_rule_assigns() {
        let (store, sid) = setup();
        let pid = store.create_project("App", None).unwrap();
        let rule_id = store.add_rule(pid, &path_rule(false)).unwrap();

        let stats = evaluate_all(&store, &info).unwrap();
        assert_eq!(
            stats,
            EvaluateStats {
                evaluated: 1,
                new_assignments: 0,
                new_suggestions: 1
            }
        );
        // The same suggestion, still pending, is not new on the next run.
        assert_eq!(evaluate_all(&store, &info).unwrap().new_suggestions, 0);
        let s = store.session(sid).unwrap().unwrap();
        assert_eq!((s.project_id, s.suggested_project_id), (None, Some(pid)));
        assert_eq!(
            s.suggestion_reason.as_deref(),
            Some("directory /nonexistent/work/app")
        );

        store.set_rule_auto_apply(rule_id, true).unwrap();
        assert_eq!(evaluate_all(&store, &info).unwrap().new_assignments, 1);
        let s = store.session(sid).unwrap().unwrap();
        assert_eq!(
            (s.project_id, s.assignment_source),
            (Some(pid), AssignmentSource::Rule)
        );
        // Already assigned by the same rule: not new on the next run.
        assert_eq!(evaluate_all(&store, &info).unwrap().new_assignments, 0);

        // Once the rule is deleted, the assignment it caused is undone.
        store.delete_rule(rule_id).unwrap();
        evaluate_all(&store, &info).unwrap();
        let s = store.session(sid).unwrap().unwrap();
        assert_eq!((s.project_id, s.suggested_project_id), (None, None));
    }

    #[test]
    fn first_input_rules_skip_empty_turns_and_use_the_first_matchable_input_across_batches() {
        let store = Store::open_in_memory().unwrap();
        let pid = store.create_project("App", None).unwrap();
        store
            .add_rule(
                pid,
                &NewRule {
                    rule_type: "regex",
                    target_field: Some("first_prompt"),
                    pattern: "^target$",
                    auto_apply: true,
                },
            )
            .unwrap();
        for n in 0..67 {
            let prompts = match n {
                0 => ["", "", ""],
                1 => ["", "other", "target"],
                _ => ["", "target", "other"],
            };
            let events: Vec<_> = prompts
                .into_iter()
                .enumerate()
                .map(|(i, prompt)| IrEvent::TurnStart {
                    source_event_id: format!("event-{i}"),
                    timestamp: "2026-11-16T02:00:00Z".parse().unwrap(),
                    user_prompt: prompt.into(),
                })
                .collect();
            store
                .ingest(&AgentId::CLAUDE, &format!("session-{n}"), &events)
                .unwrap();
        }
        let stats = evaluate_all(&store, &info).unwrap();
        assert_eq!((stats.evaluated, stats.new_assignments), (67, 65));
        assert_eq!(evaluate_all(&store, &info).unwrap().new_assignments, 0);
    }

    #[test]
    fn returning_sessions_to_rules_uses_the_latest_rules_and_keeps_manual_choices() {
        let (store, sid) = setup();
        let other = second_session(&store);
        let pid = store.create_project("Paper", None).unwrap();
        store.assign_manual_batch(&[sid, other], None).unwrap();
        let rule = store
            .add_rule(
                pid,
                &NewRule {
                    rule_type: "regex",
                    target_field: Some("first_prompt"),
                    pattern: "paper",
                    auto_apply: false,
                },
            )
            .unwrap();
        store.clear_manual_batch(&[sid]).unwrap();
        let stats = evaluate_all(&store, &info).unwrap();
        assert_eq!((stats.evaluated, stats.new_suggestions), (1, 1));
        assert_eq!(
            store.session(other).unwrap().unwrap().assignment_source,
            AssignmentSource::Manual
        );
        store.set_rule_auto_apply(rule, true).unwrap();
        store.clear_manual_batch(&[sid, other]).unwrap();
        assert_eq!(evaluate_all(&store, &info).unwrap().new_assignments, 2);
        for id in [sid, other] {
            let s = store.session(id).unwrap().unwrap();
            assert_eq!((s.project_id, s.suggested_project_id), (Some(pid), None));
        }
    }

    #[test]
    fn a_shared_missing_directory_keeps_each_sessions_own_repository() {
        let (store, sid) = setup();
        let other = second_session(&store);
        store
            .set_session_git(sid, Some("/a"), Some("example.org/a/repo"))
            .unwrap();
        store
            .set_session_git(other, Some("/b"), Some("example.org/b/repo"))
            .unwrap();
        let project = store.create_project("B", None).unwrap();
        store
            .add_rule(
                project,
                &NewRule {
                    rule_type: "git_remote",
                    target_field: None,
                    pattern: "example.org/b/repo",
                    auto_apply: true,
                },
            )
            .unwrap();
        let stats = evaluate_all(&store, &|_| Some("/nonexistent/removed/root".into())).unwrap();
        assert_eq!(stats.new_assignments, 1);
        assert_eq!(store.session(sid).unwrap().unwrap().project_id, None);
        assert_eq!(
            store.session(other).unwrap().unwrap().project_id,
            Some(project)
        );
    }

    #[test]
    fn same_project_suggestions_still_update_source_and_reason() {
        let (store, sid) = setup();
        let pid = store.create_project("App", None).unwrap();
        store
            .set_suggestion(sid, Some((pid, SuggestionSource::Llm, "model")))
            .unwrap();
        store.add_rule(pid, &path_rule(false)).unwrap();
        assert_eq!(evaluate_all(&store, &info).unwrap().new_suggestions, 0);
        let s = store.session(sid).unwrap().unwrap();
        assert_eq!(s.suggestion_source, Some(SuggestionSource::Rule));
        assert_eq!(
            s.suggestion_reason.as_deref(),
            Some("directory /nonexistent/work/app")
        );
    }

    #[test]
    fn manual_assignment_and_llm_suggestion_survive_reevaluation() {
        let (store, sid) = setup();
        let app = store.create_project("App", None).unwrap();
        let paper = store.create_project("Paper", None).unwrap();

        // With no rule matching, the model's suggestion is kept.
        store
            .set_suggestion(
                sid,
                Some((paper, SuggestionSource::Llm, "content is a paper review")),
            )
            .unwrap();
        evaluate_all(&store, &info).unwrap();
        assert_eq!(
            store.session(sid).unwrap().unwrap().suggested_project_id,
            Some(paper)
        );

        // After a manual assignment, not even an auto-apply rule may change it.
        store.assign_manual(sid, Some(paper)).unwrap();
        store.add_rule(app, &path_rule(true)).unwrap();
        let stats = evaluate_all(&store, &info).unwrap();
        assert_eq!(stats.evaluated, 0);
        assert_eq!(store.session(sid).unwrap().unwrap().project_id, Some(paper));
    }

    #[test]
    fn archiving_pauses_rules_but_keeps_their_assignments() {
        let (mut store, sid) = setup();
        let pid = store.create_project("App", None).unwrap();
        let rule_id = store.add_rule(pid, &path_rule(true)).unwrap();
        evaluate_all(&store, &info).unwrap();

        // A session the rule already assigned stays with the archived project.
        store.set_project_archived(pid, true).unwrap();
        let stats = evaluate_all(&store, &info).unwrap();
        assert_eq!(stats.evaluated, 0);
        let s = store.session(sid).unwrap().unwrap();
        assert_eq!(
            (s.project_id, s.assignment_source),
            (Some(pid), AssignmentSource::Rule)
        );

        // A paused rule neither assigns nor suggests.
        store.set_rule_auto_apply(rule_id, false).unwrap();
        store.unassign_rule(sid).unwrap();
        evaluate_all(&store, &info).unwrap();
        let s = store.session(sid).unwrap().unwrap();
        assert_eq!((s.project_id, s.suggested_project_id), (None, None));

        // Restoring the project brings its rules back.
        store.set_project_archived(pid, false).unwrap();
        evaluate_all(&store, &info).unwrap();
        let s = store.session(sid).unwrap().unwrap();
        assert_eq!(s.suggested_project_id, Some(pid));
    }
}

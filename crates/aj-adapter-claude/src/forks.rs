//! Some forks rewrite session IDs but keep the original message UUIDs and timestamps.

use aj_adapter::{CopiedHistory, SourceFile};
use aj_ir::IrEvent;

pub(super) fn check(a: &SourceFile, b: &SourceFile) -> Option<CopiedHistory> {
    let (parent, child) = aj_adapter::older_first(a, b)?;
    let events = |file: &SourceFile| {
        let mut out = super::parse_range(file, 0, u64::MAX).ok()?;
        if out.error_count != 0 || out.new_offset != file.size {
            return None;
        }
        out.events.retain(|e| {
            !matches!(
                e,
                IrEvent::SessionMeta { .. }
                    | IrEvent::SessionTitle { .. }
                    | IrEvent::Unknown { .. }
            )
        });
        Some(out.events)
    };
    let openings = shared(&events(parent)?, &events(child)?);
    (!openings.is_empty()).then(|| CopiedHistory {
        child: child.source_session_id.clone(),
        openings,
        ..Default::default()
    })
}

fn shared(parent: &[IrEvent], child: &[IrEvent]) -> Vec<String> {
    let mut openings = Vec::new();
    let turns = |events: &[IrEvent]| {
        events
            .iter()
            .enumerate()
            .filter_map(|(i, e)| matches!(e, IrEvent::TurnStart { .. }).then_some(i))
            .chain([events.len()])
            .collect::<Vec<_>>()
    };
    for (a, b) in turns(parent).windows(2).zip(turns(child).windows(2)) {
        let left = &parent[a[0]..a[1]];
        let right = &child[b[0]..b[1]];
        if left != right || left.len() < 2 {
            break;
        }
        if let IrEvent::TurnStart {
            source_event_id, ..
        } = &left[0]
        {
            openings.push(source_event_id.clone());
        }
    }
    openings
}

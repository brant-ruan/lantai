-- A copy is evidence of a relationship, not another unit of active work.
CREATE TABLE shared_history (
    session_id INTEGER NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    source_event_id TEXT NOT NULL,
    original_turn_id INTEGER REFERENCES turns(id) ON DELETE RESTRICT,
    original_usage_id INTEGER REFERENCES token_usage(id) ON DELETE RESTRICT,
    events_json TEXT NOT NULL,
    PRIMARY KEY(session_id, source_event_id),
    CHECK ((original_turn_id IS NULL) <> (original_usage_id IS NULL))
);
CREATE INDEX shared_by_turn ON shared_history(original_turn_id);
CREATE INDEX shared_by_usage ON shared_history(original_usage_id);

-- Existing sessions may already have been consolidated by a pre-upgrade scan.
CREATE TABLE pending_history (
    session_id INTEGER PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE
);

-- A replay with changed content can reuse an opening ID. Once that event is
-- active again, a stale link must neither label it nor suppress later replays.
CREATE TRIGGER active_turn_supersedes_copy AFTER INSERT ON turns
BEGIN
    DELETE FROM shared_history WHERE session_id=NEW.session_id
        AND source_event_id=NEW.source_event_id AND original_turn_id IS NOT NULL;
END;
CREATE TRIGGER active_usage_supersedes_copy AFTER INSERT ON token_usage
BEGIN
    DELETE FROM shared_history WHERE session_id=NEW.session_id
        AND source_event_id=NEW.source_event_id AND original_usage_id IS NOT NULL;
END;

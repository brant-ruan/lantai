-- Category membership and icons for new and upgraded databases.
CREATE TABLE project_categories (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE,
    icon TEXT,
    sort_order INTEGER NOT NULL
);
ALTER TABLE logical_projects ADD COLUMN category_id INTEGER REFERENCES project_categories(id) ON DELETE SET NULL;
ALTER TABLE logical_projects ADD COLUMN icon TEXT;

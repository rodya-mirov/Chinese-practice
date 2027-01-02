-- The same as `reviews`, for constructions. `construction` is the id of one that is built into the
-- app, so there is no reference to it. `undone_reviews` names reviews of both tables.
CREATE TABLE construction_reviews (
    id TEXT PRIMARY KEY NOT NULL,
    construction TEXT NOT NULL,
    at TEXT NOT NULL,
    grade INTEGER CHECK (grade BETWEEN 1 AND 4),
    kind TEXT NOT NULL,
    interval_before_s INTEGER,
    interval_after_s INTEGER,
    ease REAL,
    took_ms INTEGER
) STRICT;
CREATE INDEX construction_reviews_by_construction ON construction_reviews (construction, at);

CREATE TABLE words (
    id INTEGER PRIMARY KEY,
    simplified TEXT NOT NULL UNIQUE CHECK (simplified <> ''),
    traditional TEXT NOT NULL,
    pinyin TEXT NOT NULL,
    meaning TEXT NOT NULL,
    ignored INTEGER NOT NULL DEFAULT 0 CHECK (ignored IN (0, 1))
) STRICT;
CREATE TABLE reviews (
    id TEXT PRIMARY KEY NOT NULL,
    word TEXT NOT NULL REFERENCES words (simplified),
    at TEXT NOT NULL,
    grade INTEGER CHECK (grade BETWEEN 1 AND 4),
    kind TEXT NOT NULL,
    interval_before_s INTEGER,
    interval_after_s INTEGER,
    ease REAL,
    took_ms INTEGER
) STRICT;
CREATE INDEX reviews_by_word ON reviews (word, at);
-- Words that aren't in the database are logged too, so there is no reference to it.
CREATE TABLE word_events (
    id TEXT PRIMARY KEY NOT NULL,
    word TEXT NOT NULL,
    at TEXT NOT NULL,
    message TEXT,
    kind TEXT NOT NULL
) STRICT;
CREATE INDEX word_events_by_word ON word_events (word, at);

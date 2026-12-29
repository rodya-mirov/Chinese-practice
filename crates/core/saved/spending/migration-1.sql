CREATE TABLE expenses (
    id INTEGER PRIMARY KEY,
    at TEXT NOT NULL,
    cost_usd REAL,
    model TEXT NOT NULL,
    action TEXT NOT NULL
) STRICT;

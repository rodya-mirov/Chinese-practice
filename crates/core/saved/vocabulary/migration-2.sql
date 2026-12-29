-- Each value is JSON.
CREATE TABLE settings (
    name TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT;
INSERT INTO settings VALUES
    ('recall', '0.9'),
    ('day_start', '4'),
    ('maximum_interval', '180'),
    ('parameters', '[]');

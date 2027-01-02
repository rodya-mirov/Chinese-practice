-- The constructions themselves, as `words` has the words. `construction` is the id that the reviews
-- have. The app fills this from its own list, and keeps the rows that are `built_in` like the list.
-- It never changes the others. All of them are practised, so `construction_choices` isn't used any
-- more.
CREATE TABLE constructions (
    id INTEGER PRIMARY KEY,
    construction TEXT NOT NULL UNIQUE CHECK (construction <> ''),
    pattern TEXT NOT NULL CHECK (pattern <> ''),
    pinyin TEXT NOT NULL,
    meaning TEXT NOT NULL,
    note TEXT NOT NULL,
    example TEXT NOT NULL,
    translation TEXT NOT NULL,
    built_in INTEGER NOT NULL DEFAULT 0 CHECK (built_in IN (0, 1)),
    ignored INTEGER NOT NULL DEFAULT 0 CHECK (ignored IN (0, 1))
) STRICT;

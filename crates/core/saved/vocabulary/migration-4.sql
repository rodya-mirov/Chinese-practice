-- Which constructions the user wants to practise. One that isn't here was never chosen. The
-- constructions themselves are built into the app, and these are their ids.
CREATE TABLE construction_choices (
    construction TEXT PRIMARY KEY NOT NULL,
    chosen INTEGER NOT NULL CHECK (chosen IN (0, 1))
) STRICT;

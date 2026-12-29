-- Reviews are never changed or removed. One that is named here counts for nothing.
-- There is no reference to it, because the two could arrive in either order from another device.
CREATE TABLE undone_reviews (
    review TEXT PRIMARY KEY NOT NULL,
    at TEXT NOT NULL
) STRICT;

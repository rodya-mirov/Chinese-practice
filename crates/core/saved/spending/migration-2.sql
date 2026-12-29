-- Until then only the app itself recorded anything.
ALTER TABLE expenses ADD COLUMN context TEXT NOT NULL DEFAULT 'actual usage';

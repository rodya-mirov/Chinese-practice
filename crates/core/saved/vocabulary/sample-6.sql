-- Rows as the app writes them, with every stored name.
INSERT INTO words (simplified, traditional, pinyin, meaning, ignored) VALUES
    ('长', '長', 'cháng / zhǎng', 'long; to grow (zhǎng)', 0),
    ('猫', '貓', 'māo', 'cat', 1);
INSERT INTO reviews (id, word, at, grade, kind, interval_before_s, interval_after_s, ease, took_ms) VALUES
    ('00000000-0000-4000-8000-000000000001', '长', '2026-12-26 10:00:00+00:00', 1, 'learning', NULL, 60, NULL, 1500),
    ('00000000-0000-4000-8000-000000000002', '长', '2026-12-26 11:00:00+00:00', 2, 'review', 60, 86400, 2.5, 2500),
    ('00000000-0000-4000-8000-000000000003', '长', '2026-12-26 12:00:00.250+00:00', 3, 'relearning', 86400, 172800, NULL, NULL),
    ('00000000-0000-4000-8000-000000000004', '长', '2026-12-26 13:00:00+00:00', 4, 'learning', NULL, NULL, NULL, NULL),
    ('00000000-0000-4000-8000-000000000005', '长', '2026-12-26 14:00:00+00:00', NULL, 'manual', NULL, NULL, NULL, NULL),
    ('00000000-0000-4000-8000-000000000010', '长', '2026-12-26 15:00:00+00:00', 1, 'review', 172800, 0, NULL, 3500);
INSERT INTO undone_reviews (review, at) VALUES
    ('00000000-0000-4000-8000-000000000010', '2026-12-26 15:00:05+00:00');
INSERT INTO word_events (id, word, at, message, kind) VALUES
    ('00000000-0000-4000-8000-000000000006', '囧', '2026-12-26 10:00:00+00:00', '00000000-0000-4000-8000-000000000009', 'seen'),
    ('00000000-0000-4000-8000-000000000007', '囧', '2026-12-26 11:00:00+00:00', '00000000-0000-4000-8000-000000000009', 'used'),
    ('00000000-0000-4000-8000-000000000008', '囧', '2026-12-26 12:00:00+00:00', NULL, 'looked_up');
-- Not the defaults, so that a setting that isn't found is noticed.
UPDATE settings SET value = '0.8' WHERE name = 'recall';
UPDATE settings SET value = '5' WHERE name = 'day_start';
UPDATE settings SET value = '90' WHERE name = 'maximum_interval';
UPDATE settings SET value = '[0.5,1.5]' WHERE name = 'parameters';
INSERT INTO construction_choices (construction, chosen) VALUES
    ('yibian-yibian', 1),
    ('jiushi-ye', 0);
INSERT INTO construction_reviews (id, construction, at, grade, kind, interval_before_s, interval_after_s, ease, took_ms) VALUES
    ('00000000-0000-4000-8000-000000000101', 'yibian-yibian', '2026-12-26 10:00:00+00:00', 1, 'learning', NULL, 60, NULL, 1500),
    ('00000000-0000-4000-8000-000000000102', 'yibian-yibian', '2026-12-26 11:00:00+00:00', 2, 'review', 60, 86400, 2.5, 2500),
    ('00000000-0000-4000-8000-000000000103', 'yibian-yibian', '2026-12-26 12:00:00.250+00:00', 3, 'relearning', 86400, 172800, NULL, NULL),
    ('00000000-0000-4000-8000-000000000104', 'yibian-yibian', '2026-12-26 13:00:00+00:00', 4, 'learning', NULL, NULL, NULL, NULL),
    ('00000000-0000-4000-8000-000000000105', 'yibian-yibian', '2026-12-26 14:00:00+00:00', NULL, 'manual', NULL, NULL, NULL, NULL),
    ('00000000-0000-4000-8000-000000000110', 'yibian-yibian', '2026-12-26 15:00:00+00:00', 1, 'review', 172800, 0, NULL, 3500);
INSERT INTO undone_reviews (review, at) VALUES
    ('00000000-0000-4000-8000-000000000110', '2026-12-26 15:00:05+00:00');
INSERT INTO constructions (construction, pattern, pinyin, meaning, note, example, translation, built_in, ignored) VALUES
    ('mine', '猫…狗…', 'māo … gǒu …', 'cat…, dog…', 'A note.', '猫来，狗去。', 'The cat comes, the dog goes.', 0, 1),
    ('yibian-yibian', '一边…一边…', 'yībiān … yībiān …', 'old words', 'old', 'old', 'old', 1, 1),
    ('no-longer-listed', '旧…旧…', 'jiù … jiù …', 'old', 'old', 'old', 'old', 1, 0);

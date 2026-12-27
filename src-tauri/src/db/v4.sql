-- 原有作答事实和 revision 保持原样。旧库没有复习样本，不能从重复作答反推到期复习。
ALTER TABLE attempts ADD COLUMN study_day TEXT;
ALTER TABLE attempts ADD COLUMN origin TEXT NOT NULL DEFAULT 'practice'
    CHECK (origin IN ('new', 'due', 'relearn', 'practice'));
ALTER TABLE attempts ADD COLUMN reasons INTEGER NOT NULL DEFAULT 0 CHECK (reasons BETWEEN 0 AND 31);
ALTER TABLE attempts ADD COLUMN prior_state TEXT CHECK (prior_state IS NULL OR json_valid(prior_state));

-- 升级时按本机时区一次性折算旧日期。之后每次交卷单独保存本地日，切换时区不重算历史。
UPDATE attempts SET study_day = date(answered_at / 1000, 'unixepoch', 'localtime'),
                    reasons = expression_marked * 16;
UPDATE attempts SET origin = 'new' WHERE rowid IN (SELECT min(rowid) FROM attempts GROUP BY question_id);
CREATE INDEX attempts_by_day ON attempts (study_day, question_id);
CREATE INDEX attempts_by_origin ON attempts (origin, study_day, question_id);

CREATE TABLE study_cards (
    question_id TEXT PRIMARY KEY NOT NULL,
    phase TEXT NOT NULL CHECK (phase IN ('learning', 'reviewing', 'relearning', 'mastered')),
    stage INTEGER NOT NULL CHECK (stage BETWEEN 0 AND 5),
    due TEXT,
    mastered_at INTEGER,
    reviewed_at INTEGER,
    incorrect INTEGER NOT NULL CHECK (incorrect IN (0, 1)),
    expression_due TEXT,
    expression_mastered_at INTEGER,
    knowledge_pinned INTEGER NOT NULL DEFAULT 0 CHECK (knowledge_pinned IN (0, 1)),
    expression_pinned INTEGER NOT NULL DEFAULT 0 CHECK (expression_pinned IN (0, 1)),
    CHECK ((phase = 'mastered') = (mastered_at IS NOT NULL)),
    CHECK ((phase = 'mastered') = (due IS NULL)),
    CHECK (expression_due IS NULL OR expression_mastered_at IS NULL)
);

-- 只继承明确的掌握和待练状态。其余按上次作答后的次日安排首次复习，不生成历史复习时间。
INSERT INTO study_cards (question_id, phase, stage, due, mastered_at, incorrect, expression_due,
                         expression_mastered_at)
SELECT a.question_id,
       CASE WHEN r.mastered_at IS NOT NULL THEN 'mastered'
            WHEN r.incorrect THEN 'relearning' ELSE 'learning' END,
       0,
       CASE WHEN r.mastered_at IS NULL THEN date(a.study_day, '+1 day') END,
       r.mastered_at,
       coalesce(r.incorrect, 0),
       CASE WHEN r.expression THEN date(a.study_day, '+1 day') END,
       CASE WHEN r.mastered_at IS NOT NULL AND EXISTS (
           SELECT 1 FROM attempts p WHERE p.question_id = a.question_id AND p.expression_marked = 1
       ) THEN r.mastered_at END
FROM attempts a LEFT JOIN reviews r ON r.question_id = a.question_id
WHERE a.rowid IN (SELECT max(rowid) FROM attempts GROUP BY question_id);

-- 阶段履历区分交卷、自评修正和手动决定，不把手动操作计作历史答题。
CREATE TABLE study_events (
    id INTEGER PRIMARY KEY,
    question_id TEXT NOT NULL,
    session_id TEXT NOT NULL REFERENCES attempts(session_id),
    occurred_at INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('answer', 'diagnose', 'knowledge', 'expression', 'master')),
    phase TEXT NOT NULL, stage INTEGER NOT NULL, due TEXT, mastered_at INTEGER,
    expression_due TEXT, expression_mastered_at INTEGER
);
CREATE INDEX study_events_by_question ON study_events (question_id, id);

CREATE TABLE local_values (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

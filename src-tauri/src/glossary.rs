use crate::study::Study;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

const MARKS: &str = "term-progress";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TermState {
    #[default]
    None,
    Pending,
    Mastered,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct Mark {
    pub favorite: bool,
    pub state: TermState,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Word {
    id: String,
    ja: String,
    kana: String,
    en: String,
    zh: String,
    definition_ja: String,
    example_ja: String,
    example_zh: String,
}

#[derive(Serialize)]
pub struct Term {
    #[serde(flatten, serialize_with = "serialize_word")]
    word: Arc<Word>,
    #[serde(flatten)]
    mark: Mark,
}

fn serialize_word<S: serde::Serializer>(word: &Word, serializer: S) -> Result<S::Ok, S::Error> {
    word.serialize(serializer)
}

pub struct Glossary {
    words: Vec<Arc<Word>>,
    marks: BTreeMap<String, Mark>,
}

impl Glossary {
    pub fn load(study: &Study) -> Result<Self, String> {
        let words: Vec<Word> =
            serde_json::from_str(include_str!("../../assets/japanese/terms.json"))
                .map_err(|_| "内置术语文件格式错误。")?;
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for word in &words {
            if !ids.insert(&word.id)
                || !names.insert(&word.ja)
                || [
                    &word.id,
                    &word.ja,
                    &word.kana,
                    &word.en,
                    &word.zh,
                    &word.definition_ja,
                    &word.example_ja,
                    &word.example_zh,
                ]
                .iter()
                .any(|v| v.trim().is_empty())
            {
                return Err("内置术语重复或缺字段。".into());
            }
        }
        let marks = match study.kv(MARKS).map_err(|e| e.to_string())? {
            Some(json) => {
                serde_json::from_str(&json).map_err(|_| "术语进度格式错误，已保留原记录。")?
            }
            None => BTreeMap::new(),
        };
        Ok(Self {
            words: words.into_iter().map(Arc::new).collect(),
            marks,
        })
    }

    pub fn terms(&self, only: Option<&[String]>) -> Vec<Term> {
        self.words
            .iter()
            .filter(|word| only.is_none_or(|ids| ids.contains(&word.id)))
            .map(|word| Term {
                word: word.clone(),
                mark: self.marks.get(&word.id).copied().unwrap_or_default(),
            })
            .collect()
    }

    pub fn update(&mut self, study: &mut Study, id: String, mark: Mark) -> Result<(), String> {
        if !self.words.iter().any(|word| word.id == id) {
            return Err("未找到术语。".into());
        }
        // 词条总量由内置词典约束。先写入 SQLite，提交成功后才替换窗口所见的状态。
        let mut next = self.marks.clone();
        if !mark.favorite && mark.state == TermState::None {
            next.remove(&id);
        } else {
            next.insert(id, mark);
        }
        let value = serde_json::to_string(&next).map_err(|e| e.to_string())?;
        study.set_kv(MARKS, &value).map_err(|e| e.to_string())?;
        self.marks = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorite_and_mastery_are_independent_of_attempts_and_survive_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("terms.sqlite3");
        let mut study = Study::open(&path).unwrap();
        let mut glossary = Glossary::load(&study).unwrap();
        let id = glossary.words[0].id.clone();
        assert!(glossary
            .update(&mut study, "unknown".into(), Mark::default())
            .is_err());
        glossary
            .update(
                &mut study,
                id.clone(),
                Mark {
                    favorite: true,
                    state: TermState::Pending,
                },
            )
            .unwrap();
        glossary
            .update(
                &mut study,
                id.clone(),
                Mark {
                    favorite: true,
                    state: TermState::Mastered,
                },
            )
            .unwrap();
        drop(study);
        let study = Study::open(&path).unwrap();
        let saved = Glossary::load(&study).unwrap();
        let result = serde_json::to_value(saved.terms(Some(&[id]))).unwrap();
        assert_eq!(result.as_array().unwrap().len(), 1);
        assert_eq!(result[0]["favorite"], true);
        assert_eq!(result[0]["state"], "mastered");
        assert!(result[0]["definitionJa"].is_string());
        assert_eq!(study.learning().unwrap().metrics.attempts, 0);
    }

    #[test]
    fn all_references_resolve_and_no_terms_are_orphaned() {
        let study = Study::open(std::path::Path::new(":memory:")).unwrap();
        let glossary = Glossary::load(&study).unwrap();
        let ids: HashSet<_> = glossary.words.iter().map(|w| w.id.clone()).collect();
        let mut seen = HashSet::new();
        for card in study.learning().unwrap().cards {
            assert!(!card.question.term_ids.is_empty());
            for id in card.question.term_ids {
                assert!(ids.contains(&id));
                seen.insert(id);
            }
        }
        assert_eq!(ids, seen);
        assert!(ids.len() >= 100);
    }
}

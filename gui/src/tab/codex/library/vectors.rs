// theme-lint: 0
use super::*;
use sha2::{Digest, Sha256};
use std::sync::Arc;

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Model {
    pub name: String,
    words: HashMap<String, Vec<f32>>,
    width: usize,
}
fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm.is_finite() && norm > 0. {
        for x in &mut v {
            *x /= norm;
        }
    } else {
        v.fill(0.);
    }
    v
}
impl Model {
    pub(crate) fn parse(name: String, bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 2097152 {
            return None;
        }
        let mut lines = std::str::from_utf8(bytes).ok()?.lines();
        let mut head = lines.next()?.split_whitespace();
        let n = head.next()?.parse::<usize>().ok()?;
        let width = head.next()?.parse::<usize>().ok()?;
        if !(1..=20000).contains(&n)
            || !(2..=1024).contains(&width)
            || n * width > 350000
            || head.next().is_some()
        {
            return None;
        }
        let mut words = HashMap::new();
        for line in lines {
            let mut it = line.split_whitespace();
            let key = it.next()?.to_lowercase();
            let row = it
                .take(width + 1)
                .map(str::parse::<f32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            if row.len() != width
                || key.len() > 128
                || row.iter().any(|x| !x.is_finite() || x.abs() > 1e6)
                || words.insert(key, unit(row)).is_some()
            {
                return None;
            }
        }
        (words.len() == n).then_some(Self { name, words, width })
    }
    fn encode(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0.; self.width.clamp(256, 1024)];
        let mut emit = |w: &str| {
            if let Some(row) = self.words.get(w) {
                for (a, b) in v.iter_mut().zip(row) {
                    *a += *b * 2.;
                }
            } else if self.words.is_empty() {
                let h = gram(w.as_bytes()) as usize;
                v[h % 256] += if h & 256 == 0 { 1. } else { -1. };
            }
        };
        for w in text
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|w| !w.is_empty())
        {
            emit(w);
            if !w.is_ascii() {
                let c: Vec<_> = w.chars().collect();
                for p in c.windows(2) {
                    if c.len() > 2 {
                        emit(&p.iter().collect::<String>());
                    }
                }
                for a in c {
                    emit(&a.to_string());
                }
            }
        }
        unit(v)
    }
}
pub(super) type Map = HashMap<[u8; 32], Arc<Vec<f32>>>;
impl Index {
    pub(crate) fn refresh(
        docs: Vec<(String, String)>,
        model: Model,
        old: Option<Arc<Self>>,
    ) -> Self {
        let mut index = Self {
            model,
            ..Default::default()
        };
        if let Some(old) = old {
            index.cache.clone_from(&old.cache);
        }
        index.populate(docs);
        let keep: HashSet<_> = index.chunks.iter().map(|c| c.key).collect();
        index.cache.retain(|k, _| keep.contains(k));
        index
    }
    pub(crate) fn counts(&self) -> (usize, usize) {
        (self.chunks.len(), self.reused)
    }
    pub(super) fn embed(&mut self, text: &str) -> [u8; 32] {
        let key: [u8; 32] = Sha256::digest(text.as_bytes()).into();
        if self.cache.contains_key(&key) {
            self.reused += 1;
        }
        self.cache
            .entry(key)
            .or_insert_with(|| Arc::new(self.model.encode(text)));
        key
    }
    pub(super) fn nearest(&self, q: &str) -> Vec<(usize, usize)> {
        let v = self.model.encode(&q.to_lowercase());
        let mut found: Vec<_> = self
            .chunks
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let sim: f32 = self.cache[&c.key].iter().zip(&v).map(|(a, b)| a * b).sum();
                (sim > 0.24).then_some((i, (sim * 120.) as usize))
            })
            .collect();
        found.sort_by_key(|&(i, s)| (std::cmp::Reverse(s), i));
        found.truncate(6);
        found
    }
}
#[test]
fn semantic_retrieval_reuses_unchanged_chunks() {
    let model = Model::parse("demo".into(), b"3 2\nsum 1 0\nadd 1 0\nother 0 1").unwrap();
    let docs = vec![("api".into(), "sum".into())];
    let a = Index::refresh(docs.clone(), model.clone(), None);
    assert!(a.retrieve("add", "").contains("sum"));
    let b = Index::refresh(docs, model, Some(Arc::new(a)));
    assert_eq!(b.counts(), (1, 1));
    assert!(Model::parse("x".into(), b"1 2\na 0 NaN").is_none());
}

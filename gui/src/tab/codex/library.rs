// theme-lint: 0
//! Local retrieval with short, overlapping search terms and line-level citations.
use std::collections::{HashMap, HashSet};

mod vectors;
pub(crate) use vectors::Model;
struct Chunk {
    key: [u8; 32],
    doc: usize,
    first: usize,
    lines: String,
    folded: String,
}
#[derive(Default)]
pub(crate) struct Index {
    model: Model,
    cache: vectors::Map,
    reused: usize,
    names: Vec<String>,
    chunks: Vec<Chunk>,
    postings: HashMap<u16, Vec<u32>>,
}
fn gram(s: &[u8]) -> u16 {
    s.iter()
        .fold(17u16, |h, b| h.wrapping_mul(257).wrapping_add(*b as u16))
}
impl Index {
    #[cfg(test)]
    pub(crate) fn build(docs: Vec<(String, String)>) -> Self {
        Self::refresh(docs, Model::default(), None)
    }
    fn populate(&mut self, docs: Vec<(String, String)>) {
        let index = self;
        for (doc, (name, body)) in docs.into_iter().enumerate() {
            index.names.push(name);
            let mut buf = String::new();
            let mut first = 1;
            for (n, line) in body.lines().enumerate() {
                if !buf.is_empty() && buf.len() + line.len() > 1400 {
                    index.add(doc, first, std::mem::take(&mut buf));
                    first = n + 1;
                }
                buf.push_str(line);
                buf.push('\n');
            }
            if !buf.is_empty() {
                index.add(doc, first, buf);
            }
        }
    }
    fn add(&mut self, doc: usize, first: usize, lines: String) {
        let folded = lines.to_lowercase();
        let pos = self.chunks.len() as u32;
        for bytes in folded.as_bytes().windows(3) {
            let set = self.postings.entry(gram(bytes)).or_default();
            if set.last() != Some(&pos) {
                set.push(pos);
            }
        }
        let key = self.embed(&folded);
        self.chunks.push(Chunk {
            key,
            doc,
            first,
            lines,
            folded,
        });
    }
    fn candidates(&self, q: &str) -> Vec<usize> {
        if q.len() < 3 {
            return (0..self.chunks.len()).collect();
        }
        let mut best: Option<&Vec<u32>> = None;
        for bytes in q.as_bytes().windows(3) {
            let Some(post) = self.postings.get(&gram(bytes)) else {
                return vec![];
            };
            if best.is_none_or(|p| post.len() < p.len()) {
                best = Some(post);
            }
        }
        best.into_iter().flatten().map(|i| *i as usize).collect()
    }
    fn cite(&self, c: &Chunk, n: usize, line: &str, term: &str) -> String {
        let from = line.floor_char_boundary(
            line.to_lowercase()
                .find(term)
                .unwrap_or(0)
                .saturating_sub(120)
                .min(line.len()),
        );
        format!(
            "[{} L{}] {}{}",
            self.names[c.doc],
            c.first + n,
            if from > 0 { "…" } else { "" },
            line[from..].chars().take(800).collect::<String>()
        )
    }
    pub(crate) fn search(&self, query: &str) -> Vec<Vec<String>> {
        let q = query.to_lowercase();
        let terms: Vec<_> = q.split_whitespace().collect();
        let mut hits = vec![vec![]; self.names.len()];
        let longest = terms
            .iter()
            .max_by_key(|t| t.len())
            .copied()
            .unwrap_or_default();
        let limit = if terms.is_empty() { 2 } else { 12 };
        for i in self.candidates(longest) {
            let c = &self.chunks[i];
            if hits[c.doc].len() >= limit || !terms.iter().all(|t| c.folded.contains(t)) {
                continue;
            }
            for (n, line) in c.lines.lines().enumerate() {
                let lower = line.to_lowercase();
                if !line.trim().is_empty() && terms.iter().all(|t| lower.contains(t)) {
                    hits[c.doc].push(self.cite(c, n, line, longest));
                    if hits[c.doc].len() == limit {
                        break;
                    }
                }
            }
        }
        if !self.model.name.is_empty() && !q.is_empty() {
            for (i, _) in self.nearest(&q) {
                let c = &self.chunks[i];
                let line = self.cite(c, 0, c.lines.lines().next().unwrap_or_default(), "");
                if hits[c.doc].len() < limit && !hits[c.doc].contains(&line) {
                    hits[c.doc].push(line);
                }
            }
        }
        hits
    }
    pub(crate) fn retrieve(&self, question: &str, code: &str) -> String {
        let mut scores = HashMap::<usize, usize>::new();
        let mut terms = Vec::new();
        let mut seen = HashSet::new();
        for (body, weight) in [(question, 5usize), (code, 1)] {
            for w in body
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .filter(|s| s.len() >= 3 && s.len() <= 128)
                .take(32)
            {
                let mut tokens = vec![w.to_lowercase()];
                if !w.is_ascii() {
                    let chars: Vec<_> = w.chars().collect();
                    tokens.extend(chars.windows(2).map(|v| v.iter().collect()));
                }
                for token in tokens {
                    if !seen.insert(token.clone()) || terms.len() >= 64 {
                        continue;
                    }
                    let candidates = self.candidates(&token);
                    let bonus = weight * (1 + 100 / (1 + candidates.len()));
                    for i in candidates {
                        if self.chunks[i].folded.contains(&token) {
                            *scores.entry(i).or_default() += bonus;
                        }
                    }
                    terms.push((token, bonus));
                }
            }
        }
        for (i, score) in self.nearest(if question.trim().is_empty() {
            code
        } else {
            question
        }) {
            *scores.entry(i).or_default() += score;
        }
        let mut ranked: Vec<_> = scores.into_iter().collect();
        ranked.sort_by_key(|(i, s)| (std::cmp::Reverse(*s), *i));
        let mut result = vec![];
        for (i, _) in ranked.into_iter().take(4) {
            let c = &self.chunks[i];
            let mut best = (0, 0, "", "");
            for (n, line) in c.lines.lines().enumerate() {
                let l = line.to_lowercase();
                let mut score = 0;
                let mut hit = "";
                for (t, b) in &terms {
                    if l.contains(t) {
                        score += b;
                        if hit.is_empty() {
                            hit = t;
                        }
                    }
                }
                if score > best.0 {
                    best = (score, n, line, hit);
                }
            }
            if best.0 == 0 {
                result.push(self.cite(c, 0, c.lines.lines().next().unwrap_or_default(), ""));
            } else {
                result.push(self.cite(c, best.1, best.2, best.3));
            }
        }
        result.join("\n").chars().take(4000).collect()
    }
}
#[test]
fn rank_and_cite_cjk_and_latin() {
    let i = Index::build(vec![(
        "test.md".into(),
        "header\n返回值 ABI add_seven\n".into(),
    )]);
    assert_eq!(
        i.search("ABI 返回")[0][0],
        "[test.md L2] 返回值 ABI add_seven"
    );
    assert!(
        i.retrieve("这个返回值是什么", "add_seven")
            .contains("test.md L2")
    );
    assert!(i.retrieve("nothing", "").is_empty());
}

// theme-lint: 0
use super::*;

// Keep a single page, even when the function has thousands of rows.
#[derive(Default)]
pub(super) struct Pages {
    pub index: usize,
    pub wanted: usize,
    pub text: String,
    pub address: Option<u64>,
    pub used: usize,
    pub collect: bool,
    pub parts: Vec<(String, Option<u64>)>,
    pub more: bool,
}
impl Pages {
    fn push(&mut self, mut s: &str, addr: Option<u64>) {
        while !s.is_empty() {
            let n = s.floor_char_boundary(CODE_LIMIT - self.used);
            if n == 0 {
                self.index += 1;
                self.used = 0;
                continue;
            }
            if self.collect && self.index < 24 {
                self.parts.resize_with(self.index + 1, Default::default);
                let p = &mut self.parts[self.index];
                p.0.push_str(&s[..n]);
                p.1 = p.1.or(addr);
            }
            if self.index == self.wanted {
                self.text.push_str(&s[..n]);
                if self.address.is_none() {
                    self.address = addr;
                }
            }
            self.used += n;
            s = &s[n..];
        }
    }
    pub fn row(&mut self, row: &str, addr: Option<u64>, scan: bool) -> bool {
        if self.used > 0 {
            self.push("\n", None);
        }
        if self.used > 0 && row.len() <= CODE_LIMIT && row.len() > CODE_LIMIT - self.used {
            self.index += 1;
            self.used = 0;
        }
        self.push(row, addr);
        self.more = self.index > 0;
        scan || !self.more
    }
}
#[test]
fn segments_preserve_lines_utf8_and_addresses() {
    let big = "中".repeat(4100);
    let mut merged = String::new();
    for wanted in 0..3 {
        let mut p = Pages {
            wanted,
            ..Default::default()
        };
        p.row("abc", Some(1), true);
        p.row(&big, Some(2), true);
        assert_eq!(p.address, Some(if wanted == 0 { 1 } else { 2 }));
        assert!(p.text.len() <= CODE_LIMIT);
        merged.push_str(&p.text);
    }
    assert_eq!(merged, format!("abc\n{big}"));
}

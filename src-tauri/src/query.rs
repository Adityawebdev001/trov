use chrono::{Duration, Local, TimeZone};
use regex::{Regex, RegexBuilder};

use crate::types::FileEntry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeFilter {
    File,
    Dir,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SizeOp {
    Gt(u64),
    Gte(u64),
    Lt(u64),
    Lte(u64),
    Eq(u64),
}

#[derive(Debug, Clone)]
pub enum TermKind {
    NameOrPath(String),
    PathOnly(String),
    Regex(Regex),
}

#[derive(Debug, Clone)]
pub struct QueryTerm {
    pub negated: bool,
    pub kind: TermKind,
}

#[derive(Debug, Clone)]
pub struct ParsedQuery {
    pub terms: Vec<QueryTerm>,
    pub extensions: Vec<String>,
    pub excluded_extensions: Vec<String>,
    pub type_filter: Option<TypeFilter>,
    pub size_filters: Vec<SizeOp>,
    pub min_modified: Option<i64>,
    pub max_modified: Option<i64>,
    pub content_needle: Option<String>,
    pub match_case: bool,
    pub raw_search_tokens: Vec<String>,
    pub highlight_terms: Vec<String>,
}

fn contains_icase(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle_lower.is_ascii() {
        let nb = needle_lower.as_bytes();
        let hb = haystack.as_bytes();
        if nb.len() > hb.len() {
            return false;
        }
        return hb.windows(nb.len()).any(|w| w.eq_ignore_ascii_case(nb));
    }
    haystack.to_lowercase().contains(needle_lower)
}

fn starts_with_icase(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle_lower.is_ascii() {
        let nb = needle_lower.as_bytes();
        let hb = haystack.as_bytes();
        return hb.len() >= nb.len() && hb[..nb.len()].eq_ignore_ascii_case(nb);
    }
    haystack.to_lowercase().starts_with(needle_lower)
}

fn eq_icase(haystack: &str, needle_lower: &str) -> bool {
    if haystack.is_ascii() && needle_lower.is_ascii() {
        return haystack.eq_ignore_ascii_case(needle_lower);
    }
    haystack.to_lowercase() == needle_lower
}

fn tokenize(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut in_regex = false;
    let mut escaped = false;

    for ch in input.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && in_regex {
            current.push(ch);
            escaped = true;
            continue;
        }
        if ch == '"' && !in_regex {
            in_quotes = !in_quotes;
            continue;
        }
        if ch == '/' && !in_quotes && (current.is_empty() || current == "-" || current == "!" || in_regex) {
            current.push(ch);
            in_regex = !in_regex;
            continue;
        }
        if ch.is_whitespace() && !in_quotes && !in_regex {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn parse_size_bytes(raw: &str) -> Option<u64> {
    let s = raw.trim().to_ascii_lowercase();
    if s == "empty" {
        return Some(0);
    }
    let split_idx = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let num_part = &s[..split_idx];
    let unit_part = s[split_idx..].trim();
    let num: f64 = num_part.parse().ok()?;
    let mult: f64 = match unit_part {
        "" | "b" => 1.0,
        "k" | "kb" | "kib" => 1024.0,
        "m" | "mb" | "mib" => 1024.0 * 1024.0,
        "g" | "gb" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((num * mult).max(0.0) as u64)
}

fn parse_size_filter(val: &str) -> Option<SizeOp> {
    let v = val.trim();
    if v.eq_ignore_ascii_case("empty") {
        return Some(SizeOp::Eq(0));
    }
    if let Some(rest) = v.strip_prefix(">=") {
        return parse_size_bytes(rest).map(SizeOp::Gte);
    }
    if let Some(rest) = v.strip_prefix("<=") {
        return parse_size_bytes(rest).map(SizeOp::Lte);
    }
    if let Some(rest) = v.strip_prefix('>') {
        return parse_size_bytes(rest).map(SizeOp::Gt);
    }
    if let Some(rest) = v.strip_prefix('<') {
        return parse_size_bytes(rest).map(SizeOp::Lt);
    }
    if let Some(rest) = v.strip_prefix('=') {
        return parse_size_bytes(rest).map(SizeOp::Eq);
    }
    parse_size_bytes(v).map(SizeOp::Gte)
}

fn parse_date_filter(val: &str) -> (Option<i64>, Option<i64>) {
    let now = Local::now();
    let today_start = now
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .and_then(|dt| Local.from_local_datetime(&dt).single())
        .map(|dt| dt.timestamp())
        .unwrap_or_else(|| now.timestamp() - 86_400);

    let lower = val.trim().to_ascii_lowercase();
    match lower.as_str() {
        "today" => (Some(today_start), None),
        "yesterday" => (Some(today_start - 86_400), Some(today_start)),
        "week" | "thisweek" | "7d" => (Some((now - Duration::days(7)).timestamp()), None),
        "month" | "thismonth" | "30d" => (Some((now - Duration::days(30)).timestamp()), None),
        "year" | "thisyear" | "365d" => (Some((now - Duration::days(365)).timestamp()), None),
        _ => {
            if let Some(days_str) = lower.strip_suffix('d') {
                if let Ok(days) = days_str.parse::<i64>() {
                    return (Some((now - Duration::days(days)).timestamp()), None);
                }
            }
            if let Some(hours_str) = lower.strip_suffix('h') {
                if let Ok(hours) = hours_str.parse::<i64>() {
                    return (Some((now - Duration::hours(hours)).timestamp()), None);
                }
            }
            (None, None)
        }
    }
}

pub fn parse_query(input: &str, match_case: bool, use_regex: bool) -> ParsedQuery {
    let tokens = tokenize(input);
    let mut parsed = ParsedQuery {
        terms: Vec::new(),
        extensions: Vec::new(),
        excluded_extensions: Vec::new(),
        type_filter: None,
        size_filters: Vec::new(),
        min_modified: None,
        max_modified: None,
        content_needle: None,
        match_case,
        raw_search_tokens: Vec::new(),
        highlight_terms: Vec::new(),
    };

    for token in tokens {
        let (negated, rest) = if let Some(r) = token.strip_prefix('-') {
            if r.is_empty() {
                continue;
            }
            (true, r)
        } else if let Some(r) = token.strip_prefix('!') {
            if r.is_empty() {
                continue;
            }
            (true, r)
        } else {
            (false, token.as_str())
        };

        let lower_rest = rest.to_ascii_lowercase();

        if let Some(ext_list) = lower_rest.strip_prefix("ext:") {
            for ext in ext_list
                .split(',')
                .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
            {
                if !ext.is_empty() {
                    if negated {
                        parsed.excluded_extensions.push(ext);
                    } else {
                        parsed.extensions.push(ext);
                    }
                }
            }
            continue;
        }

        if let Some(kind_val) = lower_rest.strip_prefix("type:") {
            match kind_val.to_ascii_lowercase().as_str() {
                "dir" | "folder" | "folders" => {
                    parsed.type_filter = Some(if negated {
                        TypeFilter::File
                    } else {
                        TypeFilter::Dir
                    });
                }
                "file" | "files" => {
                    parsed.type_filter = Some(if negated {
                        TypeFilter::Dir
                    } else {
                        TypeFilter::File
                    });
                }
                _ => {}
            }
            continue;
        }

        if rest.eq_ignore_ascii_case("folder:") || rest.eq_ignore_ascii_case("dir:") {
            parsed.type_filter = Some(if negated {
                TypeFilter::File
            } else {
                TypeFilter::Dir
            });
            continue;
        }
        if rest.eq_ignore_ascii_case("file:") {
            parsed.type_filter = Some(if negated {
                TypeFilter::Dir
            } else {
                TypeFilter::File
            });
            continue;
        }

        if let Some(size_val) = lower_rest.strip_prefix("size:") {
            if let Some(op) = parse_size_filter(size_val) {
                parsed.size_filters.push(op);
            }
            continue;
        }

        if let Some(dm_val) = lower_rest.strip_prefix("dm:") {
            let (min_m, max_m) = parse_date_filter(dm_val);
            if min_m.is_some() {
                parsed.min_modified = min_m;
            }
            if max_m.is_some() {
                parsed.max_modified = max_m;
            }
            continue;
        }

        if lower_rest.starts_with("content:") {
            let content_val = &rest["content:".len()..];
            if !content_val.is_empty() && !negated {
                parsed.highlight_terms.push(content_val.to_string());
                parsed.content_needle = Some(if match_case {
                    content_val.to_string()
                } else {
                    content_val.to_lowercase()
                });
            }
            continue;
        }

        if lower_rest.starts_with("path:") {
            let path_val = &rest["path:".len()..];
            if !path_val.is_empty() {
                let needle = if match_case {
                    path_val.to_string()
                } else {
                    path_val.to_lowercase()
                };
                if !negated {
                    parsed.raw_search_tokens.push(path_val.to_string());
                }
                parsed.terms.push(QueryTerm {
                    negated,
                    kind: TermKind::PathOnly(needle),
                });
            }
            continue;
        }

        if (rest.starts_with('/') && rest.ends_with('/') && rest.len() > 2) || use_regex {
            let pattern = if rest.starts_with('/') && rest.ends_with('/') && rest.len() > 2 {
                &rest[1..rest.len() - 1]
            } else {
                rest
            };
            if let Ok(re) = RegexBuilder::new(pattern)
                .case_insensitive(!match_case)
                .build()
            {
                if !negated {
                    parsed.raw_search_tokens.push(pattern.to_string());
                }
                parsed.terms.push(QueryTerm {
                    negated,
                    kind: TermKind::Regex(re),
                });
                continue;
            }
        }

        let needle = if match_case {
            rest.to_string()
        } else {
            rest.to_lowercase()
        };
        if !negated {
            parsed.raw_search_tokens.push(rest.to_string());
            parsed.highlight_terms.push(rest.to_string());
        }
        parsed.terms.push(QueryTerm {
            negated,
            kind: TermKind::NameOrPath(needle),
        });
    }

    parsed
}

impl ParsedQuery {
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
            && self.extensions.is_empty()
            && self.excluded_extensions.is_empty()
            && self.type_filter.is_none()
            && self.size_filters.is_empty()
            && self.min_modified.is_none()
            && self.max_modified.is_none()
            && self.content_needle.is_none()
    }

    pub fn matches_file_content(path: &str, needle: &str, match_case: bool) -> bool {
        use std::io::Read;
        let Ok(file) = std::fs::File::open(path) else {
            return false;
        };
        let mut buf = Vec::with_capacity(64 * 1024);
        if file.take(1024 * 1024).read_to_end(&mut buf).is_err() {
            return false;
        }
        if buf.iter().take(512).any(|&b| b == 0) {
            return false;
        }
        let text = String::from_utf8_lossy(&buf);
        if match_case {
            text.contains(needle)
        } else {
            contains_icase(&text, needle)
        }
    }

    pub fn match_score(&self, entry: &FileEntry) -> Option<i64> {
        if let Some(tf) = &self.type_filter {
            match tf {
                TypeFilter::Dir if !entry.is_dir => return None,
                TypeFilter::File if entry.is_dir => return None,
                _ => {}
            }
        }

        if !self.extensions.is_empty() {
            let ext = entry.ext();
            if entry.is_dir || !self.extensions.iter().any(|e| ext.eq_ignore_ascii_case(e)) {
                return None;
            }
        }

        if !self.excluded_extensions.is_empty() {
            let ext = entry.ext();
            if self
                .excluded_extensions
                .iter()
                .any(|e| ext.eq_ignore_ascii_case(e))
            {
                return None;
            }
        }

        for sf in &self.size_filters {
            if entry.is_dir {
                return None;
            }
            let ok = match sf {
                SizeOp::Gt(v) => entry.size > *v,
                SizeOp::Gte(v) => entry.size >= *v,
                SizeOp::Lt(v) => entry.size < *v,
                SizeOp::Lte(v) => entry.size <= *v,
                SizeOp::Eq(v) => entry.size == *v,
            };
            if !ok {
                return None;
            }
        }

        if let Some(min_m) = self.min_modified {
            if entry.modified < min_m {
                return None;
            }
        }
        if let Some(max_m) = self.max_modified {
            if entry.modified >= max_m {
                return None;
            }
        }

        let name = entry.name();
        let path = entry.path.as_str();
        let mut score: i64 = 0;

        for term in &self.terms {
            let (matched, term_bonus) = match &term.kind {
                TermKind::NameOrPath(needle) => {
                    if self.match_case {
                        if name == needle {
                            (true, 120)
                        } else if name.starts_with(needle) {
                            (true, 80)
                        } else if name.contains(needle) {
                            (true, 45)
                        } else if path.contains(needle) {
                            (true, 10)
                        } else {
                            (false, 0)
                        }
                    } else if eq_icase(name, needle) {
                        (true, 120)
                    } else if starts_with_icase(name, needle) {
                        (true, 80)
                    } else if contains_icase(name, needle) {
                        (true, 45)
                    } else if contains_icase(path, needle) {
                        (true, 10)
                    } else {
                        (false, 0)
                    }
                }
                TermKind::PathOnly(needle) => {
                    let ok = if self.match_case {
                        path.contains(needle)
                    } else {
                        contains_icase(path, needle)
                    };
                    (ok, 20)
                }
                TermKind::Regex(re) => {
                    if re.is_match(name) {
                        (true, 60)
                    } else if re.is_match(path) {
                        (true, 15)
                    } else {
                        (false, 0)
                    }
                }
            };

            if term.negated {
                if matched {
                    return None;
                }
            } else {
                if !matched {
                    return None;
                }
                score += term_bonus;
            }
        }

        if entry.is_dir {
            score += 5;
        }
        score -= (name.len().min(80)) as i64 / 8;
        Some(score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(path: &str, size: u64, is_dir: bool) -> FileEntry {
        FileEntry::from_parts(path.to_string(), size, Local::now().timestamp(), is_dir)
    }

    #[test]
    fn parses_extensions_and_negations() {
        let q = parse_query("invoice ext:pdf,docx -draft", false, false);
        let good = make_entry("/home/user/docs/invoice_2026.PDF", 2048, false);
        let bad_ext = make_entry("/home/user/docs/invoice_2026.txt", 2048, false);
        let bad_neg = make_entry("/home/user/docs/invoice_draft.pdf", 2048, false);

        assert!(q.match_score(&good).is_some());
        assert!(q.match_score(&bad_ext).is_none());
        assert!(q.match_score(&bad_neg).is_none());
    }

    #[test]
    fn parses_size_and_type_filters() {
        let q = parse_query("type:file size:>1mb path:projects", false, false);
        let big = make_entry("/home/user/projects/bundle.tar.gz", 2_000_000, false);
        let small = make_entry("/home/user/projects/readme.md", 500, false);
        let dir = make_entry("/home/user/projects/dist", 0, true);

        assert!(q.match_score(&big).is_some());
        assert!(q.match_score(&small).is_none());
        assert!(q.match_score(&dir).is_none());
    }

    #[test]
    fn parses_regex_and_quoted_phrase() {
        let q = parse_query(r#""annual report" /^annual.*\.pdf$/"#, false, false);
        let match_ok = make_entry("/home/user/annual report 2026.pdf", 1024, false);
        let no_match = make_entry("/home/user/monthly report 2026.pdf", 1024, false);

        assert!(q.match_score(&match_ok).is_some());
        assert!(q.match_score(&no_match).is_none());
    }

    #[test]
    fn parses_case_insensitive_prefixes_and_content_highlights() {
        let q = parse_query("EXT:PDF,MD PATH:Projects TYPE:File CONTENT:TODO", false, false);
        let ok = make_entry("/home/user/Projects/notes.md", 128, false);
        let bad_ext = make_entry("/home/user/Projects/notes.txt", 128, false);
        let bad_dir = make_entry("/home/user/Projects/notes.md", 0, true);

        assert!(q.match_score(&ok).is_some());
        assert!(q.match_score(&bad_ext).is_none());
        assert!(q.match_score(&bad_dir).is_none());
        assert_eq!(q.content_needle.as_deref(), Some("todo"));
        assert!(q.highlight_terms.contains(&"TODO".to_string()));
    }

    #[test]
    fn parses_size_operators_and_date_filters() {
        let q = parse_query("size:>=1kb size:<2mb dm:today", false, false);
        let mid = make_entry("/home/user/file.bin", 4096, false);
        let too_small = make_entry("/home/user/tiny.bin", 512, false);
        let too_big = make_entry("/home/user/huge.bin", 5_000_000, false);
        let old = FileEntry::from_parts("/home/user/old.bin".to_string(), 4096, 946_684_800, false);

        assert!(q.match_score(&mid).is_some());
        assert!(q.match_score(&too_small).is_none());
        assert!(q.match_score(&too_big).is_none());
        assert!(q.match_score(&old).is_none());

        let q7 = parse_query("dm:7d", false, false);
        assert!(q7.match_score(&mid).is_some());
        assert!(q7.match_score(&old).is_none());
    }
}

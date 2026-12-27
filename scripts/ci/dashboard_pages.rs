use std::{
    fs,
    path::{Path, PathBuf},
};

const ROOT: &str = "apps/admin/src/app/(routes)/(dashboard)";

fn discover(dir: &Path, pages: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            discover(&entry.path(), pages);
        } else if entry.file_name() == "page.tsx" {
            pages.push(entry.path());
        }
    }
}

fn pages() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    discover(Path::new(ROOT), &mut paths);
    paths.sort();
    assert!(paths.len() >= 20, "found only {} pages", paths.len());
    paths
}

// Keep literal widths in UTF-16 units without interpreting their contents as code.
fn code(source: &str) -> String {
    let mut out = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => {
                if chars.by_ref().any(|ch| ch == '\n') {
                    out.push('\n');
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                while let Some(ch) = chars.next() {
                    if ch == '*' && chars.peek() == Some(&'/') {
                        chars.next();
                        break;
                    }
                    if ch == '\n' {
                        out.push(ch);
                    }
                }
            }
            '"' | '\'' | '`' => {
                out.push(c);
                let mut escaped = false;
                for ch in chars.by_ref() {
                    if !escaped && ch == c {
                        out.push(c);
                        break;
                    }
                    out.extend(std::iter::repeat_n(' ', ch.len_utf16()));
                    escaped = !escaped && ch == '\\';
                }
            }
            _ => out.push(c),
        }
    }
    out
}

fn after_signature(mut text: &str) -> Option<&str> {
    for word in ["export", "default", "async", "function"] {
        text = text.strip_prefix(word)?;
        if !text.starts_with(char::is_whitespace) {
            return None;
        }
        text = text.trim_start();
    }
    let rest = text.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
    if rest.len() == text.len() {
        return None;
    }
    rest.trim_start().strip_prefix('(')
}

fn closing(text: &str, open: char, close: char) -> Option<usize> {
    let mut depth = 1;
    for (index, c) in text.char_indices() {
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

fn body(text: &str) -> Option<&str> {
    let params = text
        .match_indices("export")
        .find_map(|(i, _)| after_signature(&text[i..]))?;
    let tail = &params[closing(params, '(', ')')? + 1..];
    let (_, block) = tail.split_once('{')?;
    Some(&block[..closing(block, '{', '}')?])
}

fn guarded(block: &str) -> bool {
    block.match_indices("requireSuperAdmin(").any(|(i, _)| {
        !block[..i].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$'))
    })
}

#[test]
fn dashboard_anchors() {
    let paths = pages();
    for name in ["audit", "dashboard", "users", "privacy/requests"] {
        let path = Path::new(ROOT).join(name).join("page.tsx");
        assert!(paths.contains(&path), "missing {}", path.display());
    }
}

#[test]
fn every_page_has_a_substantial_async_body() {
    for path in pages() {
        let text = code(&fs::read_to_string(&path).unwrap());
        let block = body(&text).unwrap_or_else(|| panic!("unparsed {}", path.display()));
        assert!(
            block.encode_utf16().count() > 100,
            "short body in {}",
            path.display()
        );
    }
}

#[test]
fn every_page_calls_guard() {
    for path in pages() {
        let text = code(&fs::read_to_string(&path).unwrap());
        assert!(
            body(&text).is_some_and(guarded),
            "missing guard in {}",
            path.display()
        );
    }
}

#[test]
fn rejects_decoys() {
    let text = code(
        r#"
        export default async function Page() {
            // requireSuperAdmin(
            /* requireSuperAdmin('page') */
            const label = "requireSuperAdmin(";
            const rows = await listEverything();
            return rows.length;
        }
        function other() { requireSuperAdmin('page'); }
    "#,
    );
    assert!(!guarded(body(&text).unwrap()));
    assert!(body("export default function Page() {}").is_none());
    assert!(body("export default async function Page() { { }").is_none());
}

#[test]
fn nested_parameters_and_escaped_quotes() {
    let text = code(
        r#"
        export default async function Page({ searchParams }: Readonly<{ x: { y: 1 }, f: () => void }>) {
            const sample = { a: "\"}", b: '\'}', c: `// }` };
            await requireSuperAdmin('page');
            return searchParams;
        }
    "#,
    );
    let block = body(&text).unwrap();
    assert!(guarded(block));
    assert!(block.trim_end().ends_with("return searchParams;"));
}

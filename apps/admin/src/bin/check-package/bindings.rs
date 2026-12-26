use regex::Regex;
use std::collections::BTreeSet;
use std::io::{self, Error, ErrorKind};

fn malformed() -> Error {
    Error::new(ErrorKind::InvalidData, "Malformed NativeApi contract")
}

fn identifier(name: &str) -> bool {
    name.bytes().enumerate().all(|(i, c)| {
        c.is_ascii_alphabetic() || matches!(c, b'_' | b'$') || (i > 0 && c.is_ascii_digit())
    }) && !name.is_empty()
}

// Consume through a top-level delimiter, leaving nested callback and object types intact.
fn take<'a>(
    input: &mut &'a [&'a str],
    ends: &[&str],
    forbidden: &[&str],
) -> io::Result<&'a [&'a str]> {
    let mut stack = Vec::new();
    for (i, &token) in input.iter().enumerate() {
        if stack.is_empty() && ends.contains(&token) {
            let result = &input[..i];
            *input = &input[i + 1..];
            return Ok(result);
        }
        if stack.is_empty() && forbidden.contains(&token) {
            return Err(malformed());
        }
        match token {
            "(" => stack.push(")"),
            "[" => stack.push("]"),
            "{" => stack.push("}"),
            "<" => stack.push(">"),
            ")" | "]" | "}" | ">" if stack.pop() != Some(token) => return Err(malformed()),
            _ => {}
        }
    }
    Err(malformed())
}

fn type_parameters<'a>(input: &mut &'a [&'a str]) -> io::Result<()> {
    let mut names = BTreeSet::new();
    loop {
        let before = *input;
        let parameter = take(input, &[",", ">"], &[";"])?;
        let [name, tail @ ..] = parameter else {
            return Err(malformed());
        };
        if !identifier(name) || *name == "extends" || !names.insert(*name) {
            return Err(malformed());
        }
        match tail {
            [] => {}
            ["extends" | "=", first, ..] if !matches!(*first, "=" | "extends" | ":" | "=>") => {}
            _ => return Err(malformed()),
        }
        if before[parameter.len()] == ">" {
            return Ok(());
        }
        if let [">", rest @ ..] = *input {
            *input = rest;
            return Ok(());
        }
    }
}

fn methods<'a>(mut body: &'a [&'a str]) -> io::Result<BTreeSet<&'a str>> {
    let mut names = BTreeSet::new();
    while let Some((&name, mut signature)) = body.split_first() {
        if let ["<", rest @ ..] = signature {
            signature = rest;
            type_parameters(&mut signature)?;
        }
        let ["(", rest @ ..] = signature else {
            return Err(malformed());
        };
        body = rest;
        take(&mut body, &[")"], &[";"])?;
        let [":", result @ ..] = body else {
            return Err(malformed());
        };
        body = result;
        let output = take(&mut body, &[";"], &[":", ","])?;
        if !identifier(name) || output.is_empty() {
            return Err(malformed());
        }
        names.insert(name);
    }
    if names.is_empty() {
        return Err(malformed());
    }
    Ok(names)
}

#[derive(Default)]
struct Exports<'a> {
    keys: BTreeSet<&'a str>,
    aliases: BTreeSet<&'a str>,
}

impl<'a> Exports<'a> {
    fn add(&mut self, key: &'a str, alias: &'a str) -> io::Result<()> {
        if !identifier(key)
            || !identifier(alias)
            || !self.keys.insert(key)
            || !self.aliases.insert(alias)
        {
            return Err(malformed());
        }
        Ok(())
    }

    fn declaration(&mut self, tokens: &'a [&'a str]) -> io::Result<()> {
        match tokens {
            ["{", fields @ .., "}", "=", "native"] => {
                let fields = fields.strip_suffix(&[","]).unwrap_or(fields);
                for field in fields.split(|t| *t == ",") {
                    match field {
                        [key] => self.add(key, key)?,
                        [key, ":", alias] => self.add(key, alias)?,
                        _ => return Err(malformed()),
                    }
                }
                Ok(())
            }
            [
                alias,
                ":",
                "NativeApi",
                "[",
                index,
                "]",
                "=",
                "native",
                ".",
                key,
            ] if matches!(index.as_bytes(), [b'\'', .., b'\''] | [b'"', .., b'"'])
                && &index[1..index.len() - 1] == *key =>
            {
                self.add(key, alias)
            }
            [alias, "=", "native", ".", key] => self.add(key, alias),
            _ if tokens.contains(&"native") || tokens.contains(&"NativeApi") => Err(malformed()),
            _ => Ok(()),
        }
    }
}

// Only the declaration forms used by the typed addon boundary are supported.
fn compare(source: &str, functions: &[String]) -> io::Result<()> {
    let lexer = Regex::new(concat!(
        r"//[^\n]*|(?s:/\*.*?\*/)|",
        r#"'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|\x60(?:\\.|[^\x60\\])*\x60|"#,
        r"[a-zA-Z_0-9$]+|=>|[^ \t\r\n]",
    ))
    .unwrap();
    let tokens: Vec<_> = lexer
        .find_iter(source)
        .map(|m| m.as_str())
        .filter(|s| !s.starts_with("//") && !s.starts_with("/*"))
        .collect();
    if tokens
        .iter()
        .any(|s| matches!(*s, "'" | "\"" | "\x60" | "/"))
    {
        return Err(malformed());
    }
    let mut input = tokens.as_slice();
    let mut contract = None;
    let mut exports = Exports::default();
    while !input.is_empty() {
        match input {
            ["interface", "NativeApi", "{", rest @ ..] if contract.is_none() => {
                input = rest;
                contract = Some(methods(take(&mut input, &["}"], &[])?)?);
            }
            ["interface", "NativeApi", ..] => return Err(malformed()),
            ["export", "const", rest @ ..] => {
                input = rest;
                exports.declaration(take(&mut input, &[";"], &[])?)?;
            }
            _ => input = &input[1..],
        }
    }
    let expected = contract.ok_or_else(malformed)?;
    if exports.keys != expected {
        let difference: Vec<_> = expected.symmetric_difference(&exports.keys).collect();
        return Err(Error::other(format!(
            "NativeApi declarations and exports differ: {difference:?}"
        )));
    }
    let actual: BTreeSet<_> = functions.iter().map(String::as_str).collect();
    if actual.len() != functions.len() {
        return Err(Error::other("Duplicate addon function"));
    }
    if expected != actual {
        let missing: Vec<_> = expected.difference(&actual).collect();
        let extra: Vec<_> = actual.difference(&expected).collect();
        return Err(Error::other(format!(
            "Addon functions missing {missing:?}, extra {extra:?}"
        )));
    }
    Ok(())
}

pub(super) fn verify(functions: &[String]) -> io::Result<()> {
    compare(include_str!("../../app/lib/native.ts"), functions)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "interface NativeApi { a(): void; } export const { a } = native;";

    #[test]
    fn large_interface() {
        let mut source = String::from(
            "export const version = 2; /* interface NativeApi { fake(): void; } */
             interface NativeApi {
               foo(value: string): string;
               foo(value: number): number;
               other(callback: (x: string) => void): { nested(): void; text: '};'; };",
        );
        let mut names = vec![String::from("foo"), String::from("other")];
        for i in 0..300 {
            names.push(format!("method{i}"));
            source.push_str(&format!("method{i}(): Promise<Record<string, number>>;"));
        }
        source.push_str(
            "} export const foo: NativeApi['foo'] = native.foo;
            export const { other: renamed, ",
        );
        source.push_str(&names[2..].join(", "));
        source.push_str(", } = native;");
        names.reverse();
        compare(&source, &names).unwrap();
    }

    #[test]
    fn missing_and_extra() {
        let error = compare(ONE, &["b".into()]).unwrap_err().to_string();
        assert!(error.contains("missing [\"a\"]") && error.contains("extra [\"b\"]"));
        assert!(compare(ONE, &[]).is_err());
        assert!(compare(ONE, &["a".into(), "b".into()]).is_err());
    }

    #[test]
    fn repeated_input() {
        assert!(compare(ONE, &["a".into(), "a".into()]).is_err());
    }

    #[test]
    fn incomplete_exports() {
        for binding in [
            "",
            "export const { b } = native;",
            "export const { a, a } = native;",
            "export const a: NativeApi['b'] = native.a;",
            "export const { a: } = native;",
        ] {
            let source = format!("interface NativeApi {{ a(): void; }} {binding}");
            assert!(compare(&source, &["a".into()]).is_err());
        }
    }

    #[test]
    fn empty_contract() {
        assert!(compare("", &[]).is_err());
        assert!(compare("interface NativeApi {}", &[]).is_err());
    }

    #[test]
    fn malformed_methods() {
        for method in [
            "a(): ;",
            "a(: void;",
            "a(): {x: string];",
            "a(): void b(): number;",
            "a(): void",
            "a: string;",
        ] {
            let source =
                format!("interface NativeApi {{ {method} }} export const {{ a }} = native;");
            assert!(compare(&source, &["a".into()]).is_err());
        }
    }

    #[test]
    fn generic_methods() {
        let mut source = String::from(
            "interface NativeApi {
                copy<T>(items: T[]): T[];
                copy<T>(items: readonly T[]): T[];
                pick<T extends { id: string; tag?: string }>(rows: T[], test: (item: T) => boolean): T | undefined;
                map<T, U = T,>(item: T, apply: (v: T) => U): U;
                group<T extends Record<string, Array<number>>>(items: T[]): T;
                apply<F extends (x: string, y: number) => boolean>(f: F): boolean;
                pair<T, U extends Map<string, T>>(value: U): [T, U];
                wrap<T extends { fn: (v: T) => Promise<T> }>(item: T): T;"
        );
        let mut names = ["copy", "pick", "map", "group", "apply", "pair", "wrap"]
            .map(String::from)
            .to_vec();
        for i in 0..342 {
            names.push(format!("item{i}"));
            source.push_str(&format!("item{i}(): number;"));
        }
        source.push_str("} export const {");
        source.push_str(&names.join(", "));
        source.push_str("} = native;");
        assert_eq!(names.len(), 349);
        compare(&source, &names).unwrap();
    }

    #[test]
    fn malformed_generics() {
        for method in [
            "a<>()",
            "a<,T>()",
            "a<T,,U>()",
            "a<extends X>()",
            "a<T, extends X>()",
            "a<123>()",
            "a<T U>()",
            "a<T, T>()",
            "a<T extends = X>()",
            "a<T extends>()",
            "a<T extends Map<K,V>()",
            "a<T>>()",
            "a<T>",
        ] {
            let source =
                format!("interface NativeApi {{ {method}: void; }} export const {{ a }} = native;");
            assert!(compare(&source, &["a".into()]).is_err(), "{method}");
        }
    }
}

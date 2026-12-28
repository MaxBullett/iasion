//! The Markdown files agree with each other (`docs/development.md`, What the checks
//! enforce): links lead somewhere, the ADR index is complete, no document cites a deleted
//! ADR, and ADRs stay short.

use std::collections::{BTreeMap, BTreeSet, HashMap};

const ADRS: &str = "docs/adr/";
const INDEX: &str = "docs/adr/README.md";

/// An ADR is about a page (AGENTS.md, rule 5). This is well over one, so that a sentence
/// more never fails.
const ADR_WORDS: usize = 700;

/// What is wrong, one line each. `files` are the paths of the repository, `documents` the
/// Markdown files among them with their text.
pub fn problems(files: &BTreeSet<String>, documents: &BTreeMap<String, String>) -> Vec<String> {
    let mut problems = Vec::new();
    let headings: BTreeMap<&str, BTreeSet<String>> = documents
        .iter()
        .map(|(path, text)| (path.as_str(), anchors(text)))
        .collect();
    let adrs: BTreeMap<&str, &str> = documents
        .keys()
        .filter_map(|path| Some((adr_number(path)?, path.as_str())))
        .collect();

    for (path, text) in documents {
        let prose = without_code(text);
        for link in links(&prose) {
            if link.contains("://") || link.starts_with("mailto:") {
                continue;
            }
            let (target, anchor) = link.split_once('#').unwrap_or((link, ""));
            let target = if target.is_empty() {
                Some(path.clone())
            } else {
                resolve(path, target)
            };
            let Some(target) = target.filter(|target| exists(files, target)) else {
                problems.push(format!("{path}: no file at {link}"));
                continue;
            };
            if let Some(headings) = headings.get(target.as_str())
                && !anchor.is_empty()
                && !headings.contains(anchor)
            {
                problems.push(format!("{path}: no heading for {link}"));
            }
        }
        if path != INDEX {
            for number in cited_adrs(text) {
                if !adrs.contains_key(number) {
                    problems.push(format!(
                        "{path}: cites ADR-{number}, which does not exist; {INDEX} says where a \
                         deleted one went"
                    ));
                }
            }
        }
    }

    let index = documents.get(INDEX).map(String::as_str).unwrap_or_default();
    let current = index.split("\n## Deleted").next().unwrap_or_default();
    let listed: BTreeSet<&str> = links(current).collect();
    for path in adrs.values() {
        if !listed.contains(&path[ADRS.len()..]) {
            problems.push(format!("{INDEX}: {path} is not under Current"));
        }
        let words = documents[*path].split_whitespace().count();
        if words > ADR_WORDS {
            problems.push(format!(
                "{path}: {words} words, at most {ADR_WORDS}; what is true now belongs in a spec"
            ));
        }
    }
    problems
}

/// The number of the ADR at `path`, or `None` for any other file and for the template.
fn adr_number(path: &str) -> Option<&str> {
    let number = path.strip_prefix(ADRS)?.split_once('-')?.0;
    (is_adr_number(number) && number != "0000").then_some(number)
}

fn is_adr_number(text: &str) -> bool {
    text.len() == 4 && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn cited_adrs(text: &str) -> BTreeSet<&str> {
    text.split("ADR-")
        .skip(1)
        .filter_map(|rest| rest.get(..4))
        .filter(|number| is_adr_number(number) && *number != "0000")
        .collect()
}

/// A path relative to the document at `from`, as a path of the repository, or `None` if it
/// leads out of it.
fn resolve(from: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// Whether the repository has a file or a directory at `path`. The empty path is its root.
fn exists(files: &BTreeSet<String>, path: &str) -> bool {
    if path.is_empty() || files.contains(path) {
        return true;
    }
    let directory = format!("{path}/");
    files
        .range(directory.clone()..)
        .next()
        .is_some_and(|file| file.starts_with(&directory))
}

/// The targets of inline links, `[text](target)`. The documents use no other kind.
fn links(text: &str) -> impl Iterator<Item = &str> {
    text.split("](")
        .skip(1)
        .filter_map(|rest| Some(rest.split_once(')')?.0.trim()))
}

/// `text` without code blocks and code spans, whose brackets are no links.
fn without_code(text: &str) -> String {
    let mut prose = String::new();
    for (line, code) in lines(text) {
        if !code {
            prose.push_str(line);
            prose.push('\n');
        }
    }
    prose.split('`').step_by(2).collect::<Vec<_>>().join(" ")
}

/// Each line, and whether it belongs to a fenced code block.
fn lines(text: &str) -> impl Iterator<Item = (&str, bool)> {
    let mut code = false;
    text.lines().map(move |line| {
        let fence = line.trim_start().starts_with("```");
        if fence {
            code = !code;
        }
        (line, code || fence)
    })
}

/// The anchors GitHub gives the headings of `text`: a heading that repeats gets a number.
fn anchors(text: &str) -> BTreeSet<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    lines(text)
        .filter(|(_, code)| !code)
        .filter_map(|(line, _)| {
            let heading = line.trim_start_matches('#');
            (heading.len() < line.len()).then(|| heading.strip_prefix(' '))?
        })
        .map(|heading| {
            let anchor = anchor(heading);
            let count = seen.entry(anchor.clone()).or_default();
            *count += 1;
            match *count {
                1 => anchor,
                count => format!("{anchor}-{}", count - 1),
            }
        })
        .collect()
}

fn anchor(heading: &str) -> String {
    // Of a link in a heading, only the text counts.
    let mut text = String::new();
    let mut rest = heading;
    while let Some((before, after)) = rest.split_once("](") {
        text.push_str(before);
        rest = after.split_once(')').map_or("", |(_, rest)| rest);
    }
    text.push_str(rest);
    text.trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADR: &str = "docs/adr/0002-rust.md";

    /// The problems of a repository with an index that lists one ADR, and `more` files.
    fn found(more: &[(&str, &str)]) -> Vec<String> {
        let mut documents = BTreeMap::from([
            (
                INDEX.to_string(),
                "# ADRs\n\n## Current\n\n[0002](0002-rust.md)\n\n## Deleted\n\nADR-0001\n"
                    .to_string(),
            ),
            (ADR.to_string(), "# 0002: Rust\n".to_string()),
        ]);
        documents.extend(
            more.iter()
                .map(|(path, text)| (path.to_string(), text.to_string())),
        );
        let mut files: BTreeSet<String> = documents.keys().cloned().collect();
        files.insert("crates/app/src/lib.rs".into());
        problems(&files, &documents)
    }

    #[test]
    fn a_link_to_a_file_a_directory_or_a_heading_is_fine() {
        let text = "# Top\n\n## What's *in* `it`?\n\n[a](docs/adr/0002-rust.md#0002-rust) \
                    [b](crates/app) [c](./crates/app/) [d](#whats-in-it) \
                    [e](https://example.com/x#y) [f](crates/app/src/lib.rs#L3)\n";
        assert_eq!(found(&[("README.md", text)]), [""; 0]);
        assert_eq!(
            found(&[("docs/a.md", "[up](../README.md)"), ("README.md", "")]),
            [""; 0]
        );
    }

    #[test]
    fn a_dead_link_is_found() {
        for link in [
            "gone.md",
            "../out.md",
            "crates/ap",
            "#gone",
            "docs/adr/0002-rust.md#gone",
        ] {
            let text = format!("# Top\n\n[text\nover lines]({link})\n");
            let problems = found(&[("README.md", &text)]);
            assert_eq!(problems.len(), 1, "{link}: {problems:?}");
            assert!(problems[0].contains(link), "{problems:?}");
        }
    }

    #[test]
    fn code_holds_no_links_and_no_headings() {
        let text = "`[a](gone.md)`\n\n```sh\n# comment\n[b](gone.md)\n```\n";
        assert_eq!(found(&[("README.md", text)]), [""; 0]);
        let linked = format!("{text}[c](#comment)\n");
        assert_eq!(found(&[("README.md", &linked)]).len(), 1);
    }

    #[test]
    fn a_repeated_heading_gets_a_number() {
        let anchors = anchors("# A\n## B\n### [B](x.md)\n#hashtag\n");
        assert_eq!(anchors, ["a", "b", "b-1"].map(String::from).into());
    }

    #[test]
    fn an_adr_missing_from_the_index_is_found() {
        let problems = found(&[("docs/adr/0003-vue.md", "# 0003: Vue\n")]);
        assert_eq!(
            problems,
            ["docs/adr/README.md: docs/adr/0003-vue.md is not under Current"]
        );
    }

    #[test]
    fn the_template_is_no_adr() {
        assert_eq!(found(&[("docs/adr/0000-template.md", "ADR-0000")]), [""; 0]);
    }

    /// The index names deleted ADRs; other documents cite what exists.
    #[test]
    fn a_citation_of_a_deleted_adr_is_found() {
        assert_eq!(found(&[("README.md", "See ADR-0002.")]), [""; 0]);
        let problems = found(&[("README.md", "See ADR-0001 and ADR-0001.")]);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("ADR-0001"), "{problems:?}");
    }

    #[test]
    fn a_long_adr_is_found() {
        assert_eq!(found(&[(ADR, &"word ".repeat(ADR_WORDS))]), [""; 0]);
        let problems = found(&[(ADR, &"word ".repeat(ADR_WORDS + 1))]);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("701 words"), "{problems:?}");
    }
}

//! Documentation conformance: catalog lines, executable operations, vocabulary,
//! and AGENTS sync.
//!
//! Sources of truth remain the catalogs and `executable_ops()` in sil-core. The
//! AGENTS template must list every catalog entry, every executable operation,
//! and the generated game closed-enum paragraph. Dual-surface terms and the UI
//! primitive catalog live in that template and in `docs/ADR-003-declarative-ui.md`.
//! The root README is the loop story: it lists executable operations and must
//! not carry those UI terms. Every example `AGENTS.md` must embed the template
//! common block byte-for-byte. Author-facing prose must use the full-word
//! vocabulary from `docs/GLOSSARY.md` and must not hard-code catalog sizes.

use std::fs;
use std::path::PathBuf;

use sil_core::{executable_ops, format_component_catalog_line, UI_COMPONENT_CATALOG};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn read_workspace(rel: &str) -> String {
    fs::read_to_string(workspace_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

/// Every tracked example directory (one `main.silc` + `AGENTS.md` each).
///
/// Examples live in `examples/core/` and `examples/domains/<domain>/`.
fn example_dirs() -> Vec<String> {
    let root = workspace_root().join("examples");
    let mut dirs = Vec::new();
    fn walk(dir: &std::path::Path, rel: &str, dirs: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
            let entry = entry.expect("dir entry");
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let child_rel = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if path.join("main.silc").is_file() {
                dirs.push(child_rel);
            } else if path.is_dir() {
                walk(&path, &child_rel, dirs);
            }
        }
    }
    walk(&root, "", &mut dirs);
    dirs.sort();
    assert!(
        dirs.len() >= 10,
        "expected the tracked example set, found {dirs:?}"
    );
    dirs
}

/// Markdown prose with fenced blocks and inline code removed, so vocabulary
/// and count scans only see author-facing sentences.
fn prose_only(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut in_fence = false;
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            out.push('\n');
            continue;
        }
        if in_fence {
            out.push('\n');
            continue;
        }
        let mut in_code = false;
        for ch in line.chars() {
            if ch == '`' {
                in_code = !in_code;
                out.push(' ');
            } else if in_code {
                out.push(' ');
            } else {
                out.push(ch);
            }
        }
        out.push('\n');
    }
    out
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Words in `text` with their byte offsets (letters, digits, underscore).
fn words(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, ch) in text.char_indices() {
        match (is_word_char(ch), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, &text[s..i]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, &text[s..]));
    }
    out
}

fn template_common_block(template: &str) -> &str {
    let begin = "<!-- BEGIN SILC_AGENTS_TEMPLATE -->";
    let end = "<!-- END SILC_AGENTS_TEMPLATE -->";
    let start = template
        .find(begin)
        .unwrap_or_else(|| panic!("missing {begin} in AGENTS template"));
    let finish = template
        .find(end)
        .unwrap_or_else(|| panic!("missing {end} in AGENTS template"))
        + end.len();
    &template[start..finish]
}

#[test]
fn game_catalog_lines_present_in_agents_template() {
    let template = read_workspace("crates/silc/templates/AGENTS.md");
    assert_eq!(
        sil_core::GAME_NODE_CATALOG.len(),
        58,
        "game catalog size changed; update docs and this assertion"
    );
    for spec in sil_core::GAME_NODE_CATALOG {
        let line = sil_core::format_game_catalog_line(spec);
        assert!(
            template.contains(&line),
            "AGENTS template missing catalog line for game::{}:\n{line}",
            spec.name
        );
    }
    assert!(
        template.contains("### Complete game::* catalog (ADR-012)"),
        "AGENTS must include the game catalog section"
    );
    let enums = sil_core::format_game_closed_enums_line();
    assert!(
        template.contains(&enums),
        "AGENTS template must carry the generated game closed-enum paragraph verbatim:\n{enums}"
    );
}

#[test]
fn loop_catalog_lines_present_in_agents_template() {
    let template = read_workspace("crates/silc/templates/AGENTS.md");
    assert_eq!(
        sil_core::LOOP_NODE_CATALOG.len(),
        22,
        "loop catalog size changed; update docs and this assertion"
    );
    for spec in sil_core::LOOP_NODE_CATALOG {
        let line = sil_core::format_loop_catalog_line(spec);
        assert!(
            template.contains(&line),
            "AGENTS template missing catalog line for loop::{}:\n{line}",
            spec.name
        );
    }
    assert!(
        template.contains("### Complete loop::* catalog (ADR-014)"),
        "AGENTS must include the loop catalog section"
    );
}

#[test]
fn ui_catalog_lines_present_in_agents_template() {
    let template = read_workspace("crates/silc/templates/AGENTS.md");
    let adr = read_workspace("docs/ADR-003-declarative-ui.md");
    let readme = read_workspace("README.md");

    assert_eq!(
        UI_COMPONENT_CATALOG.len(),
        41,
        "catalog size changed; update docs and this assertion"
    );

    for spec in UI_COMPONENT_CATALOG {
        let line = format_component_catalog_line(spec);
        assert!(
            template.contains(&line),
            "AGENTS template missing catalog line for ui::{}:\n{line}",
            spec.name
        );
        assert!(
            line.contains("surfaces: web+terminal"),
            "catalog line must declare dual-surface: {line}"
        );
    }

    // The catalog reference is ADR-003 plus the rendered lines in AGENTS.md.
    // The README is the loop story and does not carry the UI catalog.
    assert!(
        adr.contains("UI primitive catalog"),
        "ADR-003 must name the UI primitive catalog"
    );
    assert!(
        adr.contains("crates/silc/templates/AGENTS.md"),
        "ADR-003 must point at the AGENTS template for the rendered catalog"
    );
    for needle in ["ui::web", "ui::terminal", "UI catalog", "UI primitive"] {
        assert!(
            !readme.contains(needle),
            "README must not carry `{needle}`; it belongs in AGENTS.md and ADR-003"
        );
    }
}

#[test]
fn executable_ops_listed_in_template_and_readme() {
    let template = read_workspace("crates/silc/templates/AGENTS.md");
    let readme = read_workspace("README.md");

    for (ns, name) in executable_ops() {
        let op = format!("{ns}::{name}");
        assert!(
            template.contains(&op),
            "AGENTS template missing executable op {op}"
        );
        assert!(readme.contains(&op), "README missing executable op {op}");
    }
}

#[test]
fn closed_enums_and_dual_surface_invariant_documented() {
    let template = read_workspace("crates/silc/templates/AGENTS.md");
    let adr = read_workspace("docs/ADR-003-declarative-ui.md");

    // Full closed-enum tables live in AGENTS.md (canonical agent contract).
    assert!(
        template.contains("primary")
            && template.contains("secondary")
            && template.contains("destructive")
            && template.contains("ghost"),
        "AGENTS must list closed :variant values"
    );
    assert!(
        template.contains("default")
            && template.contains("muted")
            && template.contains("info")
            && template.contains("success")
            && template.contains("warning")
            && template.contains("danger"),
        "AGENTS must list closed :tone values"
    );
    assert!(
        template.contains("`sm`") && template.contains("`md`") && template.contains("`lg`"),
        "AGENTS must list closed :size values"
    );

    for (label, doc) in [("AGENTS", &template), ("ADR-003", &adr)] {
        assert!(
            doc.contains("ui::web") && doc.contains("ui::terminal"),
            "{label} must mention both surfaces"
        );
        assert!(
            doc.contains("synthesiz") && doc.contains("both"),
            "{label} must state dual-surface serving is synthesized for both surfaces"
        );
        assert!(
            !doc.contains("declare both surfaces in `serve()`")
                && !doc.contains("must declare both `ui::web`"),
            "{label} must not require author-declared serve()/ui surface ops"
        );
    }
}

#[test]
fn removed_author_ops_not_listed_as_runnable() {
    let template = read_workspace("crates/silc/templates/AGENTS.md");
    let readme = read_workspace("README.md");

    for (label, doc) in [("AGENTS", &template), ("README", &readme)] {
        let start = doc
            .find("## Runnable operations")
            .or_else(|| doc.find("### Executable operations"))
            .unwrap_or_else(|| panic!("{label}: missing runnable operations section"));
        let section = &doc[start..];
        // Author-facing list only — stop before the "Compiler-synthesized" note
        // (AGENTS) or stub-only / generated sections (README).
        let end = section
            .find("Compiler-synthesized")
            .or_else(|| section.find("Stub-only"))
            .or_else(|| section.find("### Generated"))
            .or_else(|| section.find("**Boundaries**"))
            .unwrap_or(section.len().min(1200));
        let author_ops = &section[..end];

        for forbidden in [
            "`ui::web`",
            "`ui::terminal`",
            "`ipc::publish`",
            "`store::sqlite`",
            "`store::commit`",
            "`resource::list`",
            "`resource::get`",
            "`resource::create`",
            "`resource::update`",
            "`resource::delete`",
        ] {
            assert!(
                !author_ops.contains(forbidden),
                "{label} author-facing runnable list must not include synthesized op {forbidden}"
            );
        }

        assert!(
            author_ops.contains("tensor::tokenize") && author_ops.contains("tensor::infer"),
            "{label} author-facing runnable list must include tensor ops"
        );
    }
}

#[test]
fn tracked_example_agents_embed_template_common_block() {
    let template = read_workspace("crates/silc/templates/AGENTS.md");
    let expected = template_common_block(&template);

    for app in example_dirs() {
        let agents = read_workspace(&format!("examples/{app}/AGENTS.md"));
        let actual = template_common_block(&agents);
        assert_eq!(
            actual, expected,
            "{app}/AGENTS.md common block must match crates/silc/templates/AGENTS.md byte-for-byte"
        );
        assert!(
            agents.len() > expected.len(),
            "{app}/AGENTS.md must append app-specific guidance after the template block"
        );
    }
}

/// Messages about the release that removed or introduced something keep
/// their historical version on purpose. A line containing one of these
/// phrases may name a literal Silc release.
const HISTORICAL_RELEASE_MESSAGES: &[&str] = &[
    "`class X is …`, Silc 0.3.0",
    "author `sink`, Silc 0.4.0",
    "source declares Silc 0.5.0",
    "`task` was removed in Silc 0.7.0",
];

/// `Silc X.Y` or `Silc X.Y.Z` literals in `text`, as `(line, literal)`, on
/// lines that are not [`HISTORICAL_RELEASE_MESSAGES`].
fn release_literals(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if HISTORICAL_RELEASE_MESSAGES
            .iter()
            .any(|allowed| line.contains(allowed))
        {
            continue;
        }
        for (start, _) in line.match_indices("Silc ") {
            let rest = &line[start + "Silc ".len()..];
            let literal: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            let literal = literal.trim_end_matches('.');
            let parts: Vec<&str> = literal.split('.').collect();
            if (2..=3).contains(&parts.len()) && parts.iter().all(|p| !p.is_empty()) {
                out.push((index + 1, format!("Silc {literal}")));
            }
        }
    }
    out
}

/// Rust sources, `silc init` templates and the vendored authoring corpus:
/// everything that reaches a user as a diagnostic, hover doc, prompt, or
/// generated project file.
fn release_literal_scan_files() -> Vec<String> {
    fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let path = entry.expect("dir entry").path();
            let name = path.file_name().unwrap().to_string_lossy();
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            if path.is_dir() {
                walk(&path, root, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    fn walk_all(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                walk_all(&path, root, out);
            } else {
                out.push(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    let root = workspace_root();
    let mut out = Vec::new();
    walk(&root.join("crates"), &root, &mut out);
    for dir in ["crates/silc/templates", "crates/sil-rlm/corpus"] {
        walk_all(&root.join(dir), &root, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

#[test]
fn no_hard_coded_release_versions() {
    let files = release_literal_scan_files();
    assert!(
        files
            .iter()
            .any(|f| f == "crates/sil-core/src/operation.rs")
            && files.iter().any(|f| f == "crates/silc/templates/AGENTS.md")
            && files.iter().any(|f| f == "crates/sil-rlm/corpus/agents.md"),
        "scan must cover crate sources and templates, found {files:?}"
    );
    let mut offenders = Vec::new();
    for rel in &files {
        for (line, literal) in release_literals(&read_workspace(rel)) {
            offenders.push(format!("{rel}:{line}: {literal}"));
        }
    }
    assert!(
        offenders.is_empty(),
        "name the release with sil_core::silc_release() / LANGUAGE_VERSION, not a literal \
         (or add a historical message to HISTORICAL_RELEASE_MESSAGES):\n{}",
        offenders.join("\n")
    );
}

#[test]
fn release_literal_scan_catches_planted_literals() {
    let planted = format!(
        "fn f() {{ err(\"tensor::infer is CPU-only in Silc {}.{}.{}\") }}\n// Silc {}.{} only\n",
        0, 9, 4, 1, 2
    );
    assert_eq!(
        release_literals(&planted),
        vec![
            (1, format!("Silc {}.{}.{}", 0, 9, 4)),
            (2, format!("Silc {}.{}", 1, 2)),
        ]
    );
    let historical = format!("\"`task` was removed in Silc {}.{}.{}\"", 0, 7, 0);
    assert!(release_literals(&historical).is_empty());
    assert!(release_literals("Silc is a language. Silc 1 Silc .5 Silc").is_empty());
    assert!(release_literals(sil_core::SILC_RELEASE).len() == 1);
}

/// Every checked-in `.silc` source under examples, templates, the assist
/// corpus, and test fixtures.
fn all_silc_sources() -> Vec<String> {
    fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let path = entry.expect("dir entry").path();
            let name = path.file_name().unwrap().to_string_lossy();
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            if path.is_dir() {
                walk(&path, root, out);
            } else if path.extension().is_some_and(|ext| ext == "silc") {
                out.push(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    let root = workspace_root();
    let mut out = Vec::new();
    walk(&root.join("examples"), &root, &mut out);
    walk(&root.join("crates"), &root, &mut out);
    out.sort();
    out
}

#[test]
fn sources_survive_a_patch_release() {
    let current = env!("CARGO_PKG_VERSION");
    let mut parts = current.split('.');
    let major = parts.next().unwrap();
    let minor = parts.next().unwrap();
    let patch: u64 = parts.next().unwrap().parse().unwrap();
    let compilers = [
        format!("{major}.{minor}.0"),
        current.to_string(),
        format!("{major}.{minor}.{}", patch + 1),
        format!("{major}.{minor}.{}", patch + 9),
    ];

    let sources = all_silc_sources();
    assert!(
        sources.len() > 20,
        "expected the example sources, found {sources:?}"
    );
    for rel in &sources {
        let src = read_workspace(rel);
        let program = sil_parser::parse(&src).unwrap_or_else(|e| panic!("parse {rel}: {e}"));
        for compiler in &compilers {
            program
                .validate_source_version(compiler)
                .unwrap_or_else(|e| panic!("{rel} on a {compiler} compiler: {e}"));
        }
    }
}

#[test]
fn canonical_silc_sources_omit_runtime_plumbing() {
    let mut roots: Vec<String> = example_dirs()
        .into_iter()
        .map(|app| format!("examples/{app}/main.silc"))
        .collect();
    roots.extend(
        [
            "crates/silc/templates/main.silc",
            "crates/silc/tests/fixtures/scored_form.silc",
            "crates/silc/tests/fixtures/shopping_app.silc",
            "crates/silc/tests/fixtures/blog_app.silc",
            "crates/silc/tests/fixtures/data_pipeline.silc",
            "crates/silc/tests/fixtures/data_pipeline_runnable.silc",
            "crates/sil-router/tests/fixtures/data_pipeline.silc",
            "crates/sil-router/tests/fixtures/data_pipeline_runnable.silc",
        ]
        .map(String::from),
    );

    let forbidden = [
        "sink ",
        "method serve(",
        "ui::web(",
        "ui::terminal(",
        "ipc::publish",
        "store::sqlite",
        "store::commit",
        "resource::list",
        "resource::get",
        "resource::create",
        "resource::update",
        "resource::delete",
        "is storage",
        "has $.table",
        "@version(\"0.4.0\")",
        "@version(\"0.3.0\")",
        "@version(\"0.2.0\")",
    ];

    let pragma = format!("@version(\"{}\")", sil_core::LANGUAGE_VERSION);
    for rel in &roots {
        let src = read_workspace(rel);
        assert!(src.contains(&pragma), "{rel} must declare {pragma}");
        for needle in forbidden {
            assert!(
                !src.contains(needle),
                "{rel} must not contain author runtime plumbing `{needle}`"
            );
        }
    }
}

/// Author-facing documents whose prose must use the full-word vocabulary from
/// `docs/GLOSSARY.md`: "operation" (not op) and "option" (not prop).
const VOCABULARY_DOCS: &[&str] = &[
    "README.md",
    "crates/silc/templates/AGENTS.md",
    "docs/SILC-LANGUAGE.md",
    "docs/GLOSSARY.md",
    "examples/README.md",
    "editors/vscode-silc/README.md",
];

#[test]
fn author_facing_prose_uses_full_word_vocabulary() {
    let banned = ["op", "ops", "prop", "props"];
    let mut offenders = Vec::new();
    for rel in VOCABULARY_DOCS {
        let doc = read_workspace(rel);
        let prose = prose_only(&doc);
        for (offset, word) in words(&prose) {
            if !banned.contains(&word) {
                continue;
            }
            // The glossary names the retired words in straight quotes when it
            // forbids them ("op"); that is the one place the abbreviation may appear.
            let quoted =
                prose[..offset].ends_with('"') && prose[offset + word.len()..].starts_with('"');
            if quoted {
                continue;
            }
            let line = prose[..offset].matches('\n').count() + 1;
            offenders.push(format!("{rel}:{line}: `{word}`"));
        }
    }
    assert!(
        offenders.is_empty(),
        "author-facing prose must say operation/option, not op/prop (see docs/GLOSSARY.md):\n{}",
        offenders.join("\n")
    );
}

/// Catalog sizes are pinned by tests, not prose. A sentence such as "39
/// primitives" or "58-node catalog" goes stale the moment a node is added.
#[test]
fn prose_does_not_hard_code_catalog_counts() {
    let docs = [
        "README.md",
        "crates/silc/templates/AGENTS.md",
        "docs/SILC-LANGUAGE.md",
        "docs/ARCHITECTURE.md",
        "docs/ADR-003-declarative-ui.md",
        "docs/ADR-012-webgpu-game-subject.md",
        "docs/ADR-014-loop-subject.md",
        "examples/README.md",
    ];
    let counted_nouns = [
        "primitive",
        "primitives",
        "node",
        "nodes",
        "builtin",
        "builtins",
        "component",
        "components",
    ];
    let mut offenders = Vec::new();
    for rel in docs {
        let doc = read_workspace(rel);
        let prose = prose_only(&doc);
        let toks = words(&prose);
        for (i, (offset, word)) in toks.iter().enumerate() {
            if word.is_empty() || !word.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            // Skip version components ("0.5.0") and ADR numbers ("ADR-012").
            let before = prose[..*offset].chars().last();
            if matches!(before, Some('.') | Some('-')) {
                continue;
            }
            let Some((next_offset, next)) = toks.get(i + 1) else {
                continue;
            };
            let gap = &prose[offset + word.len()..*next_offset];
            let adjacent = gap == " " || gap == "-";
            if adjacent && counted_nouns.contains(next) {
                let line = prose[..*offset].matches('\n').count() + 1;
                offenders.push(format!("{rel}:{line}: `{word}{gap}{next}`"));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "catalog counts belong in tests, not prose:\n{}",
        offenders.join("\n")
    );
}

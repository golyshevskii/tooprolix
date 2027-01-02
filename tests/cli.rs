//! The `tooprolix` command line, exercised as a process: exit code, stream split and stdout order
//! are not observable from inside the library.
//!
//! `env!("CARGO_BIN_EXE_tooprolix")` instead of `assert_cmd`: cargo already exports the binary path,
//! so the crate would only add `Cargo.lock` entries.

use std::path::PathBuf;
use std::process::{Command, Output};

/// Runs the CLI from the repository root, so every path in the output is repository-relative.
fn tooprolix(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(arguments)
        .current_dir(repository_root())
        .output()
        .expect("the binary cargo just built is executable")
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn stdout_of(output: &Output) -> &str {
    std::str::from_utf8(&output.stdout).expect("the CLI writes UTF-8")
}

/// Stdout of a complete clean run. Unlike an empty string, a crash or a killed process cannot
/// print it. Colourless because `Command::output` hands the child a pipe.
const CLEAN_STDOUT: &str = "All checks passed!\n";

fn stderr_of(output: &Output) -> &str {
    std::str::from_utf8(&output.stderr).expect("the CLI writes UTF-8")
}

#[test]
fn markers_follow_python_physical_lines() {
    let scratch = Scratch::new("marker-line-endings");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 10\ndocstring-max-volume = 10\nignore = [\"TPX003\"]\n",
    );
    let prose = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu";
    // Spaces keep blank lines from becoming a single CRLF when mixed endings meet.
    let source = format!(
        "x = 1\n# !TPX001\n# {prose}\n \ndef marked():\n    # !TPX002\n    \"\"\"{prose}\"\"\"\n \n\
         # !TPX999\n# {prose}\n \ndef mistyped():\n    # TPX002\n    \"\"\"{prose}\"\"\"\n"
    );
    for format in ["text", "json"] {
        scratch.write("case.py", &source);
        let control = scratch.check(&["--format", format]);
        assert_eq!(control.status.code(), Some(1), "{control:?}");
        assert_eq!(stderr_of(&control).lines().count(), 2, "{control:?}");
        assert!(stderr_of(&control).contains("case.py:9: `TPX999`"));
        assert!(stderr_of(&control).contains("case.py:13: this is not an opt-out marker"));
        if format == "json" {
            let report = document_of(&control);
            assert_eq!(report["complete"], true);
            let findings = report["findings"].as_array().expect("findings is an array");
            assert_eq!(findings.len(), 2);
            assert_eq!(
                (findings[0]["code"].as_str(), findings[0]["line"].as_u64()),
                (Some("TPX001"), Some(10))
            );
            assert_eq!(
                (findings[1]["code"].as_str(), findings[1]["line"].as_u64()),
                (Some("TPX002"), Some(14))
            );
        }
        for endings in [&["\n"][..], &["\r\n"], &["\r"], &["\r", "\n", "\r\n"]] {
            let varied: String = source
                .lines()
                .enumerate()
                .flat_map(|(index, line)| [line, endings[index % endings.len()]])
                .collect();
            scratch.write("case.py", &varied);
            let result = scratch.check(&["--format", format]);
            assert_eq!(
                result.status.code(),
                control.status.code(),
                "{endings:?} {format}"
            );
            assert_eq!(
                stdout_of(&result),
                stdout_of(&control),
                "{endings:?} {format}"
            );
            assert_eq!(
                stderr_of(&result),
                stderr_of(&control),
                "{endings:?} {format}"
            );
        }
    }
}

#[test]
fn narrative_follows_python_physical_lines() {
    let scratch = Scratch::new("narrative-line-endings");
    let prose = "the caller keeps ownership of the buffer until the operation completes";
    for (name, body, count) in [
        ("google", format!("Args:\n    value: {prose}"), 0),
        (
            "sphinx",
            format!(":param value: {prose}\n    and releases it afterwards"),
            0,
        ),
        (
            "numpy",
            format!("Parameters\n----------\nvalue : str\n    {prose}"),
            0,
        ),
        ("fence", format!("```python\nvalue = '{prose}'\n```"), 0),
        ("doctest", format!(">>> value = (\n... '{prose}'\n... )"), 0),
        (
            "output",
            format!(">>> print_contract()\nArgs:\n    {prose}"),
            1,
        ),
        ("unrecognised", format!("Unlisted:\n    {prose}"), 1),
        (
            "blockquote",
            format!("the explanation follows\n> {prose}"),
            1,
        ),
    ] {
        let source = format!("\"\"\"\n{body}\n\"\"\"\n");
        let twin = source.replace("\n> ", "\n");
        for format in ["text", "json"] {
            scratch.write("_first.py", &source);
            scratch.write("_second.py", &twin);
            let control = scratch.check(&["--format", format]);
            assert_eq!(control.status.code(), Some(count), "{name}: {control:?}");
            assert_eq!(stderr_of(&control), "", "{name}");
            if format == "json" {
                let report = document_of(&control);
                assert_eq!(report["complete"], true);
                assert_eq!(
                    report["findings"]
                        .as_array()
                        .expect("findings is an array")
                        .len(),
                    usize::try_from(count).expect("the expected count is nonnegative")
                );
                if count == 1 {
                    assert_eq!(report["findings"][0]["code"], "TPX003");
                    assert_eq!(report["findings"][0]["weakest"]["similarity"], 1.0);
                }
            } else if count == 0 {
                assert_eq!(stdout_of(&control), CLEAN_STDOUT);
            }
            for endings in [&["\n"][..], &["\r\n"], &["\r"], &["\r", "\n", "\r\n"]] {
                for (file, original) in [("_first.py", &source), ("_second.py", &twin)] {
                    let varied: String = original
                        .lines()
                        .enumerate()
                        .flat_map(|(index, line)| [line, endings[index % endings.len()]])
                        .collect();
                    scratch.write(file, &varied);
                }
                let result = scratch.check(&["--format", format]);
                assert_eq!(
                    result.status.code(),
                    control.status.code(),
                    "{name} {endings:?} {format}"
                );
                assert_eq!(
                    stdout_of(&result),
                    stdout_of(&control),
                    "{name} {endings:?} {format}"
                );
                assert_eq!(
                    stderr_of(&result),
                    stderr_of(&control),
                    "{name} {endings:?} {format}"
                );
            }
        }
    }
}

#[test]
fn one_line_volume_matches_wrapped_prose_in_text_and_json() {
    let scratch = Scratch::new("one-line-volume");
    let cases = [
        ("docstring", 201, "TPX002", 200),
        ("comment", 101, "TPX001", 100),
    ];

    for (kind, words, code, limit) in cases {
        let body = (1..=words)
            .map(|index| format!("w{index}"))
            .collect::<Vec<_>>()
            .join(" ");
        let (first, rest) = body.split_once(' ').expect("the fixture has many words");
        let sources = match kind {
            "comment" => [format!("# {body}\n"), format!("# {first}\n# {rest}\n")],
            "docstring" => [
                format!("\"\"\"{body}\"\"\"\n"),
                format!("\"\"\"{first}\n{rest}\"\"\"\n"),
            ],
            _ => unreachable!("the table contains only prose kinds"),
        };

        let outputs: Vec<(&str, usize, Output, Output)> =
            [("one-line", &sources[0], 1), ("wrapped", &sources[1], 2)]
                .into_iter()
                .map(|(shape, source, expected_end_line)| {
                    let path = scratch.write(&format!("{kind}-{shape}.py"), source);
                    let path = path.to_str().expect("the scratch path is UTF-8");

                    let text = tooprolix(&["check", path]);
                    let json = tooprolix(&["check", path, "--format", "json"]);
                    (shape, expected_end_line, text, json)
                })
                .collect();

        // Both shapes in one assertion, so a mismatch shows both outcomes.
        assert_eq!(
            outputs
                .iter()
                .map(|(_, _, text, _)| text.status.code())
                .collect::<Vec<_>>(),
            vec![Some(1), Some(1)],
            "{kind} text outputs: {outputs:?}"
        );

        for (shape, expected_end_line, text, json) in outputs {
            assert_eq!(stderr_of(&text), "", "{kind} {shape}: {text:?}");
            assert!(
                stdout_of(&text).contains(&format!(
                    "{code} {kind} is {words} words long, over the {limit}-word limit"
                )),
                "{kind} {shape}: {}",
                stdout_of(&text)
            );

            assert_eq!(json.status.code(), Some(1), "{kind} {shape}: {json:?}");
            assert_eq!(stderr_of(&json), "", "{kind} {shape}: {json:?}");
            let document: serde_json::Value =
                serde_json::from_str(stdout_of(&json)).expect("stdout is schema-v2 JSON");
            assert_eq!(document["schema_version"], "2", "{kind} {shape}");
            assert_eq!(document["complete"], true, "{kind} {shape}");
            assert_eq!(document["findings"].as_array().map(Vec::len), Some(1));
            let finding = &document["findings"][0];
            assert_eq!(finding["code"], code, "{kind} {shape}");
            assert_eq!(finding["prose_kind"], kind, "{kind} {shape}");
            assert_eq!(finding["words"], words, "{kind} {shape}");
            assert_eq!(finding["max_volume"], limit, "{kind} {shape}");
            assert_eq!(finding["line"], 1, "{kind} {shape}");
            assert_eq!(finding["end_line"], expected_end_line, "{kind} {shape}");
        }
    }
}

#[test]
fn one_line_volume_boundaries_are_silent_in_text_and_json() {
    let scratch = Scratch::new("one-line-volume-boundaries");
    for (kind, words) in [("comment", 100), ("docstring", 200)] {
        let body = (1..=words)
            .map(|index| format!("w{index}"))
            .collect::<Vec<_>>()
            .join(" ");
        let source = match kind {
            "comment" => format!("# {body}\n"),
            "docstring" => format!("\"\"\"{body}\"\"\"\n"),
            _ => unreachable!("the table contains only prose kinds"),
        };
        let path = scratch.write(&format!("{kind}.py"), &source);
        let path = path.to_str().expect("the scratch path is UTF-8");

        let text = tooprolix(&["check", path]);
        let json = tooprolix(&["check", path, "--format", "json"]);

        assert_eq!(text.status.code(), Some(0), "{kind}: {text:?}");
        assert_eq!(stdout_of(&text), CLEAN_STDOUT, "{kind}: {text:?}");
        assert_eq!(stderr_of(&text), "", "{kind}: {text:?}");

        assert_eq!(json.status.code(), Some(0), "{kind}: {json:?}");
        assert_eq!(stderr_of(&json), "", "{kind}: {json:?}");
        let document: serde_json::Value =
            serde_json::from_str(stdout_of(&json)).expect("stdout is schema-v2 JSON");
        assert_eq!(document["schema_version"], "2", "{kind}");
        assert_eq!(document["complete"], true, "{kind}");
        assert_eq!(document["findings"].as_array().map(Vec::len), Some(0));
    }
}

#[test]
fn new_tool_directive_prefixes_do_not_hide_comment_volume() {
    // 151 words on sixteen lines; the directive makes seventeen.
    let scratch = Scratch::new("tool-directive-volume");
    for (name, directive, expected_words) in [
        ("fmt", "# fmt: off", 153),
        ("pyright", "# pyright: reportUnusedImport=false", 154),
        ("tooweak", "# !TWK004: why", 153),
    ] {
        let words = (1..=151)
            .map(|index| format!("w{index}"))
            .collect::<Vec<_>>();
        let mut lines = words
            .chunks(10)
            .map(|chunk| format!("# {}", chunk.join(" ")))
            .collect::<Vec<_>>();
        lines.insert(8, directive.to_owned());
        let path = scratch.write(&format!("{name}.py"), &format!("{}\n", lines.join("\n")));

        let output = tooprolix(&["check", path.to_str().expect("the scratch path is UTF-8")]);

        assert_eq!(output.status.code(), Some(1), "{name}: {output:?}");
        assert_eq!(stderr_of(&output), "", "{name}: {output:?}");
        assert!(
            stdout_of(&output).contains(&format!(
                ":1-17: TPX001 comment is {expected_words} words long, over the 100-word limit"
            )),
            "{name}: {}",
            stdout_of(&output)
        );
    }
}

#[test]
fn a_zero_comment_limit_reaches_trailing_comments() {
    let scratch = Scratch::new("trailing-comment-ban");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 0\n",
    );
    scratch.write(
        "a.py",
        "x = 1  # why this is one\n# !TPX001\ny = 2  # silenced on purpose\n",
    );

    let output = scratch.check(&[]);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(stderr_of(&output), "", "{output:?}");
    assert_eq!(
        stdout_of(&output),
        "./a.py:1: TPX001 comments are not allowed here — delete this one, or mark it with \
         `# !TPX001` on the line above it\nFound 1 findings (TPX001: 1).\n"
    );
}

// Overlapping globs take the smallest limit, so the answer does not depend on table order and a ban
// cannot be widened away.
#[test]
fn per_file_tables_set_the_limit_for_the_files_they_match() {
    let scratch = Scratch::new("per-file-limits");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\n\
         comment-max-volume = 150\n\
         [tool.tooprolix.per-file-comment-max-volume]\n\
         \"strict/\" = 0\n\
         \"z.py\" = 0\n\
         \"both/**\" = 5\n\
         \"b.py\" = 1\n\
         \"legacy/\" = 300\n\
         [tool.tooprolix.per-file-docstring-max-volume]\n\
         \"./api.py\" = 0\n",
    );
    scratch.write(
        "x.py",
        "# a short why that the default limit allows\nx = 1\n",
    );
    scratch.write("strict/s.py", "x = 1  # why\n");
    scratch.write("deep/z.py", "# why\nx = 1\n");
    scratch.write("both/b.py", "# two words\nx = 1\n");
    scratch.write("api.py", "\"\"\"Overview.\"\"\"\n");
    let long = format!("# {}\nx = 1\n", "word ".repeat(200));
    scratch.write("legacy/l.py", &long);
    scratch.write("l.py", &long);
    scratch.write("deep/api.py", "\"\"\"Overview.\"\"\"\n");

    let from_root = scratch.check(&[]);
    let from_strict = scratch.check_from("strict", ".");

    assert_eq!(stderr_of(&from_root), "", "{from_root:?}");
    assert_eq!(from_root.status.code(), Some(1), "{from_root:?}");
    assert_eq!(
        stdout_of(&from_root),
        "./api.py:1: TPX002 docstrings are not allowed here \u{2014} delete this one, or mark it \
         with `# !TPX002` on the line above it\n\
         ./both/b.py:1: TPX001 comment is 2 words long, over the 1-word limit \u{2014} shorten \
         it, or mark it with `# !TPX001` on the line above it\n\
         ./deep/z.py:1: TPX001 comments are not allowed here \u{2014} delete this one, or mark \
         it with `# !TPX001` on the line above it\n\
         ./l.py:1: TPX001 comment is 200 words long, over the 150-word limit \u{2014} shorten \
         it, or mark it with `# !TPX001` on the line above it\n\
         ./strict/s.py:1: TPX001 comments are not allowed here \u{2014} delete this one, or mark \
         it with `# !TPX001` on the line above it\n\
         Found 5 findings (TPX001: 4, TPX002: 1).\n"
    );
    assert_eq!(from_strict.status.code(), Some(1), "{from_strict:?}");
    assert_eq!(
        stdout_of(&from_strict),
        "./s.py:1: TPX001 comments are not allowed here \u{2014} delete this one, or mark it \
         with `# !TPX001` on the line above it\n\
         Found 1 findings (TPX001: 1).\n"
    );
}

#[test]
fn per_file_comment_limit_matches_a_literal_leading_hash() {
    let scratch = Scratch::new("per-file-hash");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix.per-file-comment-max-volume]\n\"#demo.py\" = 0\n",
    );
    scratch.write("h/#demo.py", "# hello\n");
    scratch.write("h/demo.py", "# hello\n");

    let output = scratch.check(&["--format", "json"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let document = document_of(&output);
    assert_eq!(document["complete"], true, "{document}");
    let findings = document["findings"]
        .as_array()
        .expect("findings is an array");
    assert_eq!(findings.len(), 1, "{document}");
    assert_eq!(findings[0]["code"], "TPX001");
    assert_eq!(findings[0]["path"], "./h/#demo.py");
}

// Otherwise the limit could be dodged by pressing Enter. The whole stdout is pinned: the summary
// proves one finding.
#[test]
fn blank_lines_do_not_reset_comment_volume() {
    let first = "# alpha beta gamma delta epsilon zeta";
    let second = "# eta theta iota kappa lambda mu";
    let third = "# nu xi omicron pi rho sigma";
    let cases = [
        (
            "adjacent",
            format!("{first}\n{second}\ndef foo():\n    pass\n"),
            "1-2",
            12,
        ),
        (
            "one-blank",
            format!("{first}\n\n{second}\ndef foo():\n    pass\n"),
            "1-3",
            12,
        ),
        (
            "several-blanks",
            format!("{first}\n\n   \n\t\n{second}\ndef foo():\n    pass\n"),
            "1-5",
            12,
        ),
        (
            "three-groups",
            format!("{first}\n\n{second}\n\n{third}\ndef foo():\n    pass\n"),
            "1-5",
            18,
        ),
    ];

    for (name, source, span, words) in cases {
        let scratch = Scratch::new(&format!("blank-line-volume-{name}"));
        scratch.write(
            "pyproject.toml",
            "[tool.tooprolix]\ncomment-max-volume = 10\n",
        );
        scratch.write("module.py", &source);

        let output = scratch.check(&[]);

        assert_eq!(output.status.code(), Some(1), "{name}: {output:?}");
        assert_eq!(stderr_of(&output), "", "{name}: {output:?}");
        assert_eq!(
            stdout_of(&output),
            format!(
                "./module.py:{span}: TPX001 comment is {words} words long, over the \
                 10-word limit — shorten it, or mark it with `# !TPX001` on the line above it\n\
                 Found 1 findings (TPX001: 1).\n"
            ),
            "{name}"
        );
    }

    // The marker above the merged block still silences it, with no misplacement warning.
    let suppressed = Scratch::new("blank-line-volume-suppressed");
    suppressed.write(
        "pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 10\n",
    );
    suppressed.write(
        "module.py",
        &format!("# !TPX001\n{first}\n\n{second}\ndef foo():\n    pass\n"),
    );

    let output = suppressed.check(&[]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(stdout_of(&output), CLEAN_STDOUT, "{output:?}");
    assert_eq!(stderr_of(&output), "", "{output:?}");
}

#[test]
fn one_line_volume_suppression_does_not_hide_an_incomplete_run() {
    let scratch = Scratch::new("one-line-volume-suppression");
    let body = (1..=151)
        .map(|index| format!("w{index}"))
        .collect::<Vec<_>>()
        .join(" ");
    let suppressed_path = scratch.write("suppressed.py", &format!("# !TPX001\n# {body}\n"));
    let suppressed = suppressed_path.to_str().expect("the scratch path is UTF-8");

    // Prove the marker cleans the block, then add an unparsable file.
    let text = tooprolix(&["check", suppressed]);
    let json = tooprolix(&["check", suppressed, "--format", "json"]);
    scratch.write("malformed.py", "def (:\n");
    let incomplete_text = scratch.check(&[]);
    let incomplete_json = scratch.check(&["--format", "json"]);

    assert_eq!(text.status.code(), Some(0), "{text:?}");
    assert_eq!(stdout_of(&text), CLEAN_STDOUT, "{text:?}");
    assert_eq!(stderr_of(&text), "", "{text:?}");
    assert_eq!(json.status.code(), Some(0), "{json:?}");
    assert_eq!(stderr_of(&json), "", "{json:?}");
    let document: serde_json::Value =
        serde_json::from_str(stdout_of(&json)).expect("stdout is schema-v2 JSON");
    assert_eq!(document["complete"], true);
    assert_eq!(document["findings"].as_array().map(Vec::len), Some(0));

    assert_eq!(
        incomplete_text.status.code(),
        Some(1),
        "{incomplete_text:?}"
    );
    assert_eq!(
        stdout_of(&incomplete_text),
        "No findings; check incomplete: 1 file skipped.\n"
    );
    assert!(stderr_of(&incomplete_text).contains("malformed.py"));
    assert_eq!(
        incomplete_json.status.code(),
        Some(1),
        "{incomplete_json:?}"
    );
    let document: serde_json::Value = serde_json::from_str(stdout_of(&incomplete_json))
        .expect("incomplete stdout is schema-v2 JSON");
    assert_eq!(document["complete"], false);
    assert_eq!(document["findings"].as_array().map(Vec::len), Some(0));
    assert_eq!(document["skipped"].as_array().map(Vec::len), Some(1));
    assert!(stderr_of(&incomplete_json).contains("malformed.py"));
}

#[test]
fn unknown_marker_relevance_preserves_the_old_floor_and_gates_new_one_line_blocks() {
    // Same two-word maximum: the first block is under it and too short for TPX003; the second is
    // over it, so swallowing its typo would hide TPX001.
    let clean = Scratch::new("one-line-unknown-marker-clean");
    clean.write(
        "pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 2\n",
    );
    clean.write("short.py", "# !TPX999\n# short\n");

    let relevant = Scratch::new("one-line-unknown-marker-relevant");
    relevant.write(
        "pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 2\n",
    );
    relevant.write("long.py", "# !TPX999\n# three words here\n");

    // This block clears the old extractor floor; ignoring TPX003 must not silence its warning.
    let old_floor = Scratch::new("unknown-marker-old-floor");
    old_floor.write(
        "pyproject.toml",
        "[tool.tooprolix]\nignore = [\"TPX003\"]\n",
    );
    old_floor.write(
        "eligible.py",
        "# !TPX999\n# one two three four five\n# six seven eight nine ten\n",
    );
    // The old floor still counts a tool directive as a line, though TPX003 does not.
    old_floor.write(
        "directive.py",
        "x = 1\n# !TPX998\n# one two three four five six seven eight\n\
         # pylint: disable-next=invalid-name\ny = 2\n",
    );

    let clean_output = clean.check(&[]);
    let relevant_output = relevant.check(&[]);
    let old_floor_output = old_floor.check(&[]);

    assert_eq!(clean_output.status.code(), Some(0), "{clean_output:?}");
    assert_eq!(stdout_of(&clean_output), CLEAN_STDOUT, "{clean_output:?}");
    assert_eq!(stderr_of(&clean_output), "", "{clean_output:?}");

    assert_eq!(
        relevant_output.status.code(),
        Some(1),
        "{relevant_output:?}"
    );
    assert!(stdout_of(&relevant_output).contains("TPX001"));
    assert!(
        stderr_of(&relevant_output).contains("`TPX999` in an opt-out marker is not a rule code"),
        "a typo that failed to suppress a real finding was hidden: {relevant_output:?}"
    );

    assert_eq!(
        old_floor_output.status.code(),
        Some(0),
        "{old_floor_output:?}"
    );
    assert_eq!(
        stdout_of(&old_floor_output),
        CLEAN_STDOUT,
        "{old_floor_output:?}"
    );
    assert!(
        stderr_of(&old_floor_output).contains("`TPX999` in an opt-out marker is not a rule code"),
        "ignoring TPX003 silenced the established warning population: {old_floor_output:?}"
    );
    assert!(
        stderr_of(&old_floor_output).contains("`TPX998` in an opt-out marker is not a rule code"),
        "a tool directive moved the old floor: {old_floor_output:?}"
    );
}

// A word in the reason never silences a rule, so every case keeps its finding; only stderr differs.
#[test]
fn a_code_after_a_comma_and_a_space_warns_and_still_silences_nothing() {
    for (marker, reported) in [
        ("# !TPX001, TPX003 read on its own", &["TPX003"][..]),
        ("# !TPX001, TPX002, TPX003", &["TPX002", "TPX003"]),
        ("# !TPX001, TPX002,TPX003", &["TPX002", "TPX003"]),
        ("# !TPX001, TPX*", &["TPX*"]),
        ("# !TPX001, tpx003", &["tpx003"]),
        ("# !TPX001, TPX003 TPX002 was fixed above", &["TPX003"]),
        // A colon after the code; what follows it is the reason.
        ("# !TPX001, TPX003: each module", &["TPX003"]),
        (
            "# !TPX001, TPX002, TPX003: each module",
            &["TPX002", "TPX003"],
        ),
        ("# !TPX001, TPX003:, TPX002 was fixed", &["TPX003"]),
        // The list already names this code, so nothing is lost.
        ("# !TPX001, TPX001: deliberate", &[]),
        ("# !TPX001, TPX001 is deliberate", &[]),
        // Reasons: no comma before the code, or another word after the comma.
        ("# !TPX001 TPX003 was fixed above", &[]),
        ("# !TPX001, because TPX003 is noisy", &[]),
        ("# !TPX001, because, TPX003 is noisy", &[]),
        ("# !TPX001, TPX001,see, TPX003 below", &[]),
        ("# !TPX001, because: TPX003 is noisy", &[]),
        ("# !TPX001, HTTP2 needs it", &[]),
        ("# !TPX001, HTTP2: needs it", &[]),
        ("# !TPX001,", &[]),
    ] {
        let scratch = Scratch::new("marker-space-after-comma");
        // Low enough for TPX001 to fire unless the marker silences it.
        scratch.write(
            "pyproject.toml",
            "[tool.tooprolix]\ncomment-max-volume = 10\n",
        );
        // An import first, or the comment is a module header; a different last line, or the files are
        // copies. TPX003 reports neither.
        for name in ["refund", "retry"] {
            scratch.write(
                &format!("{name}.py"),
                &format!(
                    "import time\n{marker}\n# The bank declines a fourth attempt on one day,\n\
                     # so the charge waits until the next morning.\n{name} = 1\n"
                ),
            );
        }

        let output = scratch.check(&[]);

        assert_eq!(output.status.code(), Some(1), "{marker}: {output:?}");
        assert!(
            stdout_of(&output).ends_with("Found 1 findings (TPX003: 1).\n"),
            "{marker}: {output:?}"
        );
        let expected: String = ["refund.py", "retry.py"]
            .iter()
            .flat_map(|name| {
                reported.iter().map(move |code| {
                    format!(
                        "warning: ./{name}:2: `{code}` after a comma and a space is part of the \
                         reason and silences nothing; separate codes with a comma alone and the \
                         reason with a space: `# !TPX001,TPX002 reason`\n"
                    )
                })
            })
            .collect();
        assert_eq!(stderr_of(&output), expected, "{marker}");
    }

    // The blanket already silences everything the reason could name.
    let blanket = Scratch::new("marker-space-after-blanket");
    blanket.write(
        "long.py",
        "# !TPX*, TPX003, TPX*: deliberate\n# one two three four five\n# six seven eight nine ten\n",
    );
    let output = blanket.check(&[]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(stderr_of(&output), "", "{output:?}");
}

#[test]
fn volume_marker_warnings_share_eligibility_but_not_suppression() {
    for (kind, code) in [("comment", "TPX001"), ("docstring", "TPX002")] {
        for (prose, over_limit) in [("two words", false), ("three words here", true)] {
            for (suppressed, ignored) in [(false, false), (true, false), (false, true)] {
                let scratch = Scratch::new("volume-marker-eligibility");
                let ignore = if ignored {
                    format!("ignore = [\"{code}\"]\n")
                } else {
                    String::new()
                };
                scratch.write("pyproject.toml", &format!(
                    "[tool.tooprolix]\ncomment-max-volume = 2\ndocstring-max-volume = 2\n{ignore}"
                ));
                let marker = if suppressed {
                    format!("{code},TPX999")
                } else {
                    "TPX999".to_owned()
                };
                let block = if kind == "comment" {
                    format!("# {prose}")
                } else {
                    format!("\"\"\"{prose}\"\"\"")
                };
                scratch.write("input.py", &format!("# !{marker}\n{block}\n"));
                let finding = over_limit && !ignored && !suppressed;
                let warning = over_limit && !ignored;

                for format in ["text", "json"] {
                    let output = scratch.check(&["--format", format]);
                    assert_eq!(output.status.code(), Some(i32::from(finding)), "{output:?}");
                    assert_eq!(
                        stderr_of(&output)
                            .matches("`TPX999` in an opt-out marker")
                            .count(),
                        usize::from(warning),
                        "{kind}, {prose}, suppressed={suppressed}, ignored={ignored}: {output:?}"
                    );
                    if format == "json" {
                        let document: serde_json::Value = serde_json::from_str(stdout_of(&output))
                            .expect("the CLI emits valid JSON");
                        assert_eq!(document["complete"], true);
                        assert_eq!(
                            document["findings"]
                                .as_array()
                                .expect("findings is an array")
                                .len(),
                            usize::from(finding)
                        );
                        if finding {
                            assert_eq!(document["findings"][0]["code"], code);
                            assert_eq!(document["findings"][0]["line"], 2);
                            assert_eq!(document["findings"][0]["end_line"], 2);
                        }
                    } else {
                        assert_eq!(
                            stdout_of(&output).contains(&format!(": {code} ")),
                            finding,
                            "{output:?}"
                        );
                    }
                }
            }
        }
    }
}

// All three codes in one test, so a CLI that always exits 0 cannot pass.
#[test]
fn the_exit_code_says_which_of_the_three_outcomes_happened() {
    // A missing fixture must fail here, not read as "no findings".
    for fixture in ["clean", "broken", "dup-corpus"] {
        let path = repository_root().join("tests/fixtures").join(fixture);
        assert!(path.is_dir(), "fixture tree is missing: {}", path.display());
    }

    let clean = tooprolix(&["check", "tests/fixtures/clean"]);
    let findings = tooprolix(&["check", "tests/fixtures/dup-corpus"]);
    let broken = tooprolix(&["check", "tests/fixtures/broken"]);
    let cannot_start = tooprolix(&["check", "tests/fixtures/does-not-exist"]);

    assert_eq!(clean.status.code(), Some(0), "clean: {clean:?}");
    assert_eq!(
        stdout_of(&clean),
        CLEAN_STDOUT,
        "a clean tree must SAY it is clean; silence is what a crash looks like"
    );

    assert_eq!(findings.status.code(), Some(1), "findings: {findings:?}");
    assert!(
        !stdout_of(&findings).is_empty(),
        "exit 1 with an empty stdout is a finding nobody can act on"
    );

    assert_eq!(broken.status.code(), Some(1), "broken: {broken:?}");
    assert!(
        stdout_of(&broken).contains("TPX002"),
        "the finding of the file that parsed is still being withheld: {:?}",
        stdout_of(&broken)
    );
    assert!(
        stderr_of(&broken).contains("syntax_error.py"),
        "the reason must name the file: {:?}",
        stderr_of(&broken)
    );

    assert_eq!(
        cannot_start.status.code(),
        Some(2),
        "cannot start: {cannot_start:?}"
    );
    assert_eq!(stdout_of(&cannot_start), "");
}

// The finding is first proved real on its own, or this would pass on a fixture with nothing to
// report.
#[test]
fn a_parse_failure_no_longer_withholds_the_findings_of_the_files_that_did_parse() {
    let reachable = tooprolix(&["check", "tests/fixtures/broken/long_docstring.py"]);
    assert_eq!(reachable.status.code(), Some(1), "{reachable:?}");
    assert!(
        stdout_of(&reachable).contains("TPX002"),
        "the fixture has nothing to withhold or to report: {:?}",
        stdout_of(&reachable)
    );

    let whole_tree = tooprolix(&["check", "tests/fixtures/broken"]);

    assert_eq!(whole_tree.status.code(), Some(1), "{whole_tree:?}");
    assert!(
        stdout_of(&whole_tree).contains("TPX002"),
        "the finding of the file that parsed did not survive its broken sibling: {:?}",
        stdout_of(&whole_tree)
    );
    assert!(
        stderr_of(&whole_tree).contains("syntax_error.py"),
        "the run reported findings without saying part of the tree went unread: {:?}",
        stderr_of(&whole_tree)
    );
}

/// A scratch tree outside any git repository, canonicalised against macOS's `/var` symlink.
/// Not committed: its `.gitignore` would hide it, and its duplicates would change this repo's report.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::fs::canonicalize(std::env::temp_dir())
            .expect("the system temporary directory exists")
            .join(format!("tooprolix-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("a scratch tree is creatable");
        Self { root }
    }

    fn write(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.root.join(relative);
        std::fs::create_dir_all(path.parent().expect("a file has a parent"))
            .expect("a scratch directory is creatable");
        std::fs::write(&path, contents).expect("a scratch file is writable");
        path
    }

    fn check(&self, extra: &[&str]) -> Output {
        let mut arguments = vec!["check", "."];
        arguments.extend_from_slice(extra);
        Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .args(arguments)
            .current_dir(&self.root)
            .output()
            .expect("the binary cargo just built is executable")
    }

    /// `tooprolix check <target>` from `relative` inside the scratch tree; `exclude` resolves against
    /// the configuration file, so it must mean the same from any working directory.
    fn check_from(&self, relative: &str, target: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .args(["check", target])
            .current_dir(self.root.join(relative))
            .output()
            .expect("the binary cargo just built is executable")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

// The limits in this repository's own `pyproject.toml` bind its Python; `make test` holds the Rust to them.
#[test]
fn this_repository_passes_its_own_check() {
    let output = tooprolix(&["check", "."]);

    assert_eq!(stdout_of(&output), CLEAN_STDOUT);
    assert_eq!(stderr_of(&output), "");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

/// Too short for `TPX001`; two files that hold it form a `TPX003` cluster.
const SHARED_RATIONALE: &str = "\
import os
# The retry budget is small because the upstream service rate limits us.
# The retry budget is small because the upstream service rate limits us.
";

#[test]
fn an_unreadable_path_is_an_error_and_not_a_clean_tree() {
    let output = tooprolix(&["check", "tests/fixtures/does-not-exist"]);

    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(stdout_of(&output), "");
    assert!(
        stderr_of(&output).contains("does-not-exist"),
        "{:?}",
        stderr_of(&output)
    );
}

#[test]
fn the_findings_are_ordered_and_the_run_is_reproducible() {
    // JSON too: order-dependent ties between equal edges would flap `weakest` and `locations`
    // there while the text stays identical.
    let first = tooprolix(&["check", "tests/fixtures/dup-corpus"]);
    let second = tooprolix(&["check", "tests/fixtures/dup-corpus"]);
    let first_json = tooprolix(&["check", "tests/fixtures/dup-corpus", "--format", "json"]);
    let second_json = tooprolix(&["check", "tests/fixtures/dup-corpus", "--format", "json"]);

    assert_eq!(
        stdout_of(&first),
        stdout_of(&second),
        "two runs over one unchanged tree disagreed"
    );
    assert_eq!(
        stdout_of(&first_json),
        stdout_of(&second_json),
        "two JSON runs over one unchanged tree disagreed"
    );
    assert!(
        stdout_of(&first_json).contains("\"weakest\""),
        "the reproducibility probe is not looking at the weakest edge at all"
    );

    let lines: Vec<&str> = stdout_of(&first).lines().collect();
    assert_eq!(
        lines,
        vec![
            "tests/fixtures/dup-corpus/client.py:2-4: TPX003 same explanation in 3 places: \
             tests/fixtures/dup-corpus/poller.py:2-3, tests/fixtures/dup-corpus/worker.py:2-3 \
             (weakest tests/fixtures/dup-corpus/client.py:2-4 ~ \
             tests/fixtures/dup-corpus/poller.py:2-3, similarity 0.900)",
            "tests/fixtures/dup-corpus/config.py:1-25: TPX002 docstring is 244 words long, over \
             the 200-word limit \u{2014} shorten it, or mark it with `# !TPX002` on the line \
             above it",
            "tests/fixtures/dup-corpus/legacy.py:2-20: TPX001 comment is 238 words long, over \
             the 100-word limit \u{2014} shorten it, or mark it with `# !TPX001` on the line \
             above it",
            "Found 3 findings (TPX001: 1, TPX002: 1, TPX003: 1).",
        ]
    );
}

#[test]
fn a_finding_addresses_the_whole_block_and_not_only_its_first_line() {
    let json = tooprolix(&[
        "check",
        "tests/fixtures/dup-corpus/config.py",
        "--format",
        "json",
    ]);
    let document: serde_json::Value =
        serde_json::from_str(stdout_of(&json)).expect("stdout is one JSON document");
    assert_eq!(document["findings"][0]["line"], 1);
    assert_eq!(document["findings"][0]["end_line"], 25);

    let text = tooprolix(&["check", "tests/fixtures/dup-corpus/config.py"]);

    assert!(
        stdout_of(&text).starts_with("tests/fixtures/dup-corpus/config.py:1-25: TPX002"),
        "the address stops at the first line of a 25-line block: {:?}",
        stdout_of(&text)
    );
}

// The whole line is pinned: a substring check would miss a range dropped from the `weakest` pair
// alone.
#[test]
fn every_address_on_a_cluster_line_carries_the_range() {
    let output = tooprolix(&["check", "tests/fixtures/dup-corpus"]);

    let first = stdout_of(&output)
        .lines()
        .next()
        .expect("the fixture reports a cluster");
    assert_eq!(
        first,
        "tests/fixtures/dup-corpus/client.py:2-4: TPX003 same explanation in 3 places: \
         tests/fixtures/dup-corpus/poller.py:2-3, tests/fixtures/dup-corpus/worker.py:2-3 \
         (weakest tests/fixtures/dup-corpus/client.py:2-4 ~ \
         tests/fixtures/dup-corpus/poller.py:2-3, similarity 0.900)"
    );
}

// `Command::output` gives a pipe, so the explicit `ESC` scan keeps the colour rule if the wording
// changes.
#[test]
fn a_clean_full_run_says_so_and_a_pipe_receives_no_escape_codes() {
    let output = tooprolix(&["check", "tests/fixtures/clean"]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        output.stdout,
        b"All checks passed!\n",
        "stdout was {:?}",
        stdout_of(&output)
    );
    assert!(
        !output.stdout.contains(&0x1b),
        "an ANSI escape reached a pipe: {:?}",
        output.stdout
    );
}

#[test]
fn a_partial_run_with_nothing_to_report_prints_no_success_line() {
    let scratch = Scratch::new("partial-no-success-line");
    scratch.write("broken.py", "def (:\n");

    let output = scratch.check(&[]);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        stdout_of(&output),
        "No findings; check incomplete: 1 file skipped.\n",
        "a tree that was not read whole lost its incomplete summary"
    );
    assert!(
        stderr_of(&output).contains("broken.py"),
        "the skip was not even reported: {:?}",
        stderr_of(&output)
    );
}

#[test]
fn a_single_file_is_checked_and_the_help_says_what_that_misses() {
    let single = tooprolix(&["check", "tests/fixtures/dup-corpus/client.py"]);
    let help = tooprolix(&["--help"]);

    // Its duplicates live in sibling files, which a single-file run never sees.
    assert_eq!(single.status.code(), Some(0), "{single:?}");
    assert_eq!(stdout_of(&single), CLEAN_STDOUT);

    assert_eq!(help.status.code(), Some(0), "{help:?}");
    assert!(
        stdout_of(&help).contains("only finds duplicates inside that file"),
        "--help does not warn that a single-file run is not a verdict on the repository: {}",
        stdout_of(&help)
    );
    for required in [
        "check <path>...",
        "one combined report",
        "one TPX003 input set",
        "same configuration source",
    ] {
        assert!(
            stdout_of(&help).contains(required),
            "--help is missing `{required}`: {}",
            stdout_of(&help)
        );
    }
    assert!(
        stdout_of(&help).contains("words"),
        "--help does not name the unit the limits are measured in: {}",
        stdout_of(&help)
    );
}

#[test]
fn multiple_explicit_paths() {
    let text = tooprolix(&[
        "check",
        "tests/fixtures/dup-corpus/client.py",
        "tests/fixtures/dup-corpus/poller.py",
        "tests/fixtures/dup-corpus/worker.py",
    ]);
    let missing = tooprolix(&[
        "check",
        "tests/fixtures/dup-corpus/client.py",
        "tests/fixtures/does-not-exist",
    ]);
    let json = tooprolix(&[
        "check",
        "tests/fixtures/dup-corpus/client.py",
        "--format",
        "json",
        "tests/fixtures/dup-corpus/poller.py",
        "tests/fixtures/dup-corpus/worker.py",
    ]);

    assert_eq!(text.status.code(), Some(1), "{text:?}");
    let lines: Vec<&str> = stdout_of(&text).lines().collect();
    assert_eq!(
        lines.len(),
        2,
        "stdout is not one finding plus one summary: {lines:#?}"
    );
    assert!(
        lines[0].starts_with("tests/fixtures/dup-corpus/client.py:2-4: TPX003 ")
            && lines[0].contains("poller.py:2-3")
            && lines[0].contains("worker.py:2-3")
            && lines[0].contains("same explanation in 3 places"),
        "the three explicit files did not form one TPX003 input set: {lines:#?}"
    );
    assert_eq!(lines[1], "Found 1 findings (TPX003: 1).");
    assert_eq!(stderr_of(&text), "");

    assert_eq!(json.status.code(), Some(1), "{json:?}");
    assert_eq!(stderr_of(&json), "");
    let document: serde_json::Value =
        serde_json::from_str(stdout_of(&json)).expect("stdout is one JSON document");
    assert_eq!(document["schema_version"], "2");
    assert_eq!(document["complete"], true);
    assert_eq!(document["findings"].as_array().map(Vec::len), Some(1));
    assert_eq!(document["findings"][0]["code"], "TPX003");
    assert_eq!(
        document["findings"][0]["locations"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );

    assert_eq!(missing.status.code(), Some(2), "{missing:?}");
    assert_eq!(stdout_of(&missing), "", "{missing:?}");
    assert!(stderr_of(&missing).contains("does-not-exist"));
}

#[test]
#[cfg(unix)]
fn skipped_symlinks_to_one_target_are_reported_once_per_entry() {
    let scratch = Scratch::new("shared-symlink-target");
    scratch.write("data.txt", "");
    for dir in ["a", "b"] {
        let root = scratch.root.join(dir);
        std::fs::create_dir(&root).expect("a scratch directory is creatable");
        std::os::unix::fs::symlink("../data.txt", root.join("link.py"))
            .expect("a symlink is creatable");
    }

    let both = ["a/link.py", "b/link.py"];
    for (roots, expected) in [
        (["a", "./a"], &both[..1]),
        (["b", "a"], &both[..]),
        (["a", "b"], &both[..]),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .arg("check")
            .args(roots)
            .args(["--format", "json"])
            .current_dir(&scratch.root)
            .output()
            .expect("the binary cargo just built is executable");
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let document = document_of(&output);
        assert_eq!(document["complete"], false, "{document}");
        let skipped: Vec<&str> = document["skipped"]
            .as_array()
            .expect("skipped is an array")
            .iter()
            .map(|entry| entry["path"].as_str().expect("a skipped path"))
            .collect();
        assert_eq!(skipped, expected, "{roots:?}");
    }
}

#[test]
#[cfg(unix)]
fn explicit_socket_aliases_are_skipped_once() {
    let scratch = Scratch::new("socket");
    let _listener = std::os::unix::net::UnixListener::bind(scratch.root.join("pipe.py"))
        .expect("a Unix socket is creatable");

    for link in ["link.py", "other.py"] {
        std::os::unix::fs::symlink("pipe.py", scratch.root.join(link))
            .expect("a symlink is creatable");
    }

    for (paths, alias, expected) in [
        (vec!["pipe.py", "./pipe.py"], "PIPE.py", vec!["pipe.py"]),
        (
            vec!["link.py", "./link.py", "other.py"],
            "LINK.py",
            vec!["link.py", "other.py"],
        ),
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_tooprolix"));
        command.arg("check").args(paths);
        if scratch.root.join(alias).exists() {
            command.arg(alias);
        }
        let output = command
            .arg("--format=json")
            .current_dir(&scratch.root)
            .output()
            .expect("the binary cargo just built is executable");

        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let document = document_of(&output);
        assert_eq!(document["complete"], false, "{document}");
        let skipped: Vec<&str> = document["skipped"]
            .as_array()
            .expect("skipped is an array")
            .iter()
            .map(|entry| entry["path"].as_str().expect("a skipped path"))
            .collect();
        assert_eq!(skipped, expected, "{document}");
    }
}

#[test]
#[cfg(unix)]
fn explicit_path_wins_over_walked_duplicate() {
    let scratch = Scratch::new("explicit-wins");
    scratch.write("visible.py", &long_comment("visible retry policy"));
    scratch.write("excluded.py", &long_comment("excluded retry policy"));
    scratch.write("sub/.keep", "");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"excluded.py\"]\n",
    );
    std::os::unix::fs::symlink(
        scratch.root.join("visible.py"),
        scratch.root.join("alias.py"),
    )
    .expect("a symlink is creatable");

    // The explicit spelling replaces the walked copy but not the skipped-symlink refusal; the
    // explicitly named excluded file still leaves `excluded`.
    let output = scratch.check(&[
        "visible.py",
        "./visible.py",
        "alias.py",
        "sub/../visible.py",
        "excluded.py",
        "--format",
        "json",
    ]);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stderr_of(&output).contains("alias.py"),
        "the skipped alias is not named: {output:?}"
    );
    let document: serde_json::Value =
        serde_json::from_str(stdout_of(&output)).expect("stdout is one JSON document");
    assert_eq!(document["complete"], false, "{document:#}");
    assert_eq!(
        document["skipped"].as_array().map(Vec::len),
        Some(1),
        "{document:#}"
    );
    assert!(
        document["skipped"][0]["path"]
            .as_str()
            .is_some_and(|path| path.ends_with("alias.py")),
        "the refusal channel does not retain the alias: {document:#}"
    );
    assert_eq!(document["excluded"].as_array().map(Vec::len), Some(0));
    let paths: Vec<&str> = document["findings"]
        .as_array()
        .expect("findings is an array")
        .iter()
        .filter(|finding| finding["code"] == "TPX001")
        .map(|finding| finding["path"].as_str().expect("a finding path"))
        .collect();
    assert_eq!(paths, vec!["excluded.py", "visible.py"]);
}

#[test]
fn conflicting_explicit_path_configurations() {
    let scratch = Scratch::new("conflicting-configs");
    scratch.write("one/a.py", &long_comment("first project retry policy"));
    scratch.write("two/b.py", &long_comment("second project retry policy"));
    scratch.write(
        "one/pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 5\n",
    );
    scratch.write(
        "two/pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 6\n",
    );

    let forward = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(["check", "one/a.py", "two/b.py"])
        .current_dir(&scratch.root)
        .output()
        .expect("the binary cargo just built is executable");
    let reverse = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(["check", "two/b.py", "one/a.py"])
        .current_dir(&scratch.root)
        .output()
        .expect("the binary cargo just built is executable");

    for output in [&forward, &reverse] {
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert_eq!(stdout_of(output), "", "{output:?}");
        for expected in [
            "one/a.py",
            "two/b.py",
            "one/pyproject.toml",
            "two/pyproject.toml",
        ] {
            assert!(
                stderr_of(output).contains(expected),
                "the conflict does not name {expected}: {}",
                stderr_of(output)
            );
        }
    }
}

#[test]
fn explicit_paths_without_tool_tables_share_the_default_configuration() {
    let scratch = Scratch::new("default-config-sources");
    for directory in ["one", "two"] {
        scratch.write(
            &format!("{directory}/pyproject.toml"),
            "[project]\nname = \"example\"\n",
        );
        scratch.write(&format!("{directory}/x.py"), "x = 1\n");
    }
    scratch.write("no-project/x.py", "x = 1\n");

    for second in ["two/x.py", "no-project/x.py"] {
        let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .args(["check", "one/x.py", second, "--format", "json"])
            .current_dir(&scratch.root)
            .output()
            .expect("the binary cargo just built is executable");
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(stderr_of(&output), "");
        let document = document_of(&output);
        assert_eq!(document["complete"], true);
        for field in ["findings", "skipped", "excluded"] {
            assert_eq!(document[field], serde_json::json!([]), "{document}");
        }
    }
}

// A workspace keeps one `pyproject.toml` per package, and only the root one configures tooprolix.
#[test]
fn a_nested_pyproject_without_the_table_leaves_the_one_above_in_force() {
    let scratch = Scratch::new("nested-without-table");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 10\nexclude = [\"./packages/billing/gen\"]\n",
    );
    scratch.write("app.py", "NAME = \"shop\"\n");
    let long = "# The bank declines a fourth attempt on one day, so the charge waits.\nx = 1\n";
    scratch.write("packages/billing/charge.py", long);
    scratch.write("packages/billing/gen/stub.py", long);
    let check = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .arg("check")
            .args(arguments)
            .args(["--format", "json"])
            .current_dir(&scratch.root)
            .output()
            .expect("the binary cargo just built is executable");
        assert_eq!(stderr_of(&output), "", "{arguments:?}");
        let paths: Vec<_> = document_of(&output)["findings"]
            .as_array()
            .expect("findings is an array")
            .iter()
            .map(|finding| finding["path"].as_str().expect("a path").to_owned())
            .collect();
        (output.status.code(), paths)
    };
    let reported = (Some(1), vec!["packages/billing/charge.py".to_owned()]);
    // A second one on the way up: the search must not stop after skipping the first.
    scratch.write("packages/pyproject.toml", "[project]\n");

    for tableless in ["", "[project]\nname = \"billing\"\n", "[tool.ruff]\n"] {
        scratch.write("packages/billing/pyproject.toml", tableless);
        for arguments in [
            &["packages/billing"][..],
            &["packages/billing/charge.py"],
            &["app.py", "packages/billing/charge.py"],
            &["packages/billing/charge.py", "app.py"],
        ] {
            assert_eq!(check(arguments), reported, "{tableless:?} {arguments:?}");
        }
    }

    scratch.write("packages/billing/pyproject.toml", "[tool.tooprolix]\n");
    assert_eq!(
        check(&["packages/billing"]),
        (Some(0), vec![]),
        "an empty table is how a package asks for the defaults"
    );
}

#[test]
fn explicit_path_configuration_errors_preserve_argument_order_before_walking() {
    let scratch = Scratch::new("config-error-order");
    for directory in ["one", "two"] {
        scratch.write(
            &format!("{directory}/pyproject.toml"),
            "[tool.tooprolix]\ncomment-max-volume = 5\n",
        );
        scratch.write(&format!("{directory}/x.py"), "x = 1\n");
    }
    scratch.write("malformed/pyproject.toml", "[tool.tooprolix\n");
    scratch.write("malformed/x.py", "x = 1\n");
    scratch.write("malformed/package/pyproject.toml", "[project]\n");
    scratch.write("malformed/package/x.py", "x = 1\n");
    scratch.write(
        "bad-glob/pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"[\"]\n",
    );
    scratch.write("bad-glob/x.py", "x = 1\n");
    scratch.write("default/x.py", "x = 1\n");
    scratch.write("no-table/pyproject.toml", "[project]\nname = \"example\"\n");
    scratch.write("no-table/x.py", "x = 1\n");
    let cases: &[(&[&str], &str, &str)] = &[
        (
            &["one/x.py", "malformed/x.py"],
            "TOML parse error",
            "different configuration sources",
        ),
        (
            &["one/x.py", "malformed/package/x.py"],
            "TOML parse error",
            "different configuration sources",
        ),
        (
            &["one/x.py", "bad-glob/x.py"],
            "exclude",
            "different configuration sources",
        ),
        (
            &["one/x.py", "two/x.py", "malformed/x.py"],
            "different configuration sources",
            "TOML parse error",
        ),
        (
            &["default/missing.py", "one/x.py"],
            "default/missing.py: no such file or directory",
            "different configuration sources",
        ),
        (
            &["one/x.py", "default/missing.py", "malformed/x.py"],
            "default/missing.py: no such file or directory",
            "different configuration sources",
        ),
        (
            &["default/missing.py", "malformed/x.py"],
            "default/missing.py: no such file or directory",
            "TOML parse error",
        ),
        (
            &["one/x.py", "no-table/x.py"],
            "no [tool.tooprolix] found",
            "no pyproject.toml",
        ),
        (
            &["default/missing.py", "default/x.py"],
            "no such file or directory",
            "different configuration sources",
        ),
    ];
    for (paths, expected, absent) in cases {
        let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .arg("check")
            .args(*paths)
            .args(["--format", "json"])
            .current_dir(&scratch.root)
            .output()
            .expect("the binary cargo just built is executable");
        assert_eq!(output.status.code(), Some(2), "{paths:?}: {output:?}");
        assert_eq!(stdout_of(&output), "", "{paths:?}");
        assert!(
            stderr_of(&output).contains(expected),
            "{paths:?}: {output:?}"
        );
        assert!(
            !stderr_of(&output).contains(absent),
            "{paths:?}: {output:?}"
        );
    }
}

#[test]
#[cfg(unix)]
fn a_symlinked_configuration_keeps_its_discovered_identity_and_exclude_base() {
    let scratch = Scratch::new("symlink-config-source");
    let config = scratch.write(
        "original/pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 0\nexclude = [\"./hidden.py\"]\n",
    );
    for directory in ["original", "linked"] {
        scratch.write(&format!("{directory}/x.py"), "# alpha beta gamma\n");
        scratch.write(&format!("{directory}/hidden.py"), "def invalid(:\n");
    }
    std::os::unix::fs::symlink(config, scratch.root.join("linked/pyproject.toml"))
        .expect("a symlink is creatable");

    let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(["check", "linked", "--format", "json"])
        .current_dir(&scratch.root)
        .output()
        .expect("the binary cargo just built is executable");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(stderr_of(&output), "");
    let document = document_of(&output);
    assert_eq!(document["complete"], true);
    assert_eq!(document["skipped"], serde_json::json!([]));
    assert_eq!(
        document["excluded"],
        serde_json::json!(["linked/hidden.py"])
    );
    assert_eq!(document["findings"].as_array().map(Vec::len), Some(1));
    assert_eq!(document["findings"][0]["path"], "linked/x.py");
    assert_eq!(document["findings"][0]["code"], "TPX001");

    let conflict = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(["check", "original/x.py", "linked/x.py", "--format", "json"])
        .current_dir(&scratch.root)
        .output()
        .expect("the binary cargo just built is executable");
    assert_eq!(conflict.status.code(), Some(2), "{conflict:?}");
    assert_eq!(stdout_of(&conflict), "");
    for expected in [
        "different configuration sources",
        "original/pyproject.toml",
        "linked/pyproject.toml",
    ] {
        assert!(stderr_of(&conflict).contains(expected), "{conflict:?}");
    }
}

#[test]
fn a_directory_and_a_dot_are_the_same_walk() {
    let dot = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(["check", "."])
        .current_dir(repository_root().join("tests/fixtures/dup-corpus"))
        .output()
        .expect("the binary cargo just built is executable");
    let named = tooprolix(&["check", "tests/fixtures/dup-corpus"]);

    // Only the path prefix differs.
    assert_eq!(dot.status.code(), named.status.code());
    let rebased = stdout_of(&named).replace("tests/fixtures/dup-corpus/", "./");
    assert_eq!(stdout_of(&dot), rebased);
}

#[test]
fn the_reported_path_is_the_one_the_user_typed() {
    let output = tooprolix(&["check", "tests/fixtures/dup-corpus/config.py"]);

    assert!(
        stdout_of(&output).starts_with("tests/fixtures/dup-corpus/config.py:1-25: TPX002"),
        "{:?}",
        stdout_of(&output)
    );
}

#[test]
fn a_non_python_file_named_directly_is_an_error() {
    let output = tooprolix(&["check", "README.md"]);

    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        stderr_of(&output).contains("README.md"),
        "{:?}",
        stderr_of(&output)
    );
}

#[test]
fn a_directory_with_no_python_is_reported_rather_than_scored_clean() {
    let empty = repository_root().join("target/tests/empty-tree");
    std::fs::create_dir_all(&empty).expect("the scratch tree is creatable");
    let _ = std::fs::write(empty.join("notes.txt"), "not python\n");

    let output = tooprolix(&["check", "target/tests/empty-tree"]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    // The success line still prints and the warning keeps it honest, as ruff does for a directory
    // with no `.py` files.
    assert_eq!(stdout_of(&output), CLEAN_STDOUT);
    assert!(
        stderr_of(&output).contains("no Python files"),
        "a walk that measured nothing reported success without saying it measured nothing: {:?}",
        stderr_of(&output)
    );
}

#[test]
fn the_json_document_is_valid_versioned_and_carries_both_shapes() {
    let output = tooprolix(&["check", "tests/fixtures/dup-corpus", "--format", "json"]);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let document: serde_json::Value =
        serde_json::from_str(stdout_of(&output)).expect("stdout is one JSON document");

    let mut keys: Vec<&str> = document
        .as_object()
        .expect("the document is an object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "complete",
            "excluded",
            "findings",
            "schema_version",
            "skipped"
        ],
        "the schema-v2 top-level shape changed: {document:#}"
    );
    assert_eq!(document["schema_version"], "2");
    let findings = document["findings"]
        .as_array()
        .expect("findings is an array");
    assert_eq!(findings.len(), 3, "{document:#}");

    let cluster = &findings[0];
    assert_eq!(cluster["code"], "TPX003");
    assert_eq!(cluster["path"], "tests/fixtures/dup-corpus/client.py");
    assert_eq!(cluster["line"], 2);
    assert_eq!(cluster["end_line"], 4);
    assert_eq!(cluster["prose_kind"], "comment");
    assert_eq!(
        cluster["locations"].as_array().map(std::vec::Vec::len),
        Some(3),
        "the cluster lost members on the way into JSON"
    );
    assert_eq!(
        cluster["weakest"]["first"]["path"],
        "tests/fixtures/dup-corpus/client.py"
    );
    assert_eq!(
        cluster["weakest"]["second"]["path"],
        "tests/fixtures/dup-corpus/poller.py"
    );
    assert!(
        cluster["weakest"]["similarity"].as_f64().expect("a score") < 1.0,
        "a reworded copy scored as an exact one"
    );
    assert!(
        cluster.get("words").is_none() && cluster.get("max_volume").is_none(),
        "the cluster shape carries dead volume fields: {cluster:#}"
    );

    let docstring = &findings[1];
    assert_eq!(docstring["code"], "TPX002");
    assert_eq!(docstring["prose_kind"], "docstring");
    assert_eq!(docstring["words"], 244);
    assert_eq!(docstring["max_volume"], 200);
    assert!(
        docstring.get("locations").is_none(),
        "the single-block shape carries a dead cluster field: {docstring:#}"
    );
    assert_eq!(findings[2]["code"], "TPX001");

    // Each JSON message equals its text line; the text summary has no JSON twin. Length first,
    // since `zip` stops at the shorter side.
    let text = tooprolix(&["check", "tests/fixtures/dup-corpus"]);
    let lines: Vec<&str> = stdout_of(&text).lines().collect();
    assert_eq!(lines.len(), findings.len() + 1, "{lines:#?}");
    for (finding, line) in findings.iter().zip(&lines) {
        assert_eq!(finding["message"], *line);
    }
    assert_eq!(
        lines.last(),
        Some(&"Found 3 findings (TPX001: 1, TPX002: 1, TPX003: 1).")
    );
}

#[test]
fn the_json_document_parses_in_python() {
    let output = tooprolix(&["check", "tests/fixtures/dup-corpus", "--format", "json"]);

    let python = Command::new("uv")
        .args([
            "run",
            "python3",
            "-c",
            "import json,sys; d=json.load(sys.stdin); print(d['schema_version'], len(d['findings']), d['complete'])",
        ])
        .current_dir(repository_root())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write as _;
            child
                .stdin
                .take()
                .expect("stdin was piped")
                .write_all(&output.stdout)?;
            child.wait_with_output()
        })
        .expect("uv run python3 is available in this environment");

    assert!(python.status.success(), "{python:?}");
    // A plain key lookup: a document without `complete` raises `KeyError` instead of reading as
    // fully measured.
    assert_eq!(stdout_of(&python).trim(), "2 3 True");
}

// The paired opt-out: "marked is silent" passes on a rule that never fires and "unmarked fires" on a
// marker never read, so both are asserted together.
#[test]
fn a_marker_silences_its_own_block_and_only_its_own_rule() {
    let output = tooprolix(&["check", "tests/fixtures/optout"]);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let lines: Vec<&str> = stdout_of(&output).lines().collect();
    let (summary, findings) = lines.split_last().expect("findings plus a summary");
    assert_eq!(
        *summary, "Found 4 findings (TPX001: 3, TPX002: 1).",
        "the final line is not the expected summary: {lines:#?}"
    );
    let flagged: Vec<&str> = findings
        .iter()
        .map(|line| {
            line.strip_prefix("tests/fixtures/optout/")
                .expect("every line before the summary is a fixture finding")
        })
        .collect();

    assert_eq!(
        flagged
            .iter()
            .map(|line| line.split(':').next().expect("a file name"))
            .collect::<Vec<_>>(),
        vec![
            "comment_mistyped.py",
            "comment_unmarked.py",
            "comment_wrong_code.py",
            "docstring_unmarked.py",
        ],
        "got {flagged:#?}"
    );

    assert!(
        stderr_of(&output).contains("`TPX999` in an opt-out marker is not a rule code"),
        "an unknown code in a marker was swallowed: {:?}",
        stderr_of(&output)
    );
    assert!(
        stdout_of(&output).contains("comment_mistyped.py:6-19: TPX001"),
        "an unknown code in a marker silenced a real rule: {}",
        stdout_of(&output)
    );
}

// Each case has a control that must fire.
#[test]
fn ordinary_prose_is_not_swallowed_by_a_marker_shaped_comment() {
    // Exactly the limit: only the words of the line above take the block over it.
    let body = format!("# {}\n", "word ".repeat(100));
    // Separate trees, or the shared prose would form a TPX003 cluster.
    let control = Scratch::new("prose-control");
    control.write(
        "control.py",
        &format!("x = 1\n# a plain first line\n{body}"),
    );
    let scratch = Scratch::new("prose-not-eaten");
    scratch.write(
        "exclamation.py",
        &format!("x = 1\n# !important: never cache this response\n{body}"),
    );
    // Foreign tokens matching `[A-Z]+[0-9]+` (`HTTP2`, `SHA256`) are not our codes either.
    let foreign = Scratch::new("prose-not-eaten-foreign");
    foreign.write(
        "http2.py",
        &format!("x = 1\n# !HTTP2 is mandatory for this endpoint\n{body}"),
    );

    // Distinct docstrings, or they would form a TPX003 cluster naming the same files.
    let docstring = |subject: &str| {
        format!(
            "\"\"\"Overview.\n{}\"\"\"\n",
            format!(
                "The {subject} is read once per batch because two reads straddle a boundary.\n"
            )
            .repeat(30)
        )
    };
    let bom = Scratch::new("prose-not-eaten-bom");
    bom.write("capable.py", &docstring("clock"));
    bom.write("marked.py", &format!("# !TPX002\n{}", docstring("ledger")));
    bom.write(
        "bom_marked.py",
        &format!("\u{feff}# !TPX002\n{}", docstring("cursor")),
    );

    let control_output = control.check(&[]);
    let output = scratch.check(&[]);
    let foreign_output = foreign.check(&[]);
    let bom_output = bom.check(&[]);

    assert!(
        stdout_of(&control_output).contains("TPX001"),
        "the fixture cannot demonstrate a suppression it never triggers: {}",
        stdout_of(&control_output)
    );
    assert!(
        stdout_of(&output).contains("TPX001"),
        "an ordinary English comment beginning with `!` silenced a whole block: {:?} / {:?}",
        stdout_of(&output),
        stderr_of(&output)
    );
    assert!(
        stdout_of(&foreign_output).contains("TPX001"),
        "a comment about HTTP/2 silenced a whole block: {:?} / {:?}",
        stdout_of(&foreign_output),
        stderr_of(&foreign_output)
    );
    assert_eq!(
        stderr_of(&foreign_output),
        "",
        "a comment about HTTP/2 was reported as a mistyped marker: {:?}",
        stderr_of(&foreign_output)
    );

    // `bom_marked.py` must behave like `marked.py`, not like `capable.py`.
    assert!(
        stdout_of(&bom_output).contains("capable.py:1-32: TPX002"),
        "the BOM fixture cannot demonstrate anything: {}",
        stdout_of(&bom_output)
    );
    // `./` prefix: `marked.py` is a substring of `bom_marked.py`.
    assert!(
        !stdout_of(&bom_output).contains("./marked.py"),
        "the plain marker stopped working: {}",
        stdout_of(&bom_output)
    );
    assert!(
        !stdout_of(&bom_output).contains("./bom_marked.py"),
        "a UTF-8 byte order mark silently defeated a correct marker: {}",
        stdout_of(&bom_output)
    );
}

#[test]
fn a_word_in_the_reason_cannot_silence_a_rule_the_marker_never_named() {
    // Still over the limit and multi-line without its marker line, so "no finding" is unambiguous.
    let body = format!("# {}\n", "word ".repeat(45)).repeat(4);
    let capable = Scratch::new("reason-capable");
    capable.write("c0.py", &body);
    // Control: the marker still works.
    let plain = Scratch::new("reason-plain");
    plain.write(
        "c1.py",
        &format!("# !TPX002 blanket would be overkill here\n{body}"),
    );
    let blanket = Scratch::new("reason-blanket");
    blanket.write(
        "c2.py",
        &format!("# !TPX002 TPX* would be overkill here\n{body}"),
    );
    let code = Scratch::new("reason-code");
    code.write(
        "c4.py",
        &format!("# !TPX002 TPX001 was fixed above\n{body}"),
    );
    // A starred form inside the comma list must warn.
    let starred = Scratch::new("reason-starred");
    starred.write("c3.py", &format!("# !TPX002,TPX0*\n{body}"));

    let c0 = capable.check(&[]);
    let c1 = plain.check(&[]);
    let c2 = blanket.check(&[]);
    let c4 = code.check(&[]);
    let c3 = starred.check(&[]);

    // The fixture fires, also under a marker for another rule.
    assert!(
        stdout_of(&c0).contains("TPX001"),
        "the fixture cannot demonstrate a suppression it never triggers: {}",
        stdout_of(&c0)
    );
    assert!(
        stdout_of(&c1).contains("TPX001"),
        "a TPX002 marker silenced TPX001: {}",
        stdout_of(&c1)
    );

    assert!(
        stdout_of(&c2).contains("TPX001"),
        "`TPX*` in the reason position set the blanket: {:?} / {:?}",
        stdout_of(&c2),
        stderr_of(&c2)
    );
    assert!(
        stdout_of(&c4).contains("TPX001"),
        "a code named in the reason position silenced its rule: {:?} / {:?}",
        stdout_of(&c4),
        stderr_of(&c4)
    );

    assert!(
        stdout_of(&c3).contains("TPX001"),
        "`TPX0*` suppressed a rule: {}",
        stdout_of(&c3)
    );
    assert!(
        stderr_of(&c3).contains("`TPX0*`"),
        "a starred form inside a comma list said nothing: {:?}",
        stderr_of(&c3)
    );
}

// 1. the 0.1.0 marker warns, in both positions it can occupy;
// 2. it silences nothing;
// 3. it does not change the exit code, in either direction;
// 4. a working marker produces no warning at all.
#[test]
fn a_comment_that_was_aiming_at_a_marker_is_reported_without_changing_the_outcome() {
    let long_comment =
        "# The cache is warmed at start because a cold read costs whole seconds.\n".repeat(20);
    let long_docstring = format!(
        "def process(batch):\n{}    \"\"\"Overview.\n{}    \"\"\"\n",
        "",
        "    Clocks are read once per batch because two reads straddle a boundary.\n".repeat(30)
    );

    // Above a comment run the dead marker becomes the run's first line; above a docstring it stays
    // a separate comment.
    let loud = Scratch::new("near-miss-loud");
    loud.write(
        "comment.py",
        &format!("# tooprolix: noqa TPX001\n{long_comment}"),
    );
    loud.write(
        "docstring.py",
        &long_docstring.replace(
            "def process(batch):\n",
            "def process(batch):\n    # tooprolix: noqa TPX002\n",
        ),
    );

    // The working marker: silenced, and silent.
    let quiet = Scratch::new("near-miss-quiet");
    quiet.write("comment.py", &format!("# !TPX001\n{long_comment}"));
    quiet.write(
        "docstring.py",
        &long_docstring.replace(
            "def process(batch):\n",
            "def process(batch):\n    # !TPX002\n",
        ),
    );

    // Over a block that is not a finding: the warning alone must not move the exit code.
    let clean = Scratch::new("near-miss-clean");
    clean.write(
        "short.py",
        "# TPX001 remember to shorten this one day\n\
         # one two three four five six seven eight\n\
         # nine ten eleven twelve thirteen fourteen fifteen sixteen\n",
    );

    // The 0.1.0 blanket marker carries no code; dead, its two words turn a 99-word run into 101.
    let legacy = Scratch::new("near-miss-legacy");
    legacy.write(
        "blanket.py",
        &format!("x = 1\n# tooprolix: noqa\n# {}\n", "word ".repeat(99)),
    );
    let legacy_control = Scratch::new("near-miss-legacy-control");
    legacy_control.write("blanket.py", &format!("x = 1\n# {}\n", "word ".repeat(99)));

    let loud_output = loud.check(&[]);
    let quiet_output = quiet.check(&[]);
    let clean_output = clean.check(&[]);
    let legacy_output = legacy.check(&[]);
    let legacy_control_output = legacy_control.check(&[]);

    // (1) Both positions warn, naming file, line and form.
    assert!(
        stderr_of(&loud_output).contains("comment.py:1: this is not an opt-out marker"),
        "a dead marker absorbed into a comment run went unreported: {:?}",
        stderr_of(&loud_output)
    );
    assert!(
        stderr_of(&loud_output).contains("docstring.py:2: this is not an opt-out marker"),
        "a dead marker above a docstring went unreported: {:?}",
        stderr_of(&loud_output)
    );
    assert!(
        stderr_of(&loud_output).contains("`# !TPX001`"),
        "the warning does not say what to write instead: {:?}",
        stderr_of(&loud_output)
    );

    // (2) and (3)
    assert_eq!(loud_output.status.code(), Some(1), "{loud_output:?}");
    assert!(
        stdout_of(&loud_output).contains("TPX001") && stdout_of(&loud_output).contains("TPX002"),
        "the 0.1.0 marker still suppressed something: {}",
        stdout_of(&loud_output)
    );

    // (3) with no finding to hide behind: still exit 0.
    assert_eq!(clean_output.status.code(), Some(0), "{clean_output:?}");
    assert_eq!(
        stdout_of(&clean_output),
        CLEAN_STDOUT,
        "the near-miss manufactured a finding: {}",
        stdout_of(&clean_output)
    );
    assert!(
        stderr_of(&clean_output).contains("short.py:1: this is not an opt-out marker"),
        "a near-miss over a clean block said nothing: {:?}",
        stderr_of(&clean_output)
    );

    // (4)
    assert_eq!(quiet_output.status.code(), Some(0), "{quiet_output:?}");
    assert_eq!(stdout_of(&quiet_output), CLEAN_STDOUT);
    assert_eq!(
        stderr_of(&quiet_output),
        "",
        "a working marker was reported as a near-miss: {:?}",
        stderr_of(&quiet_output)
    );

    // The dead blanket: the control is silent, so the finding comes from the marker's own words.
    assert_eq!(
        stdout_of(&legacy_control_output),
        CLEAN_STDOUT,
        "the control fires on its own, so it cannot show what the dead marker added: {}",
        stdout_of(&legacy_control_output)
    );
    assert!(
        stderr_of(&legacy_output).contains("blanket.py:2: this is not an opt-out marker"),
        "the 0.1.0 blanket marker went completely unreported: {:?}",
        stderr_of(&legacy_output)
    );
}

#[test]
fn a_near_miss_is_reported_once_per_physical_line() {
    let scratch = Scratch::new("near-miss-once");
    scratch.write(
        "input.py",
        "# TPX002\n\"\"\"Module summary.\"\"\"\n\ndef process():\n    # TPX002\n    \"\"\"Function summary.\"\"\"\n    pass\n",
    );

    for format in ["text", "json"] {
        let output = scratch.check(&["--format", format]);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let warnings: Vec<&str> = stderr_of(&output)
            .lines()
            .filter(|line| line.contains("this is not an opt-out marker"))
            .collect();
        assert_eq!(warnings.len(), 2, "{output:?}");
        assert!(warnings[0].contains("input.py:1:"), "{warnings:?}");
        assert!(warnings[1].contains("input.py:5:"), "{warnings:?}");
    }
}

#[test]
fn the_walk_respects_gitignore_and_the_fixture_can_prove_it() {
    let scratch = Scratch::new("gitignore");
    scratch.write("visible.py", SHARED_RATIONALE);
    let hidden = scratch.write("vendor/copy.py", SHARED_RATIONALE);
    assert!(
        hidden.is_file(),
        "the ignored file must exist to be ignored"
    );

    // Without a .gitignore first, to show the pair really is a finding.
    let uncovered = scratch.check(&[]);
    scratch.write(".gitignore", "vendor/\n");
    let covered = scratch.check(&[]);

    assert_eq!(uncovered.status.code(), Some(1), "{uncovered:?}");
    assert!(
        stdout_of(&uncovered).contains("TPX003"),
        "the fixture cannot demonstrate an exclusion it never triggers: {}",
        stdout_of(&uncovered)
    );
    assert_eq!(covered.status.code(), Some(0), "{covered:?}");
    assert_eq!(
        stdout_of(&covered),
        CLEAN_STDOUT,
        "a .gitignore'd file was scanned: {}",
        stdout_of(&covered)
    );
}

// Otherwise one commit can pass or fail by the directory it was cloned into.
#[test]
fn a_gitignore_above_the_repository_root_is_not_applied() {
    let scratch = Scratch::new("gitignore-above");
    scratch.write(".gitignore", "build/\n");
    scratch.write("repo/.gitignore", "own/\n");
    for file in ["build/a.py", "own/b.py", "pkg/build/c.py"] {
        scratch.write(&format!("repo/{file}"), &long_comment(file));
    }
    let found = |from: &str, target: &str| {
        let output = scratch.check_from(from, target);
        ["a.py", "b.py", "c.py"]
            .into_iter()
            .filter(|name| stdout_of(&output).contains(&format!("{name}:")))
            .collect::<Vec<_>>()
    };

    // Without git there is no root to stop at, so every `.gitignore` above counts.
    assert!(found("repo", ".").is_empty());

    // A linked worktree and a submodule have a `.git` file.
    scratch.write("repo/.git", "gitdir: elsewhere\n");
    assert_eq!(found("repo", "."), ["a.py", "c.py"]);
    assert_eq!(found("", "repo/pkg"), ["c.py"]);

    std::fs::remove_file(scratch.root.join("repo/.git")).expect("the file was just written");
    for marker in ["repo/.jj", "repo/.git"] {
        let marker = scratch.root.join(marker);
        std::fs::create_dir(&marker).expect("a directory");
        assert_eq!(found("repo", "."), ["a.py", "c.py"], "{marker:?}");
        std::fs::remove_dir(&marker).expect("the directory was just created");
    }
    scratch.write("repo/.git/HEAD", "");

    // A nested repository ends the search for its own files only.
    scratch.write(".git/HEAD", "");
    scratch.write("build/d.py", &long_comment("d"));
    assert_eq!(found("", "."), ["a.py", "c.py"]);
    assert!(!stdout_of(&scratch.check(&[])).contains("d.py"));
}

// A linked worktree's `.git` is a file, and its excludes live in the main checkout's git directory.
#[test]
fn a_linked_worktree_respects_the_shared_info_exclude() {
    let scratch = Scratch::new("worktree-exclude");
    scratch.write("main/.git/info/exclude", "scratch/\n");
    scratch.write("main/.git/worktrees/linked/commondir", "../..\n");
    scratch.write("linked/visible.py", &long_comment("visible"));
    scratch.write("linked/scratch/notes.py", &long_comment("scratch"));

    // Without the `.git` file first, to show both files really are findings.
    let unlinked = scratch.check_from("linked", ".");
    let git_dir = scratch.root.join("main/.git/worktrees/linked");
    scratch.write("linked/.git", &format!("gitdir: {}\n", git_dir.display()));
    let linked = scratch.check_from("linked", ".");

    assert!(stdout_of(&unlinked).contains("visible.py"), "{unlinked:?}");
    assert!(stdout_of(&unlinked).contains("notes.py"), "{unlinked:?}");
    assert!(stdout_of(&linked).contains("visible.py"), "{linked:?}");
    assert!(!stdout_of(&linked).contains("notes.py"), "{linked:?}");
}

// `0` bans every comment and docstring, a wordless one too: `# ---` and `"..."` passed as 0 words.
#[test]
fn a_zero_limit_bans_prose_without_words() {
    let scratch = Scratch::new("wordless-ban");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 0\ndocstring-max-volume = 0\n",
    );
    scratch.write("a.py", "\"...\"\n# ---\n");

    let output = scratch.check(&[]);

    assert!(
        stdout_of(&output).ends_with("Found 2 findings (TPX001: 1, TPX002: 1).\n"),
        "{output:?}"
    );
}

// The link used to be dropped from `excluded` when its target was measured.
#[cfg(unix)]
#[test]
fn an_excluded_symlink_is_listed_although_its_target_is_measured() {
    let scratch = Scratch::new("excluded-link");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"link.py\"]\n",
    );
    scratch.write("real.py", "x = 1\n");
    std::os::unix::fs::symlink("real.py", scratch.root.join("link.py")).expect("a link");

    let walked = scratch.check(&["--format", "json"]);
    let named = scratch.check(&["link.py", "--format", "json"]);

    assert_eq!(
        document_of(&walked)["excluded"],
        serde_json::json!(["./link.py"])
    );
    // Named directly, the link was measured, so it is no boundary of this run.
    assert_eq!(document_of(&named)["excluded"], serde_json::json!([]));
}

#[test]
#[cfg(unix)]
fn the_walk_does_not_follow_symlinks() {
    // A following walk would see four copies through `link` instead of two.
    let scratch = Scratch::new("symlink");
    scratch.write("real/a.py", SHARED_RATIONALE);
    scratch.write("real/b.py", SHARED_RATIONALE);
    std::os::unix::fs::symlink(scratch.root.join("real"), scratch.root.join("link"))
        .expect("a symlink is creatable in the scratch tree");
    assert!(
        scratch.root.join("link/a.py").is_file(),
        "the symlink must resolve, or this test proves nothing"
    );

    let output = scratch.check(&[]);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let lines: Vec<&str> = stdout_of(&output).lines().collect();
    assert_eq!(
        lines.len(),
        2,
        "stdout must be exactly one finding and its summary: {lines:#?}"
    );
    assert_eq!(lines[1], "Found 1 findings (TPX003: 1).");
    assert!(
        lines[0].contains(": TPX003 ") && lines[0].contains("in 2 places"),
        "the same file was counted twice through a symlink: {}",
        stdout_of(&output)
    );
    assert!(
        !stdout_of(&output).contains("link/"),
        "the walk descended into a symlink: {}",
        stdout_of(&output)
    );
}

// Hidden entries are skipped: the only defence against linting `.venv`. This diverges from ruff,
// which has a default `exclude` list we do not ship.
#[test]
fn the_walk_skips_hidden_entries() {
    let scratch = Scratch::new("hidden");
    scratch.write("visible.py", SHARED_RATIONALE);
    scratch.write(".venv/lib/copy.py", SHARED_RATIONALE);

    let hidden = scratch.check(&[]);
    // Control: the same tree, not hidden.
    let control = Scratch::new("hidden-control");
    control.write("visible.py", SHARED_RATIONALE);
    control.write("venv/lib/copy.py", SHARED_RATIONALE);
    let exposed = control.check(&[]);

    assert_eq!(hidden.status.code(), Some(0), "{hidden:?}");
    assert_eq!(
        stdout_of(&hidden),
        CLEAN_STDOUT,
        "a dot-directory was walked: {}",
        stdout_of(&hidden)
    );
    assert_eq!(exposed.status.code(), Some(1), "{exposed:?}");
    assert!(
        stdout_of(&exposed).contains("TPX003"),
        "the fixture cannot demonstrate a skip it never triggers: {}",
        stdout_of(&exposed)
    );
}

// There is no `--` end-of-options marker; the `./-name.py` workaround `--help` documents works.
#[test]
fn a_path_beginning_with_a_dash_is_reachable_only_as_documented() {
    let scratch = Scratch::new("dash");
    // Repeated into one long run: a single block cannot show TPX003.
    scratch.write(
        "-weird.py",
        &format!(
            "import os\n{}",
            SHARED_RATIONALE
                .trim_start_matches("import os\n")
                .repeat(10)
        ),
    );

    let bare = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(["check", "-weird.py"])
        .current_dir(&scratch.root)
        .output()
        .expect("the binary cargo just built is executable");
    let prefixed = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(["check", "./-weird.py"])
        .current_dir(&scratch.root)
        .output()
        .expect("the binary cargo just built is executable");
    let help = tooprolix(&["--help"]);

    assert_eq!(bare.status.code(), Some(2), "{bare:?}");
    assert!(
        stderr_of(&bare).contains("unknown option"),
        "{:?}",
        stderr_of(&bare)
    );
    assert_eq!(prefixed.status.code(), Some(1), "{prefixed:?}");
    assert!(
        stdout_of(&prefixed).contains("./-weird.py:2-21: TPX001"),
        "the documented workaround does not work: {}",
        stdout_of(&prefixed)
    );
    assert!(
        stdout_of(&help).contains("./-name.py"),
        "--help does not tell the user the workaround: {}",
        stdout_of(&help)
    );
}

#[test]
fn the_project_configuration_changes_what_is_reported() {
    let scratch = Scratch::new("config");
    scratch.write("a.py", SHARED_RATIONALE);
    scratch.write("b.py", SHARED_RATIONALE);

    let defaults = scratch.check(&[]);
    scratch.write(
        "pyproject.toml",
        "[project]\nname = \"scratch\"\n\n[tool.tooprolix]\ncomment-max-volume = 5\n",
    );
    let tightened = scratch.check(&[]);
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nignore = [\"TPX001\", \"TPX002\", \"TPX003\"]\n",
    );
    let silenced = scratch.check(&[]);

    let default_lines: Vec<&str> = stdout_of(&defaults).lines().collect();
    assert_eq!(
        default_lines.len(),
        2,
        "stdout must be one finding and one summary: {defaults:?}"
    );
    assert!(
        default_lines[0].starts_with("./") && default_lines[0].contains(": TPX003 "),
        "the line before the summary is not the expected finding: {default_lines:#?}"
    );
    assert_eq!(default_lines[1], "Found 1 findings (TPX003: 1).");
    assert!(
        !stdout_of(&defaults).contains("TPX001"),
        "the rationale is under the default limit and must not fire: {}",
        stdout_of(&defaults)
    );

    assert_eq!(tightened.status.code(), Some(1));
    let tightened_lines: Vec<&str> = stdout_of(&tightened).lines().collect();
    let (tightened_summary, tightened_findings) = tightened_lines
        .split_last()
        .expect("findings plus a summary");
    assert_eq!(
        *tightened_summary,
        "Found 3 findings (TPX001: 2, TPX003: 1)."
    );
    assert!(
        tightened_findings
            .iter()
            .all(|line| line.starts_with("./") && line.contains(": TPX")),
        "an unexpected stdout line preceded the summary: {tightened_lines:#?}"
    );
    assert_eq!(
        tightened_findings
            .iter()
            .filter(|line| line.contains(": TPX001 "))
            .count(),
        2,
        "a lowered comment limit did not reach the detector: {}",
        stdout_of(&tightened)
    );

    assert_eq!(silenced.status.code(), Some(0), "{silenced:?}");
    // The success line prints; the stderr warning says nothing could have been found.
    assert_eq!(stdout_of(&silenced), CLEAN_STDOUT);
    assert!(
        stderr_of(&silenced).contains("every rule (TPX001, TPX002, TPX003) is disabled"),
        "a run that could not report anything said nothing about it: {:?}",
        stderr_of(&silenced)
    );
}

// A 6/8 pair is one finding at the default and none at 0.8; exact copies stay at 1.0.
#[test]
fn duplicate_min_similarity_moves_the_tpx003_edge() {
    let scratch = Scratch::new("min-similarity");
    scratch.write(
        "left.py",
        "import os\n# the retry budget here is small\n# because upstream throttles\n",
    );
    scratch.write(
        "right.py",
        "import os\n# the retry budget here is small\n# because upstream waits\n",
    );
    for (table, code) in [
        ("[project]\nname = \"x\"\n", 1),
        ("[tool.tooprolix]\nduplicate-min-similarity = 0.75\n", 1),
        ("[tool.tooprolix]\nduplicate-min-similarity = 0.8\n", 0),
        ("[tool.tooprolix]\nduplicate-min-similarity = 1\n", 0),
    ] {
        scratch.write("pyproject.toml", table);

        let output = scratch.check(&[]);

        assert_eq!(
            output.status.code(),
            Some(code),
            "{table:?} gave {output:?}"
        );
    }
}

#[test]
fn a_broken_configuration_is_a_tool_error_and_not_a_default() {
    let scratch = Scratch::new("badconfig");
    scratch.write("a.py", SHARED_RATIONALE);
    scratch.write("b.py", SHARED_RATIONALE);

    for (table, expected) in [
        ("[tool.tooprolix]\nignore = [\"TPX999\"]\n", "TPX999"),
        // A near-miss of a real key: unknown keys are fatal.
        (
            "[tool.tooprolix]\nexclude-vendor = [\"vendor\"]\n",
            "exclude-vendor",
        ),
        ("[tool.tooprolix]\ncomment-max-volume = -3\n", "-3"),
        ("[tool.tooprolix]\ncomment-max-volume = \"150\"\n", "string"),
        (
            "[tool.tooprolix]\nduplicate-min-similarity = 0.4\n",
            "duplicate-min-similarity",
        ),
        // Not `"parse"`, which our own format string contains; the line number comes from the parser.
        ("[tool.tooprolix]\n\nthis is not toml\n", "line 3"),
    ] {
        scratch.write("pyproject.toml", table);

        let output = scratch.check(&[]);

        assert_eq!(output.status.code(), Some(2), "{table:?} gave {output:?}");
        assert_eq!(
            stdout_of(&output),
            "",
            "a broken configuration still printed findings: {table:?}"
        );
        assert!(
            stderr_of(&output).contains(expected),
            "{table:?}: the message does not name `{expected}`: {:?}",
            stderr_of(&output)
        );
        assert!(
            stderr_of(&output).contains("pyproject.toml"),
            "{table:?}: the message does not name the file: {:?}",
            stderr_of(&output)
        );
    }
}

// So a CI job that changes directory keeps its thresholds.
#[test]
fn the_configuration_is_found_relative_to_the_checked_path() {
    let scratch = Scratch::new("discovery");
    scratch.write("project/pkg/a.py", SHARED_RATIONALE);
    scratch.write(
        "project/pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 5\n",
    );

    // From outside the project, through a `..` only canonicalisation removes.
    let from_outside = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(["check", "project/pkg/../pkg/a.py"])
        .current_dir(&scratch.root)
        .output()
        .expect("the binary cargo just built is executable");

    assert_eq!(from_outside.status.code(), Some(1), "{from_outside:?}");
    assert!(
        stdout_of(&from_outside).contains("TPX001"),
        "the project's own limit was not applied from outside it: {}",
        stdout_of(&from_outside)
    );
    assert!(
        stdout_of(&from_outside).contains("project/pkg/../pkg/a.py"),
        "the path was reported canonicalised rather than as typed: {}",
        stdout_of(&from_outside)
    );
}

// Zero bytes would look like a crash, and an appended success line fails parsing of the whole
// stdout.
#[test]
fn a_clean_run_says_so_in_text_and_is_only_a_document_in_json() {
    let text = tooprolix(&["check", "tests/fixtures/clean"]);
    let json = tooprolix(&["check", "tests/fixtures/clean", "--format", "json"]);

    assert_eq!(text.status.code(), Some(0), "{text:?}");
    assert_eq!(stdout_of(&text), CLEAN_STDOUT);

    assert_eq!(json.status.code(), Some(0), "{json:?}");
    assert!(
        !stdout_of(&json).contains("All checks passed"),
        "the success line leaked into the machine-readable format: {:?}",
        stdout_of(&json)
    );
    assert!(
        !json.stdout.contains(&0x1b),
        "an ANSI escape reached the JSON document: {:?}",
        stdout_of(&json)
    );
    let document: serde_json::Value =
        serde_json::from_str(stdout_of(&json)).expect("a clean run still emits one JSON document");
    assert_eq!(document["schema_version"], "2");
    assert_eq!(
        document["findings"].as_array().map(std::vec::Vec::len),
        Some(0)
    );
}

// ---------------------------------------------------------------------------------------------
// `exclude`: committed files that were never part of the measurement (vendored trees, invalid
// fixtures). Distinct from a file the run could not read, which must stay visible.
// ---------------------------------------------------------------------------------------------

/// Over the default 100-word limit, so a single file can carry `TPX001`.
fn long_comment(subject: &str) -> String {
    format!("# The {subject} is described here at length and entirely on purpose.\n").repeat(20)
}

// The tree of a source is as deep as the source is long, so no fixed stack is enough: 1.2 million
// operators overflowed 64 MiB, in code and in a comment tried as code.
#[test]
fn a_tree_deeper_than_the_worker_stack_is_parsed_rather_than_a_crash() {
    let scratch = Scratch::new("deeper-than-the-stack");
    let deep = "-".repeat(1_200_000);
    scratch.write("code.py", &format!("{deep}1\n"));
    scratch.write("comment.py", &format!("import os\n# a = {deep}1\n"));

    let output = tooprolix(&["check", scratch.root.to_str().expect("a UTF-8 path")]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

// The parser recurses once per nesting level, and a stack overflow is an abort: no exit code, no
// output. On the main thread's 8 MiB a debug build died at 2 000 nested parentheses.
#[test]
fn deep_nesting_is_parsed_rather_than_a_crash() {
    let scratch = Scratch::new("deep-nesting");
    let depth = 5_000;
    scratch.write(
        "deep.py",
        &format!("x = {}1{}\n", "(".repeat(depth), ")".repeat(depth)),
    );
    scratch.write("notes.py", &long_comment("deep nesting fixture"));

    let output = scratch.check(&[]);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stdout_of(&output).contains("notes.py:1-20: TPX001"),
        "the run did not finish with its findings: {:?}",
        stdout_of(&output)
    );
}

// Valid Python, yet the commented-out-code test parses the comment as code; 40 000 levels
// overflowed the worker stack of a release build.
#[test]
fn a_deeply_nested_comment_is_measured_rather_than_a_crash() {
    let scratch = Scratch::new("deep-comment");
    let depth = 50_000;
    scratch.write(
        "deep.py",
        &format!(
            "import os\n# x = {}1{}\n",
            "(".repeat(depth),
            ")".repeat(depth)
        ),
    );
    scratch.write("notes.py", &long_comment("deep comment fixture"));

    let output = scratch.check(&["--format", "json"]);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: serde_json::Value =
        serde_json::from_str(stdout_of(&output)).expect("the run wrote its JSON document");
    assert_eq!(
        report["complete"], true,
        "deep.py was not read whole: {report}"
    );
    assert!(
        stdout_of(&output).contains("notes.py:1-20: TPX001"),
        "the run did not finish with its findings: {report}"
    );
}

// The "before" run proves the fixture fails; the "after" run proves `exclude` did not swallow the
// whole tree.
#[test]
fn an_excluded_unparsable_file_is_not_a_measurement_failure() {
    let scratch = Scratch::new("exclude-broken");
    scratch.write("vendor/parser_fixture.py", "def f(:\n    pass\n");
    scratch.write("app.py", "\"\"\"A short docstring.\"\"\"\n");

    let before = scratch.check(&[]);
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor\"]\n",
    );
    let after = scratch.check(&[]);

    assert_eq!(
        before.status.code(),
        Some(1),
        "the fixture cannot demonstrate an exclusion it never triggers: {before:?}"
    );
    assert!(
        stderr_of(&before).contains("parser_fixture.py"),
        "the unparsable file went unreported, so there is nothing for `exclude` to remove: {:?}",
        stderr_of(&before)
    );

    assert_eq!(
        after.status.code(),
        Some(0),
        "an excluded unparsable file still failed the run: {:?}",
        stderr_of(&after)
    );
    assert_eq!(stdout_of(&after), CLEAN_STDOUT);
    assert_eq!(
        stderr_of(&after),
        "",
        "an excluded file is not a diagnostic either — it was never part of the measurement: {:?}",
        stderr_of(&after)
    );
}

// Not on the basename: a basename matcher would exclude both `copy.py` and report nothing.
#[test]
fn exclude_is_matched_on_the_path_relative_to_the_configuration_file_not_on_the_basename() {
    let scratch = Scratch::new("exclude-relative");
    scratch.write("vendor/copy.py", SHARED_RATIONALE);
    scratch.write("keep/copy.py", SHARED_RATIONALE);
    scratch.write("anchor.py", SHARED_RATIONALE);

    // Without the key first, proving the fixture can produce the finding.
    let before = scratch.check(&[]);
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor/copy.py\"]\n",
    );
    let after = scratch.check(&[]);

    assert_eq!(before.status.code(), Some(1), "{before:?}");
    assert!(
        stdout_of(&before).contains("in 3 places"),
        "the fixture must start as a three-member cluster: {}",
        stdout_of(&before)
    );

    assert_eq!(
        after.status.code(),
        Some(1),
        "the surviving pair stopped being a finding, so the glob matched by basename and took \
         `keep/copy.py` with it: {after:?}"
    );
    assert!(
        stdout_of(&after).contains("in 2 places"),
        "expected the two survivors to still cluster: {}",
        stdout_of(&after)
    );
    assert!(
        stdout_of(&after).contains("keep/copy.py"),
        "a file sharing only its BASENAME with the excluded path was excluded too: {}",
        stdout_of(&after)
    );
    assert!(
        !stdout_of(&after).contains("vendor"),
        "the excluded file is still being measured: {}",
        stdout_of(&after)
    );
}

// The relative base is the configuration file's directory even when the walk starts below it:
// from `pkg`, `./generated/g.py` must still match a glob written as `pkg/generated`.
#[test]
fn exclude_means_the_same_thing_from_a_subdirectory_as_from_the_project_root() {
    let scratch = Scratch::new("exclude-subdir");
    scratch.write("pkg/generated/g.py", SHARED_RATIONALE);
    scratch.write("pkg/keep.py", SHARED_RATIONALE);
    scratch.write("pkg/anchor.py", SHARED_RATIONALE);
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"pkg/generated\"]\n",
    );

    let from_root = scratch.check(&[]);
    let from_pkg = scratch.check_from("pkg", ".");

    assert_eq!(from_root.status.code(), Some(1), "{from_root:?}");
    assert!(
        stdout_of(&from_root).contains("in 2 places")
            && !stdout_of(&from_root).contains("generated"),
        "the rule does not even hold from the project root: {}",
        stdout_of(&from_root)
    );

    assert_eq!(from_pkg.status.code(), Some(1), "{from_pkg:?}");
    assert!(
        !stdout_of(&from_pkg).contains("generated"),
        "the same rule stopped applying one directory down, so the glob was resolved against the \
         working directory rather than against the configuration file: {}",
        stdout_of(&from_pkg)
    );
    assert!(
        stdout_of(&from_pkg).contains("in 2 places"),
        "expected the two survivors to still cluster from the subdirectory: {}",
        stdout_of(&from_pkg)
    );
}

// The root `.gitattributes` sits above the walk root, as for `tooprolix check src`.
#[test]
fn a_generated_or_vendored_file_is_not_compared_but_its_volume_counts() {
    let scratch = Scratch::new("linguist-generated");
    scratch.write(
        "pkg/gen/client.py",
        &format!(
            "{SHARED_RATIONALE}x = 1\n{}",
            long_comment("generated client")
        ),
    );
    scratch.write("pkg/third_party/lib.py", SHARED_RATIONALE);
    scratch.write("pkg/app.py", SHARED_RATIONALE);
    scratch.write("pkg/keep.py", SHARED_RATIONALE);

    let before = scratch.check_from("pkg", ".");
    scratch.write(
        ".gitattributes",
        "pkg/gen/** linguist-generated=true\n*.py text eol=lf\n",
    );
    scratch.write("pkg/third_party/.gitattributes", "*.py linguist-vendored\n");
    let after = scratch.check_from("pkg", ".");

    assert!(
        stdout_of(&before).contains("in 4 places"),
        "the fixture must start as a four-member cluster: {}",
        stdout_of(&before)
    );
    let after_out = stdout_of(&after);
    assert_eq!(after.status.code(), Some(1), "{after:?}");
    assert!(
        after_out.contains("TPX003 same explanation in 2 places")
            && after_out.contains("app.py")
            && after_out.contains("keep.py"),
        "the two unmarked files must still cluster: {after_out}"
    );
    let tpx003: Vec<&str> = after_out
        .lines()
        .filter(|line| line.contains("TPX003"))
        .collect();
    assert!(
        tpx003
            .iter()
            .all(|line| !line.contains("gen/") && !line.contains("third_party/")),
        "a marked file is still compared: {tpx003:#?}"
    );
    assert!(
        after_out
            .lines()
            .any(|line| line.contains("gen/client.py") && line.contains("TPX001")),
        "a generated file's volume must still count: {after_out}"
    );
}

// The repository root sits above the walk root, as for `tooprolix check src`.
#[test]
fn copies_kept_on_purpose_by_self_contained_trees_are_not_reported() {
    let rationale = |sentence: &str| format!("x = 1\n# {sentence}\n# {sentence}\n");
    let migration =
        rationale("Postgres rewrites the whole table when this column gains a default.");
    let example = rationale("Every example opens its own client so it can be copied alone.");
    let shared = rationale("Tokens expire after an hour, so the cache refreshes them early.");
    let bundle = rationale("Each skill ships alone and carries its own copy of the parser.");
    let plugin = rationale("Plugins load lazily because importing the office stack takes seconds.");
    let scratch = Scratch::new("self-contained-trees");
    scratch.write(
        "pkg/app/migrations/0001_initial.py",
        &format!("{migration}y = 2\n{}", long_comment("initial schema")),
    );
    scratch.write("pkg/app/migrations/0002_index.py", &migration);
    scratch.write("pkg/examples/chat/run.py", &example);
    scratch.write("pkg/demo/chat/start.py", &example);
    scratch.write("pkg/examples/rag/run.py", &shared);
    scratch.write("pkg/core.py", &shared);
    scratch.write("pkg/skills/pdf/fill.py", &bundle);
    scratch.write("pkg/skills/docx/pack.py", &bundle);
    scratch.write("pkg/plugins/office/a.py", &plugin);
    scratch.write("pkg/plugins/office/b.py", &plugin);
    let tpx003 = |output: &Output| -> Vec<String> {
        stdout_of(output)
            .lines()
            .filter(|line| line.contains("TPX003 same explanation"))
            .map(str::to_owned)
            .collect()
    };

    let outside_a_repository = scratch.check_from("pkg", ".");
    std::fs::create_dir(scratch.root.join(".git")).expect("a scratch directory is creatable");
    let skipped = scratch.check_from("pkg", ".");
    scratch.write(
        "pkg/pyproject.toml",
        "[tool.tooprolix]\nskip-self-contained-trees = false\n",
    );
    let compared = scratch.check_from("pkg", ".");

    assert_eq!(
        tpx003(&outside_a_repository).len(),
        5,
        "{outside_a_repository:?}"
    );
    assert_eq!(tpx003(&compared).len(), 5, "{compared:?}");
    let reported = tpx003(&skipped);
    assert_eq!(
        reported.len(),
        1,
        "an example keeps its copy of the code it shows: {reported:#?}"
    );
    assert!(
        reported[0].contains("plugins/office/a.py") && reported[0].contains("office/b.py"),
        "copies inside one bundle are reported: {reported:#?}"
    );
    assert!(
        stdout_of(&skipped)
            .lines()
            .any(|line| line.contains("0001_initial.py") && line.contains("TPX001")),
        "a migration's volume must still count: {}",
        stdout_of(&skipped)
    );
}

fn duplicates_in(output: &Output) -> Vec<&str> {
    stdout_of(output)
        .lines()
        .filter(|line| line.contains("TPX003 same explanation"))
        .collect()
}

// A public docstring is the reference `help()` shows, so copies that are all public leave nothing
// to delete; one private copy does, and the finding names them all. Volume counts every one.
#[test]
fn copies_of_public_reference_are_reported_only_with_another_copy() {
    let scratch = Scratch::new("public-reference");
    let long = format!(
        "\"\"\"\n    {}\"\"\"",
        "The cache is loaded once per process and never again.\n    ".repeat(25)
    );
    let function = |name: &str| format!("def {name}():\n    {long}\n");
    scratch.write("a.py", &function("load"));
    scratch.write("b.py", &function("fetch"));

    let public = scratch.check(&[]);
    scratch.write("c.py", &function("_load"));
    let mixed = scratch.check(&[]);

    assert!(duplicates_in(&public).is_empty(), "{public:?}");
    let volume = |output: &Output| stdout_of(output).matches(": TPX002 ").count();
    assert_eq!((volume(&public), volume(&mixed)), (2, 3), "{mixed:?}");
    let reported = duplicates_in(&mixed);
    assert_eq!(reported.len(), 1, "{mixed:?}");
    assert!(reported[0].contains("in 3 places"), "{mixed:?}");
}

#[test]
fn the_notes_of_a_copied_file_are_not_reported() {
    let note = |sentence: &str| format!("# {sentence}\n# {sentence}\n");
    let code = |name: &str| -> String {
        (0..10).fold("import os\n".to_owned(), |code, line| {
            code + &format!("{name}_{line} = os.getenv(\"{name}_{line}\")\n")
        })
    };
    let copied = code("parse") + &note("The parser keeps comments because the caller prints them.");
    let renamed = code("load") + &note("The loader caches handles because opening one is slow.");
    let shared = note("Rows arrive out of order, so the writer sorts every batch first.");
    let twice = note("The lock is taken twice because the first holder may die early.");
    let spread = note("Retries stop at three because the upstream bans noisy clients.");
    let gate = note("The gate opens late because the token is signed on first use.");
    let scratch = Scratch::new("copied-file");
    for tree in ["src", "frozen"] {
        scratch.write(&format!("{tree}/parse.py"), &copied);
        scratch.write(&format!("{tree}/write.py"), &(code(tree) + &shared));
        scratch.write(
            &format!("{tree}/lock.py"),
            &format!("{}{twice}a = 1\n{twice}", code("lock")),
        );
        scratch.write(&format!("{tree}/retry.py"), &(code("retry") + &spread));
        scratch.write(&format!("{tree}/gate.py"), &(code("gate") + &gate));
    }
    scratch.write("other/gate.py", &(code("door") + &gate));
    scratch.write("src/load.py", &renamed);
    scratch.write("frozen/load_v1.py", &renamed);
    scratch.write("src/client.py", &(code("client") + &spread));

    let skipped = scratch.check(&[]);
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nskip-self-contained-trees = false\n",
    );
    let compared = scratch.check(&[]);

    assert_eq!(duplicates_in(&compared).len(), 6, "{compared:?}");
    let reported = duplicates_in(&skipped);
    assert!(
        !reported.iter().any(|line| line.contains("parse.py")),
        "a file and its copy repeat every note: {reported:#?}"
    );
    for (kept, why) in [
        ("write.py", "two files of one name are not copies"),
        ("load.py", "a renamed copy is a fork"),
        ("lock.py", "one file repeats the note by itself"),
        ("client.py", "a third file repeats the note"),
        ("gate.py", "a third file of the same name is no copy"),
    ] {
        assert!(
            reported.iter().any(|line| line.contains(kept)),
            "{why}: {reported:#?}"
        );
    }
}

/// Ten distinct non-blank lines: the `shared` statements, a two-line note every file repeats, then
/// statements of this file alone.
fn ten_lines(shared: &[&str], own: &str) -> String {
    let mut lines: Vec<String> = shared.iter().map(|line| (*line).to_owned()).collect();
    lines.push("# The parser keeps comments because the caller prints them.".to_owned());
    lines.push("# It was decided once, in review.".to_owned());
    lines.extend((lines.len()..10).map(|line| format!("{own}_{line} = {line}")));
    lines.join("\n") + "\n"
}

#[test]
fn a_copy_holds_seven_tenths_of_the_smaller_files_lines() {
    let shared = ["s_0 = 0", "s_1 = 1", "s_2 = 2", "s_3 = 3", "s_4 = 4"];
    // With the two note lines: six and seven of ten.
    for (statements, reported) in [(4, true), (5, false)] {
        let scratch = Scratch::new(&format!("copy-share-{statements}"));
        for tree in ["a", "b"] {
            scratch.write(
                &format!("{tree}/cfg.py"),
                &ten_lines(&shared[..statements], tree),
            );
        }

        let output = scratch.check(&[]);

        assert_eq!(
            !duplicates_in(&output).is_empty(),
            reported,
            "{statements} shared statements: {output:?}"
        );
    }
}

#[test]
fn three_files_of_one_name_are_copies_only_if_every_two_are() {
    let scratch = Scratch::new("copy-pairs");
    let (common, left, right) = (
        ["x_0 = 0", "x_1 = 1"],
        ["p_0 = 0", "p_1 = 1", "p_2 = 2"],
        ["q_0 = 0", "q_1 = 1", "q_2 = 2"],
    );
    // `a` shares seven lines with `b` and with `c`; `b` and `c` share four.
    scratch.write(
        "a/cfg.py",
        &ten_lines(&[&common[..], &left, &right].concat(), "a"),
    );
    scratch.write("b/cfg.py", &ten_lines(&[&common[..], &left].concat(), "b"));
    scratch.write("c/cfg.py", &ten_lines(&[&common[..], &right].concat(), "c"));

    for paths in [
        ["a/cfg.py", "b/cfg.py", "c/cfg.py"],
        ["a/cfg.py", "./b/cfg.py", "c/cfg.py"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .arg("check")
            .args(paths)
            .current_dir(&scratch.root)
            .output()
            .expect("the binary cargo just built is executable");

        assert!(!duplicates_in(&output).is_empty(), "{paths:?}: {output:?}");
    }
}

#[test]
fn a_copy_with_carriage_return_line_endings_is_a_copy() {
    let scratch = Scratch::new("copy-cr");
    let shared = [
        "s_0 = 0", "s_1 = 1", "s_2 = 2", "s_3 = 3", "s_4 = 4", "s_5 = 5",
    ];
    for tree in ["a", "b"] {
        scratch.write(
            &format!("{tree}/cfg.py"),
            &ten_lines(&shared, tree).replace('\n', "\r"),
        );
    }

    let output = scratch.check(&[]);

    assert!(duplicates_in(&output).is_empty(), "{output:?}");
}

#[test]
fn a_note_naming_another_module_of_the_run_is_not_compared() {
    let scratch = Scratch::new("cited-owner");
    scratch.write("src/pkg/core/limits.py", "LIMIT = 3\n");
    scratch.write("src/pkg/core/__init__.py", "");
    scratch.write("tools/itself.py", "");
    for (name, note, cited) in [
        (
            "path",
            "The limit is the one core/limits.py enforces for every caller.",
            true,
        ),
        (
            "module",
            "Owned by pkg.core.limits and kept here for callers importing this.",
            true,
        ),
        (
            "symbol",
            "Kept in step with :data:`~pkg.core.limits.LIMIT` for old callers.",
            true,
        ),
        (
            "package",
            "Re-exported from ``pkg.core`` because callers import this old name.",
            true,
        ),
        (
            "initializer",
            "Listed in pkg/core/__init__.py once and repeated for old callers.",
            true,
        ),
        (
            "word",
            "The limits are kept low. Core services throttle every noisy caller.",
            false,
        ),
        (
            "attribute",
            "Set limits.LIMIT before the loop or the first caller is throttled.",
            false,
        ),
        (
            "library",
            "Same contract as numpy.linalg.norm, so callers may swap the two.",
            false,
        ),
        (
            "itself",
            "Run python tools/itself.py from the root before every release here.",
            true,
        ),
        (
            "local",
            "Run python local.py from this directory before every release here.",
            false,
        ),
    ] {
        for tree in ["a", "b"] {
            scratch.write(
                &format!("{tree}/{name}.py"),
                &format!("{tree}_{name} = 1\n# {note}\n# It was decided once, in review.\n"),
            );
        }
        let output = scratch.check(&[]);

        assert_eq!(
            duplicates_in(&output)
                .iter()
                .any(|line| line.contains(&format!("/{name}.py"))),
            !cited,
            "{name}: {output:?}"
        );
    }

    // A parameter table is not the explanation, so what it names is not the owner.
    let table = "def _f(cap):\n    \"\"\"The cap is checked twice in every call.\n\n    \
                 Callers race to raise it and the loser must see the new one.\n\n    \
                 Args:\n        cap: one of pkg.core.limits.\n    \"\"\"\n";
    scratch.write("a/table.py", table);
    scratch.write("b/schema.py", table);
    let output = scratch.check(&[]);
    assert!(
        duplicates_in(&output)
            .iter()
            .any(|line| line.contains("a/table.py")),
        "{output:?}"
    );
}

// Trees are read below the repository root, not the walk root or the configuration file: files
// handed over as pre-commit hands them, beside a `pyproject.toml` inside `examples`, are examples;
// one bundle name in two repositories is two bundles.
#[test]
fn trees_are_read_below_the_repository_root() {
    let copy = |sentence: &str| format!("x = 1\n# {sentence}\n# {sentence}\n");
    let example = copy("Every example opens its own client so it can be copied alone.");
    let bundle = copy("Each skill ships alone and carries its own copy of the parser.");
    let scratch = Scratch::new("tree-roots");
    for repository in ["repo", "one", "two"] {
        scratch.write(&format!("{repository}/.git/HEAD"), "ref: refs/heads/main\n");
    }
    scratch.write("repo/examples/pkg/pyproject.toml", "[tool.tooprolix]\n");
    scratch.write("repo/examples/pkg/a.py", &example);
    scratch.write("repo/examples/pkg/b.py", &example);
    scratch.write("one/skills/pdf/x.py", &bundle);
    scratch.write("two/skills/pdf/y.py", &bundle);
    let check = |directory: &str, paths: [&str; 2]| {
        Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .arg("check")
            .args(paths)
            .current_dir(scratch.root.join(directory))
            .output()
            .expect("the binary cargo just built is executable")
    };

    let explicit = check("repo/examples/pkg", ["a.py", "b.py"]);
    let siblings = check(".", ["one/skills/pdf/x.py", "two/skills/pdf/y.py"]);

    assert_eq!(stdout_of(&explicit), CLEAN_STDOUT, "{explicit:?}");
    assert_eq!(stdout_of(&siblings), CLEAN_STDOUT, "{siblings:?}");
}

// The `./x` anchor is relative to the configuration file, not the walk root; rebased, `./generated`
// would match `pkg/generated` when run from `pkg`.
#[test]
fn an_anchored_entry_stays_anchored_to_the_configuration_file_from_a_subdirectory() {
    // The same name at the root and inside the package, so a rebased anchor is visible.
    let scratch = Scratch::new("exclude-anchor-subdir");
    scratch.write("generated/top.py", &long_comment("top level codegen"));
    scratch.write("pkg/generated/g.py", &long_comment("package codegen"));
    scratch.write("pkg/keep.py", &long_comment("retry policy"));

    for entry in ["./generated", "generated/"] {
        scratch.write(
            "pyproject.toml",
            &format!("[tool.tooprolix]\nexclude = [\"{entry}\"]\n"),
        );

        let from_root = scratch.check(&[]);
        let from_pkg = scratch.check_from("pkg", ".");

        assert!(
            !stdout_of(&from_root).contains("top.py")
                && stdout_of(&from_root).contains("g.py")
                && stdout_of(&from_root).contains("keep.py"),
            "`{entry}` from the root did not select exactly the top-level `generated`: {}",
            stdout_of(&from_root)
        );
        assert!(
            stdout_of(&from_pkg).contains("g.py") && stdout_of(&from_pkg).contains("keep.py"),
            "`{entry}` swallowed `pkg/generated` when the walk started at `pkg`, so the anchor was \
             resolved against the walk root instead of the configuration file: {}",
            stdout_of(&from_pkg)
        );
    }
}

// `exclude` is a second layer over `.gitignore`, not a replacement: the crate's default override
// matcher would bring ignored files back.
#[test]
fn exclude_adds_to_gitignore_rather_than_replacing_it() {
    let scratch = Scratch::new("exclude-gitignore");
    scratch.write("ignored/copy.py", SHARED_RATIONALE);
    scratch.write("vendor/copy.py", SHARED_RATIONALE);
    scratch.write("anchor.py", SHARED_RATIONALE);

    let bare = scratch.check(&[]);
    scratch.write(".gitignore", "ignored/\n");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor\"]\n",
    );
    let both_layers = scratch.check(&[]);

    assert!(
        stdout_of(&bare).contains("in 3 places"),
        "the fixture cannot demonstrate two exclusions it never triggers: {}",
        stdout_of(&bare)
    );

    assert_eq!(both_layers.status.code(), Some(0), "{both_layers:?}");
    assert!(
        !stdout_of(&both_layers).contains("ignored/"),
        "setting `exclude` resurrected a .gitignore'd file — the override REPLACED the gitignore \
         layer instead of adding to it: {}",
        stdout_of(&both_layers)
    );
    assert!(
        !stdout_of(&both_layers).contains("vendor"),
        "the excluded file was still measured: {}",
        stdout_of(&both_layers)
    );
}

// As in ruff: `exclude` steers the walk, not explicit requests.
#[test]
fn an_explicitly_named_path_is_checked_even_when_it_is_excluded() {
    let scratch = Scratch::new("exclude-explicit");
    scratch.write("vendor/loud.py", &long_comment("vendored retry policy"));
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor\"]\n",
    );

    let walked = scratch.check(&[]);
    let named_file = scratch.check_from("", "vendor/loud.py");
    let named_directory = scratch.check_from("", "vendor");

    assert_eq!(walked.status.code(), Some(0), "{walked:?}");
    assert!(
        stderr_of(&walked).contains("excluded"),
        "a walk that measured nothing must say why: {:?}",
        stderr_of(&walked)
    );

    assert_eq!(
        named_file.status.code(),
        Some(1),
        "an explicitly named file was silently skipped: {named_file:?}"
    );
    assert!(stdout_of(&named_file).contains("TPX001"));
    assert_eq!(
        named_directory.status.code(),
        Some(1),
        "an explicitly named directory was silently skipped: {named_directory:?}"
    );
    assert!(stdout_of(&named_directory).contains("TPX001"));
}

#[test]
#[cfg(unix)]
fn exclude_preserves_the_extension_of_an_explicit_symlink() {
    let scratch = Scratch::new("exclude-explicit-symlink");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\ncomment-max-volume = 0\nexclude = [\"vendor\"]\n",
    );
    let target = scratch.write("data.txt", "# why\n");
    std::os::unix::fs::symlink(target, scratch.root.join("alias.py"))
        .expect("a symlink is creatable");

    let output = scratch.check_from("", "alias.py");

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stdout_of(&output).starts_with("alias.py:1: TPX001"),
        "{output:?}"
    );
}

// Adding a filter layer is how a walk gets rebuilt with different options.
#[test]
#[cfg(unix)]
fn exclude_does_not_make_the_walk_follow_symlinks() {
    let scratch = Scratch::new("exclude-symlink");
    scratch.write("pkg/a.py", &long_comment("retry policy"));
    scratch.write("vendor/skipped.py", SHARED_RATIONALE);
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor\"]\n",
    );
    std::os::unix::fs::symlink(scratch.root.join("pkg"), scratch.root.join("alias"))
        .expect("a symlink is creatable");

    let output = scratch.check(&[]);

    let lines: Vec<&str> = stdout_of(&output).lines().collect();
    assert_eq!(
        lines.len(),
        2,
        "stdout must be exactly one finding and one summary: {lines:#?}"
    );
    assert!(lines[0].starts_with("./pkg/a.py") && lines[0].contains(": TPX001 "));
    assert_eq!(lines[1], "Found 1 findings (TPX001: 1).");
    assert!(
        !stdout_of(&output).contains("alias"),
        "the walk descended through a symlink: {}",
        stdout_of(&output)
    );
}

#[test]
fn excluding_the_whole_tree_says_so_rather_than_scoring_it_clean() {
    let scratch = Scratch::new("exclude-everything");
    scratch.write("a.py", &long_comment("retry policy"));
    scratch.write("b.py", SHARED_RATIONALE);

    let before = scratch.check(&[]);
    scratch.write("pyproject.toml", "[tool.tooprolix]\nexclude = [\"*\"]\n");
    let after = scratch.check(&[]);

    assert_eq!(
        before.status.code(),
        Some(1),
        "the fixture has nothing to lose: {before:?}"
    );

    // `exclude` is a boundary, so the run is complete and the success line prints, as in ruff;
    // stderr carries the warning.
    assert_eq!(stdout_of(&after), CLEAN_STDOUT);
    assert!(
        !stderr_of(&after).is_empty(),
        "every file in the tree was excluded and the run said nothing at all"
    );
    // The removal count comes from the walk, not the configuration: `*` takes exactly two files.
    assert!(
        stderr_of(&after).contains("removed 2 path(s) that could have been measured"),
        "the diagnostic blames something other than the `exclude` that actually caused it, or \
         reports the rule's mere presence rather than its measured effect: {:?}",
        stderr_of(&after)
    );
    assert!(
        stderr_of(&after).contains("pyproject.toml"),
        "the diagnostic does not name the file the rule came from: {:?}",
        stderr_of(&after)
    );
}

// Unguarded, the crate accepts `""`, `" "` and `"!vendor"` and excludes nothing; only `"a["` was
// already an error.
#[test]
fn a_malformed_exclude_entry_is_fatal_rather_than_quietly_doing_nothing() {
    let scratch = Scratch::new("exclude-malformed");
    scratch.write("a.py", &long_comment("retry policy"));

    for (table, expected) in [
        ("[tool.tooprolix]\nexclude = [\"\"]\n", "empty"),
        ("[tool.tooprolix]\nexclude = [\"   \"]\n", "empty"),
        ("[tool.tooprolix]\nexclude = [\"!vendor\"]\n", "!"),
        ("[tool.tooprolix]\nexclude = [\"a[\"]\n", "a["),
        ("[tool.tooprolix]\nexclude = \"vendor\"\n", "string"),
        ("[tool.tooprolix]\nexclude = [3]\n", "integer"),
    ] {
        scratch.write("pyproject.toml", table);

        let output = scratch.check(&[]);

        assert_eq!(
            output.status.code(),
            Some(2),
            "{table:?} was accepted and excluded nothing: {output:?}"
        );
        assert_eq!(stdout_of(&output), "", "{table:?} still printed findings");
        assert!(
            stderr_of(&output).contains(expected),
            "{table:?}: the message does not name `{expected}`: {:?}",
            stderr_of(&output)
        );
        assert!(
            stderr_of(&output).contains("exclude") && stderr_of(&output).contains("pyproject.toml"),
            "{table:?}: the message names neither the key nor the file: {:?}",
            stderr_of(&output)
        );
    }
}

#[test]
fn an_unknown_key_is_still_fatal_and_the_known_list_now_carries_exclude() {
    let scratch = Scratch::new("exclude-unknown-key");
    scratch.write("a.py", SHARED_RATIONALE);
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexcludes = [\"vendor\"]\n",
    );

    let output = scratch.check(&[]);

    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(stdout_of(&output), "");
    assert!(
        stderr_of(&output).contains("unknown key") && stderr_of(&output).contains("excludes"),
        "a near-miss key was accepted or not named: {:?}",
        stderr_of(&output)
    );
    assert!(
        stderr_of(&output).contains("exclude,") || stderr_of(&output).contains(", exclude"),
        "the known-key list does not advertise `exclude`, so the two lists have drifted: {:?}",
        stderr_of(&output)
    );
}

#[test]
fn surrounding_whitespace_cannot_smuggle_a_negation_past_the_guard() {
    let scratch = Scratch::new("exclude-whitespace");
    scratch.write("app.py", "\"\"\"Short.\"\"\"\n");
    scratch.write("vendor/fat.py", &long_comment("vendored retry policy"));

    for entry in [" !vendor", "!vendor ", "\t!vendor", "  !vendor  "] {
        scratch.write(
            "pyproject.toml",
            &format!("[tool.tooprolix]\nexclude = [\"{entry}\"]\n"),
        );

        let output = scratch.check(&[]);

        assert_eq!(
            output.status.code(),
            Some(2),
            "`{entry}` slipped past the negation guard and excluded nothing, silently: {output:?}"
        );
        assert!(
            stderr_of(&output).contains('!') && stderr_of(&output).contains("exclude"),
            "`{entry}`: the message does not name the problem: {:?}",
            stderr_of(&output)
        );
    }

    // A stray space around a real glob is still that glob.
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"  vendor  \"]\n",
    );
    let padded = scratch.check(&[]);

    assert_eq!(
        padded.status.code(),
        Some(0),
        "a glob with surrounding whitespace excluded nothing: {padded:?}"
    );
    assert_eq!(
        stdout_of(&padded),
        CLEAN_STDOUT,
        "the padded glob did not reach the walk: {}",
        stdout_of(&padded)
    );
}

#[test]
fn the_empty_walk_diagnostic_blames_exclude_only_when_exclude_actually_excluded_something() {
    // The only difference is whether anything matches the glob.
    let scratch = Scratch::new("exclude-blame");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor\"]\n",
    );

    let nothing_matched = scratch.check(&[]);
    scratch.write("vendor/fat.py", &long_comment("vendored retry policy"));
    let everything_matched = scratch.check(&[]);

    assert_eq!(
        nothing_matched.status.code(),
        Some(0),
        "{nothing_matched:?}"
    );
    assert!(
        stderr_of(&nothing_matched).contains("no Python files"),
        "an empty walk must still say it measured nothing: {:?}",
        stderr_of(&nothing_matched)
    );
    assert!(
        !stderr_of(&nothing_matched).contains("exclude"),
        "`exclude` was blamed for an emptiness it had no part in — nothing in this tree ever \
         matched `vendor`: {:?}",
        stderr_of(&nothing_matched)
    );

    assert_eq!(
        everything_matched.status.code(),
        Some(0),
        "{everything_matched:?}"
    );
    assert!(
        stderr_of(&everything_matched).contains("exclude"),
        "`exclude` really did empty this walk and the run did not say so: {:?}",
        stderr_of(&everything_matched)
    );
}

#[test]
fn the_empty_walk_diagnostic_names_nothing_the_walk_did_not_observe() {
    // `vendor/` holds the only Python; `absent-glob` matches nothing.
    let scratch = Scratch::new("exclude-attribution");
    scratch.write("vendor/fat.py", &long_comment("vendored retry policy"));
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"absent-glob\", \"vendor\"]\n",
    );

    let output = scratch.check(&[]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(
        stderr_of(&output).contains("exclude"),
        "`exclude` really did empty this walk and the run did not say so: {:?}",
        stderr_of(&output)
    );
    assert!(
        !stderr_of(&output).contains("absent-glob"),
        "a glob that matched nothing is named as having removed paths — the sentence is built \
         from the configuration rather than from the walk: {:?}",
        stderr_of(&output)
    );
}

// Excluding a non-Python file (`README.md`) loses nothing measurable, so no warning. A pruned
// directory cannot be known without descending, so it still counts.
#[test]
fn removing_something_that_was_never_measurable_is_not_an_incomplete_measurement() {
    // No Python anywhere; only the reason for the empty walk differs.
    let scratch = Scratch::new("exclude-unmeasurable");
    scratch.write("notes.txt", "not python\n");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"notes.txt\"]\n",
    );

    let unmeasurable = scratch.check(&[]);
    // The directory case stays conservative.
    scratch.write("vendor/thing.py", "\"\"\"Short.\"\"\"\n");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor\"]\n",
    );
    let pruned_directory = scratch.check(&[]);

    assert_eq!(unmeasurable.status.code(), Some(0), "{unmeasurable:?}");
    assert!(
        stderr_of(&unmeasurable).contains("no Python files"),
        "an empty walk must still say it measured nothing: {:?}",
        stderr_of(&unmeasurable)
    );
    assert!(
        !stderr_of(&unmeasurable).contains("exclude"),
        "excluding a file the tool would never have read was reported as an incomplete \
         measurement: {:?}",
        stderr_of(&unmeasurable)
    );

    assert!(
        stderr_of(&pruned_directory).contains("exclude"),
        "a pruned directory might have held Python and must keep the conservative claim: {:?}",
        stderr_of(&pruned_directory)
    );
}

// A bare name matches at any depth; a spelling that carries a `/` names the root directory only,
// as in ruff 0.16.0. Separator noise (`.//x`, `././x`) collapses.
#[test]
fn each_exclude_spelling_selects_the_depth_it_names() {
    // One TPX001 at each depth, so both depths are distinguishable in one run.
    let scratch = Scratch::new("exclude-depth");
    scratch.write("vendor/root_only.py", &long_comment("root retry policy"));
    scratch.write(
        "sub/vendor/nested_too.py",
        &long_comment("nested retry policy"),
    );

    // Without the key first: half the table proves exclusion by absence.
    let baseline = scratch.check(&[]);
    for fixture in ["root_only.py", "nested_too.py"] {
        assert!(
            stdout_of(&baseline).contains(fixture),
            "`{fixture}` is not reported even with no `exclude` at all, so every absence asserted \
             below proves nothing: {:?}",
            stdout_of(&baseline)
        );
    }

    for (entry, root_excluded, nested_excluded) in [
        ("vendor", true, true),
        ("vend*r", true, true),
        ("vendor/", true, false),
        ("./vendor", true, false),
        (".//vendor", true, false),
        ("././vendor", true, false),
        ("./vendor/", true, false),
    ] {
        scratch.write(
            "pyproject.toml",
            &format!("[tool.tooprolix]\nexclude = [\"{entry}\"]\n"),
        );

        let output = scratch.check(&[]);

        assert_ne!(
            output.status.code(),
            Some(2),
            "`{entry}` is a supported spelling and was refused: {:?}",
            stderr_of(&output)
        );
        assert_eq!(
            !stdout_of(&output).contains("root_only.py"),
            root_excluded,
            "`{entry}`: the ROOT `vendor` should{} have been excluded: {:?}",
            if root_excluded { "" } else { " NOT" },
            stdout_of(&output)
        );
        assert_eq!(
            !stdout_of(&output).contains("nested_too.py"),
            nested_excluded,
            "`{entry}`: the NESTED `sub/vendor` should{} have been excluded: {:?}",
            if nested_excluded { "" } else { " NOT" },
            stdout_of(&output)
        );
    }
}

// A leading `/` is refused, and the message hands back the spelling that works. ruff gives it two
// opposite meanings (`/vendor` excludes nothing, `/*.py` everything), so there is none to copy.
#[test]
fn a_leading_slash_is_refused_and_names_the_spelling_that_works() {
    let scratch = Scratch::new("exclude-leading-slash");
    scratch.write("vendor/root_only.py", &long_comment("root retry policy"));

    // The advice is the user's own entry minus the slash: dropping the trailing `/` would widen
    // `./generated.py/` to also match the file.
    for (entry, advice) in [
        ("/vendor", "./vendor"),
        ("/vendor/", "./vendor/"),
        ("/./vendor", "./vendor"),
        ("/vendor/generated", "./vendor/generated"),
    ] {
        scratch.write(
            "pyproject.toml",
            &format!("[tool.tooprolix]\nexclude = [\"{entry}\"]\n"),
        );

        let output = scratch.check(&[]);

        assert_eq!(
            output.status.code(),
            Some(2),
            "`{entry}` anchors in a way ruff reads inconsistently and was accepted anyway: \
             {output:?}"
        );
        let stderr = stderr_of(&output);
        assert!(
            stderr.contains("exclude") && stderr.contains("pyproject.toml"),
            "`{entry}`: the message names neither the key nor the file: {stderr:?}"
        );
        // `ends_with`, since `contains("./vendor")` also matches `././vendor` or an appended clause.
        assert!(
            stderr
                .trim_end()
                .ends_with(&format!("write `{advice}` instead")),
            "`{entry}`: the message does not end by advising exactly `{advice}`, the spelling that \
             does what the user meant: {stderr:?}"
        );
        // A glob with a `/` is a whole base-relative path, so it excludes only the root one.
        assert!(
            !stderr.contains("any depth"),
            "`{entry}`: the message promises an any-depth spelling that does not match at any \
             depth: {stderr:?}"
        );
    }
}

// A rejected entry is never offered a rejected fix: for `/!vendor`, both spellings the slash advice
// would name hit the negation guard, so the advice is withheld.
#[test]
fn a_refusal_never_recommends_a_spelling_that_is_also_refused() {
    let scratch = Scratch::new("exclude-unhelpable");
    scratch.write("app.py", &long_comment("retry policy"));

    // Premise: both spellings really are refused.
    for rejected in ["./!vendor", "!vendor"] {
        scratch.write(
            "pyproject.toml",
            &format!("[tool.tooprolix]\nexclude = [\"{rejected}\"]\n"),
        );
        assert_eq!(
            scratch.check(&[]).status.code(),
            Some(2),
            "`{rejected}` is accepted, so this test no longer pins anything"
        );
    }

    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"/!vendor\"]\n",
    );
    let output = scratch.check(&[]);
    let stderr = stderr_of(&output);

    assert_eq!(output.status.code(), Some(2), "{output:?}");
    for promise in ["./!vendor", "`!vendor`"] {
        assert!(
            !stderr.contains(promise),
            "the refusal tells the user to write `{promise}`, which the next guard also refuses — \
             one exit 2 handing off to another: {stderr:?}"
        );
    }
}

#[test]
fn an_exclude_entry_that_can_never_match_is_refused() {
    let scratch = Scratch::new("exclude-unmatchable");
    scratch.write("app.py", &long_comment("retry policy"));

    for entry in ["../vendor", "vendor/../other", "..", "."] {
        scratch.write(
            "pyproject.toml",
            &format!("[tool.tooprolix]\nexclude = [\"{entry}\"]\n"),
        );

        let output = scratch.check(&[]);

        assert_eq!(
            output.status.code(),
            Some(2),
            "`{entry}` can never match and was accepted anyway: {output:?}"
        );
        assert!(
            stderr_of(&output).contains("exclude") && stderr_of(&output).contains("pyproject.toml"),
            "`{entry}`: the message names neither the key nor the file: {:?}",
            stderr_of(&output)
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Graceful degradation: an unreadable file is a diagnostic, but a partial run never exits 0. Exit 1
// cannot say why, so JSON carries `complete`. `skipped` (could not read) makes a run incomplete;
// `excluded` (told not to look) does not.
// ---------------------------------------------------------------------------------------------

/// Unparsable by syntax, not missing, so the walk still yields it.
const UNPARSABLE: &str = "def settle(:\n    pass\n";

fn document_of(output: &Output) -> serde_json::Value {
    serde_json::from_str(stdout_of(output)).unwrap_or_else(|error| {
        panic!(
            "stdout is not one JSON document ({error}): {:?} / stderr {:?}",
            stdout_of(output),
            stderr_of(output)
        )
    })
}

#[test]
fn a_broken_file_no_longer_hides_the_findings_of_the_files_that_parsed() {
    let scratch = Scratch::new("graceful-ac1");
    scratch.write("broken.py", UNPARSABLE);
    scratch.write("fat.py", &long_comment("retry policy"));

    let text = scratch.check(&[]);
    let json = scratch.check(&["--format", "json"]);

    assert_eq!(text.status.code(), Some(1), "{text:?}");
    assert!(
        stdout_of(&text).contains("fat.py:1-20: TPX001"),
        "the finding of the file that parsed was withheld: {:?}",
        stdout_of(&text)
    );
    assert!(
        stdout_of(&text)
            .ends_with("Found 1 findings (TPX001: 1); check incomplete: 1 file skipped.\n"),
        "the partial finding aggregate lost its count or incomplete suffix: {:?}",
        stdout_of(&text)
    );
    assert!(
        stderr_of(&text).contains("1 file(s) skipped:") && stderr_of(&text).contains("broken.py"),
        "the skipped file is not named: {:?}",
        stderr_of(&text)
    );
    assert!(
        stderr_of(&text).contains("could not parse Python source"),
        "the skipped file is named without a reason: {:?}",
        stderr_of(&text)
    );

    assert_eq!(json.status.code(), Some(1), "{json:?}");
    let document = document_of(&json);
    assert_eq!(document["schema_version"], "2");
    assert_eq!(document["complete"], false);
    assert_eq!(document["findings"][0]["code"], "TPX001");
    assert_eq!(
        document["skipped"].as_array().map(Vec::len),
        Some(1),
        "{document}"
    );
    assert!(
        document["skipped"][0]["path"]
            .as_str()
            .is_some_and(|path| path.ends_with("broken.py")),
        "{document}"
    );
    assert!(
        stderr_of(&json).contains("broken.py"),
        "the JSON run said nothing on stderr about the file it could not read: {:?}",
        stderr_of(&json)
    );
}

#[test]
fn a_file_in_another_encoding_is_skipped_with_a_reason_that_names_it_once() {
    let scratch = Scratch::new("latin-1");
    let path = scratch.write("latin.py", "");
    std::fs::write(&path, b"# -*- coding: latin-1 -*-\n# caf\xe9\n").expect("the file is writable");

    let output = scratch.check(&["--format", "json"]);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        document_of(&output)["skipped"][0]["reason"],
        "could not read: stream did not contain valid UTF-8"
    );
    assert_eq!(stderr_of(&output).matches("latin.py").count(), 1);
}

#[test]
fn a_partial_run_never_exits_zero_even_with_nothing_to_report() {
    let scratch = Scratch::new("graceful-never-zero");
    scratch.write("broken.py", UNPARSABLE);
    scratch.write("clean.py", "\"\"\"Short.\"\"\"\n");

    let output = scratch.check(&[]);
    let json = scratch.check(&["--format", "json"]);

    assert_eq!(
        output.status.code(),
        Some(1),
        "a tree that was not fully read reported itself measured and clean: {output:?}"
    );
    assert_eq!(
        stdout_of(&output),
        "No findings; check incomplete: 1 file skipped.\n",
        "the incomplete no-findings summary drifted: {:?}",
        stdout_of(&output)
    );
    assert!(
        stderr_of(&output).contains("broken.py"),
        "exit 1 with no finding and no reason is unreadable: {:?}",
        stderr_of(&output)
    );

    assert_eq!(json.status.code(), Some(1), "{json:?}");
    let document = document_of(&json);
    assert_eq!(
        document["complete"], false,
        "the machine-readable completeness channel says the tree was complete: \
         {document}"
    );
    assert_eq!(document["findings"].as_array().map(Vec::len), Some(0));
}

#[test]
fn a_tree_where_no_file_could_be_read_does_not_look_successful() {
    let scratch = Scratch::new("graceful-none-readable");
    scratch.write("a.py", UNPARSABLE);
    scratch.write("b.py", UNPARSABLE);

    let output = scratch.check(&[]);
    let json = scratch.check(&["--format", "json"]);

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        stdout_of(&output),
        "No findings; check incomplete: 2 files skipped.\n"
    );
    assert!(
        stderr_of(&output).contains("2 file(s) skipped:"),
        "{:?}",
        stderr_of(&output)
    );
    for name in ["a.py", "b.py"] {
        assert!(
            stderr_of(&output).contains(name),
            "{name} was skipped in silence: {:?}",
            stderr_of(&output)
        );
    }

    let document = document_of(&json);
    assert_eq!(document["complete"], false);
    assert_eq!(document["skipped"].as_array().map(Vec::len), Some(2));
}

// All three fields are always present: absence would read as "fully measured".
#[test]
fn the_json_document_carries_completeness_in_both_directions() {
    let scratch = Scratch::new("graceful-complete");
    scratch.write("fat.py", &long_comment("retry policy"));

    // The complete run first, so the partial one is a change and not a constant.
    let complete = scratch.check(&["--format", "json"]);
    scratch.write("broken.py", UNPARSABLE);
    let partial = scratch.check(&["--format", "json"]);

    let whole = document_of(&complete);
    assert_eq!(complete.status.code(), Some(1), "{complete:?}");
    assert_eq!(whole["schema_version"], "2");
    assert_eq!(whole["complete"], true);
    assert_eq!(
        whole["skipped"].as_array().map(Vec::len),
        Some(0),
        "`skipped` must be present and empty on a complete run, never absent: {whole}"
    );
    assert_eq!(
        whole["excluded"].as_array().map(Vec::len),
        Some(0),
        "`excluded` must be present and empty when nothing is excluded, never absent: {whole}"
    );
    assert_eq!(whole["findings"].as_array().map(Vec::len), Some(1));

    let part = document_of(&partial);
    assert_eq!(part["complete"], false);
    assert_eq!(part["skipped"].as_array().map(Vec::len), Some(1));
    assert!(
        part["skipped"][0]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("could not parse")),
        "the machine-readable channel carries a path with no reason: {part}"
    );
    assert_eq!(
        part["findings"].as_array().map(Vec::len),
        Some(1),
        "the finding of the readable file vanished from the document: {part}"
    );
}

// `skipped` and `excluded` come from a walk whose order is not guaranteed.
#[test]
fn a_partial_run_is_reproducible_byte_for_byte() {
    // Enough files that an unsorted list can visibly disagree.
    let scratch = Scratch::new("graceful-determinism");
    for name in ["zulu", "alpha", "mike", "bravo", "yankee", "charlie"] {
        scratch.write(&format!("{name}.py"), UNPARSABLE);
        scratch.write(&format!("vendor/{name}.py"), UNPARSABLE);
    }
    scratch.write("fat.py", &long_comment("retry policy"));
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor/*.py\"]\n",
    );

    let text = (scratch.check(&[]), scratch.check(&[]));
    let json = (
        scratch.check(&["--format", "json"]),
        scratch.check(&["--format", "json"]),
    );

    // Non-empty first: two empty outputs are identical for the wrong reason.
    assert!(!stdout_of(&text.0).is_empty() && !stderr_of(&text.0).is_empty());
    assert_eq!(stdout_of(&text.0), stdout_of(&text.1));
    assert_eq!(stderr_of(&text.0), stderr_of(&text.1));

    let document = document_of(&json.0);
    assert_eq!(document["skipped"].as_array().map(Vec::len), Some(6));
    assert_eq!(document["excluded"].as_array().map(Vec::len), Some(6));
    assert_eq!(stdout_of(&json.0), stdout_of(&json.1));
    assert_eq!(stderr_of(&json.0), stderr_of(&json.1));

    // Identical between runs is not the same as ordered.
    let skipped: Vec<&str> = document["skipped"]
        .as_array()
        .expect("an array")
        .iter()
        .map(|entry| entry["path"].as_str().expect("a path"))
        .collect();
    let mut sorted = skipped.clone();
    sorted.sort_unstable();
    assert_eq!(skipped, sorted, "`skipped` is in walk order: {document}");
    let excluded: Vec<&str> = document["excluded"]
        .as_array()
        .expect("an array")
        .iter()
        .map(|entry| entry.as_str().expect("a path"))
        .collect();
    let mut sorted = excluded.clone();
    sorted.sort_unstable();
    assert_eq!(excluded, sorted, "`excluded` is in walk order: {document}");
}

// Text stays silent about exclusions, which would otherwise warn on every run of a configured
// repository.
#[test]
fn a_skipped_file_and_an_excluded_file_are_two_different_channels() {
    let scratch = Scratch::new("graceful-two-channels");
    scratch.write("broken.py", UNPARSABLE);
    scratch.write("vendor/generated.py", &long_comment("generated policy"));
    scratch.write("fat.py", &long_comment("retry policy"));
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor\"]\n",
    );

    let json = scratch.check(&["--format", "json"]);
    let text = scratch.check(&[]);

    let document = document_of(&json);
    assert_eq!(
        document["skipped"].as_array().map(Vec::len),
        Some(1),
        "{document}"
    );
    assert!(
        document["skipped"][0]["path"]
            .as_str()
            .is_some_and(|path| path.ends_with("broken.py")),
        "the refusal channel does not hold the file that was refused: {document}"
    );
    assert_eq!(
        document["excluded"].as_array().map(|paths| paths
            .iter()
            .map(|path| path.as_str().expect("a path"))
            .collect::<Vec<_>>()),
        // The walk's spelling, as in `findings[].path`, so a consumer can join the two.
        Some(vec!["./vendor"]),
        "the boundary channel does not hold exactly the excluded path: {document}"
    );
    assert_eq!(
        document["complete"], false,
        "an unreadable file did not make the run incomplete: {document}"
    );
    assert!(
        !stdout_of(&json).contains("generated.py"),
        "an excluded file was measured: {document}"
    );

    assert!(
        stderr_of(&text).contains("broken.py"),
        "{:?}",
        stderr_of(&text)
    );
    assert!(
        !stderr_of(&text).contains("vendor") && !stderr_of(&text).contains("exclude"),
        "the text output warned about a file the project excluded on purpose: {:?}",
        stderr_of(&text)
    );
}

#[test]
fn an_excluded_tree_is_a_complete_measurement_of_what_was_in_scope() {
    let scratch = Scratch::new("graceful-excluded-complete");
    scratch.write("vendor/fat.py", &long_comment("vendored retry policy"));
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor\"]\n",
    );

    let output = scratch.check(&["--format", "json"]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let document = document_of(&output);
    assert_eq!(
        document["complete"], true,
        "a deliberate boundary was reported as a failed measurement: {document}"
    );
    assert_eq!(document["skipped"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        document["excluded"].as_array().map(|paths| paths
            .iter()
            .map(|path| path.as_str().expect("a path"))
            .collect::<Vec<_>>()),
        Some(vec!["./vendor"]),
        "{document}"
    );
}

// A separate call site from a parse failure.
#[test]
#[cfg(unix)]
fn a_file_unreadable_by_permissions_is_skipped_and_not_a_refusal_to_run() {
    use std::os::unix::fs::PermissionsExt as _;

    let scratch = Scratch::new("graceful-permissions");
    let locked = scratch.write("locked.py", "\"\"\"Perfectly valid Python.\"\"\"\n");
    scratch.write("fat.py", &long_comment("retry policy"));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))
        .expect("the mode bits are settable");

    let output = scratch.check(&["--format", "json"]);
    let readable = std::fs::read_to_string(&locked).is_ok();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644))
        .expect("the mode bits are restorable");

    // Meaningless unless the file really is unreadable to this user (root ignores mode bits).
    assert!(
        !readable,
        "the test user can read a 0o000 file (running as root?), so nothing was proved"
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let document = document_of(&output);
    assert_eq!(document["complete"], false, "{document}");
    assert_eq!(
        document["skipped"].as_array().map(Vec::len),
        Some(1),
        "an io failure took a different path from a parse failure: {document}"
    );
    assert!(
        document["skipped"][0]["path"]
            .as_str()
            .is_some_and(|path| path.ends_with("locked.py")),
        "{document}"
    );
    assert_eq!(
        document["findings"][0]["code"], "TPX001",
        "the readable file's finding was withheld: {document}"
    );
}

#[test]
fn a_skipped_cluster_member_makes_the_run_warn_that_the_graph_is_incomplete() {
    let scratch = Scratch::new("graceful-cluster");
    scratch.write("a.py", SHARED_RATIONALE);
    scratch.write("b.py", SHARED_RATIONALE);
    scratch.write("c.py", SHARED_RATIONALE);

    let whole = scratch.check(&[]);
    scratch.write("c.py", &format!("{SHARED_RATIONALE}{UNPARSABLE}"));
    let partial = scratch.check(&[]);

    assert!(
        stdout_of(&whole).contains("in 3 places"),
        "the fixture never had the member it is about to lose: {}",
        stdout_of(&whole)
    );
    assert!(
        !stderr_of(&whole).contains("incomplete"),
        "a complete run warned about an incomplete graph: {:?}",
        stderr_of(&whole)
    );

    assert_eq!(partial.status.code(), Some(1), "{partial:?}");
    assert!(
        stdout_of(&partial).contains("in 2 places"),
        "the cluster did not change, so there is nothing for the warning to be about: {}",
        stdout_of(&partial)
    );
    assert!(
        stderr_of(&partial).contains("TPX003") && stderr_of(&partial).contains("incomplete"),
        "the cluster graph was computed over a subset and the run did not say so: {:?}",
        stderr_of(&partial)
    );
}

#[test]
fn the_incomplete_graph_warning_is_absent_when_tpx003_never_ran() {
    let scratch = Scratch::new("graceful-cluster-ignored");
    scratch.write("a.py", SHARED_RATIONALE);
    scratch.write("broken.py", UNPARSABLE);
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nignore = [\"TPX003\"]\n",
    );

    let output = scratch.check(&[]);

    assert!(
        stderr_of(&output).contains("1 file(s) skipped:"),
        "the skipped file stopped being reported because a rule was off: {:?}",
        stderr_of(&output)
    );
    assert!(
        !stderr_of(&output).contains("TPX003"),
        "the run warned that a disabled rule was computed over a subset: {:?}",
        stderr_of(&output)
    );
}

#[test]
fn exit_two_now_means_only_that_the_run_could_not_start() {
    let scratch = Scratch::new("graceful-exit-two");
    scratch.write("broken.py", UNPARSABLE);
    scratch.write("notes.txt", "not Python at all\n");

    // The three ways to fail before reading anything, and the case that left the set.
    let missing_path = scratch.check_from("", "nowhere");
    let not_python = scratch.check_from("", "notes.txt");
    scratch.write(
        "pyproject.toml",
        "[tool.tooprolix]\nignore = [\"TPX999\"]\n",
    );
    let broken_config = scratch.check(&[]);
    std::fs::remove_file(scratch.root.join("pyproject.toml")).expect("the file is removable");
    let unparsable_file = scratch.check(&[]);

    for (name, output) in [
        ("a path that does not exist", &missing_path),
        ("a non-Python file named directly", &not_python),
        ("an unknown rule code in the configuration", &broken_config),
    ] {
        assert_eq!(
            output.status.code(),
            Some(2),
            "{name} stopped being a tool error: {output:?}"
        );
    }
    assert_eq!(
        unparsable_file.status.code(),
        Some(1),
        "an unparsable file still refuses to run, so exit 2 was never narrowed: {unparsable_file:?}"
    );
}

// An unreadable directory is exit 1 below the root and exit 2 at it. Both in one test, since turning every walk error into a skip would delete exit 2.
#[test]
#[cfg(unix)]
fn an_unreadable_directory_inside_the_tree_is_skipped_rather_than_fatal() {
    use std::os::unix::fs::PermissionsExt as _;

    // A real finding is at stake, so "no findings" cannot mean "nothing there".
    let scratch = Scratch::new("walk-unreadable");
    scratch.write("fat.py", &long_comment("retry policy"));
    let locked = scratch.root.join("locked");
    std::fs::create_dir(&locked).expect("a scratch directory is creatable");
    std::fs::write(locked.join("hidden.py"), SHARED_RATIONALE).expect("writable");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).expect("chmod");
    // Root ignores mode bits; sampled now because permissions are restored before the asserts.
    let root_ignores_the_mode_bits = std::fs::read_dir(&locked).is_ok();

    let inside = scratch.check(&["--format", "json"]);
    let inside_text = scratch.check(&[]);
    // The same failure at the root of the walk.
    std::fs::set_permissions(&scratch.root, std::fs::Permissions::from_mode(0o000)).expect("chmod");
    let at_the_root = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(["check", scratch.root.to_str().expect("utf-8")])
        .current_dir(repository_root())
        .output()
        .expect("the binary cargo just built is executable");

    // Restore before asserting, or a failure leaves an undeletable tree behind.
    std::fs::set_permissions(&scratch.root, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    // Meaningless unless `chmod 000` actually stopped someone.
    assert!(
        !root_ignores_the_mode_bits,
        "a `chmod 000` directory is still readable to this user (running as root?), so neither \
         half of this test proves anything"
    );

    assert_eq!(
        inside.status.code(),
        Some(1),
        "an unreadable directory inside the tree still takes the whole run down: {inside:?}"
    );
    let document = document_of(&inside);
    assert_eq!(
        document["complete"], false,
        "a directory the walk could not enter left the run marked whole: {document}"
    );
    assert_eq!(
        document["findings"][0]["code"], "TPX001",
        "the finding of the readable file was thrown away with the walk error: {document}"
    );
    assert!(
        document["skipped"]
            .as_array()
            .is_some_and(|entries| entries.len() == 1
                && entries[0]["path"]
                    .as_str()
                    .is_some_and(|path| path.ends_with("locked"))),
        "the unreadable directory is in neither channel: {document}"
    );
    assert!(
        stdout_of(&inside_text).contains("TPX001") && stderr_of(&inside_text).contains("locked"),
        "text: {:?} / {:?}",
        stdout_of(&inside_text),
        stderr_of(&inside_text)
    );

    assert_eq!(
        at_the_root.status.code(),
        Some(2),
        "an unreadable ROOT was reported as a partial measurement, so exit 2 is now unreachable \
         and the guard fails open: {at_the_root:?}"
    );
    assert_eq!(stdout_of(&at_the_root), "");
}

// A walk always skips a `*.py`-named symlink: "where does the target live" never answered "was it
// measured in this run" (a target under the root can still be unwalked). Reading the FIFO would
// block forever.
#[test]
#[cfg(unix)]
fn a_path_named_python_that_is_not_a_regular_file_is_not_counted_as_measured() {
    let scratch = Scratch::new("walk-not-a-file");
    scratch.write("real.py", SHARED_RATIONALE);
    scratch.write("pkg/dup.py", SHARED_RATIONALE);
    std::os::unix::fs::symlink(scratch.root.join("real.py"), scratch.root.join("alias.py"))
        .expect("a symlink is creatable");
    // Kept alive for the whole test: `Scratch` deletes on drop, which would make `outsider.py` dangle.
    let elsewhere = Scratch::new("walk-not-a-file-elsewhere");
    let outside_target = elsewhere.write("out_of_tree.py", SHARED_RATIONALE);
    std::os::unix::fs::symlink(&outside_target, scratch.root.join("outsider.py"))
        .expect("a symlink is creatable");
    assert!(
        std::fs::metadata(scratch.root.join("outsider.py")).is_ok_and(|meta| meta.is_file())
            && !outside_target.starts_with(&scratch.root),
        "`outsider.py` must RESOLVE and resolve OUTSIDE the walked tree, or it proves nothing"
    );
    let dangling = scratch.root.join("dead.py");
    std::os::unix::fs::symlink(scratch.root.join("nothing-is-here.py"), &dangling)
        .expect("a symlink is creatable");
    // The links differ on disk (`dead.py` dangles) but not in outcome.
    assert!(
        std::fs::symlink_metadata(&dangling)
            .expect("the link itself exists")
            .is_symlink()
            && std::fs::metadata(&dangling).is_err(),
        "`dead.py` resolves, so the fixture no longer covers the dangling case at all"
    );
    assert!(
        std::fs::metadata(scratch.root.join("alias.py")).is_ok_and(|meta| meta.is_file()),
        "`alias.py` does not resolve, so the fixture no longer covers the resolving case at all"
    );
    // `mkfifo(1)`, not `mkfifo(2)`: the crate denies `unsafe` and avoids `libc` for one call.
    let fifo = scratch.root.join("probe.py");
    let made = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo(1) is a POSIX utility");
    assert!(
        made.success(),
        "the fixture needs a real FIFO to prove anything"
    );
    assert!(
        !fifo.is_file() && fifo.exists(),
        "the fixture is an ordinary file, so it proves nothing"
    );

    let walked = scratch.check(&["--format", "json"]);
    let named = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .args(["check", "probe.py", "--format", "json"])
        .current_dir(&scratch.root)
        .output()
        .expect("the binary cargo just built is executable");

    let document = document_of(&walked);
    assert_eq!(
        document["complete"], false,
        "a tree holding an unread `.py` reported itself fully measured: {document}"
    );
    let skipped: Vec<&str> = document["skipped"]
        .as_array()
        .expect("an array")
        .iter()
        .map(|entry| entry["path"].as_str().expect("a path"))
        .collect();
    // The exact set catches both under-reach and over-reach.
    assert_eq!(
        skipped,
        vec!["./alias.py", "./dead.py", "./outsider.py", "./probe.py"],
        "a `.py`-named entry the walk never read is missing from the report: {document}"
    );
    assert_eq!(walked.status.code(), Some(1), "{walked:?}");
    // Every symlink carries the same reason: the walk did not follow it.
    for link in ["./alias.py", "./dead.py", "./outsider.py"] {
        assert!(
            document["skipped"]
                .as_array()
                .expect("an array")
                .iter()
                .any(|entry| entry["path"] == link
                    && entry["reason"]
                        .as_str()
                        .is_some_and(|reason| reason.contains("symlink"))),
            "{link} is missing, or is reported without saying it was a link the walk did not \
             follow: {document}"
        );
    }
    assert!(
        stdout_of(&walked).contains("in 2 places"),
        "the two real sources stopped being a cluster, so the walk changed shape: {}",
        stdout_of(&walked)
    );

    assert_eq!(
        named.status.code(),
        Some(1),
        "a FIFO named directly exited 0 with `no Python files`: {named:?}"
    );
    assert_eq!(document_of(&named)["complete"], false);
    assert!(
        !stderr_of(&named).contains("no Python files"),
        "the run blamed an absence of Python for a `.py` it had just reported as unread: {:?}",
        stderr_of(&named)
    );
}

// The link resolves inside the tree to a file the walk never reads. The target is first proved to
// be a real finding through the direct-argument path.
#[test]
#[cfg(unix)]
fn a_tree_holding_a_symlinked_source_is_not_reported_as_a_clean_measurement() {
    let scratch = Scratch::new("link-inside-tree");
    scratch.write("clean.py", "\"\"\"Short.\"\"\"\n");
    scratch.write(
        "notes.txt",
        &format!(
            "import os\n{}",
            SHARED_RATIONALE
                .trim_start_matches("import os\n")
                .repeat(10)
        ),
    );
    std::os::unix::fs::symlink(
        scratch.root.join("notes.txt"),
        scratch.root.join("alias.py"),
    )
    .expect("a symlink is creatable");
    let named_directly = scratch.check_from("", "alias.py");
    assert_eq!(
        named_directly.status.code(),
        Some(1),
        "the target is not a finding, so this test asserts nothing: {named_directly:?}"
    );

    let output = scratch.check(&[]);
    let json = scratch.check(&["--format", "json"]);

    assert_eq!(
        stdout_of(&output),
        "No findings; check incomplete: 1 file skipped.\n",
        "a tree holding an unmeasured `.py` lost its incomplete summary"
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let document = document_of(&json);
    assert_eq!(
        document["complete"], false,
        "the document claimed to be whole over a source it never opened: {document}"
    );
    assert!(
        document["skipped"]
            .as_array()
            .expect("an array")
            .iter()
            .any(|entry| entry["path"] == "./alias.py"),
        "the link is not named as unread: {document}"
    );
    assert!(
        stdout_of(&named_directly).contains("TPX001"),
        "naming the link directly stopped measuring it: {:?}",
        stdout_of(&named_directly)
    );
}

/// Every `skipped` path of a JSON run over `arguments`, after checking that `complete` and the exit
/// code agree with it. The tree must hold no finding.
#[cfg(unix)]
fn skipped_paths(scratch: &Scratch, arguments: &[&str]) -> Vec<String> {
    let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
        .arg("check")
        .args(arguments)
        .args(["--format", "json"])
        .current_dir(&scratch.root)
        .output()
        .expect("the binary cargo just built is executable");
    let document = document_of(&output);
    let skipped: Vec<String> = document["skipped"]
        .as_array()
        .expect("an array")
        .iter()
        .map(|entry| entry["path"].as_str().expect("a path").to_owned())
        .collect();
    assert_eq!(document["complete"], skipped.is_empty(), "{document}");
    assert_eq!(
        output.status.code(),
        Some(i32::from(!skipped.is_empty())),
        "{output:?}"
    );
    skipped
}

#[test]
#[cfg(unix)]
fn a_directory_link_is_skipped_unless_this_run_walked_its_target() {
    let scratch = Scratch::new("directory-link");
    for file in [
        "app/main.py",
        "app/pkg/deep/a.py",
        "app/.hidden/b.py",
        "shared/c.py",
    ] {
        scratch.write(file, "x = 1\n");
    }
    for (target, link) in [
        ("../shared", "app/outside"),
        ("../shared", "app/outside.py"),
        (".hidden", "app/hidden"),
        ("..", "app/parent"),
        ("pkg/deep", "app/inside"),
        ("pkg", "app/inside.py"),
        (".", "app/itself"),
        ("nothing-is-here", "app/dangling"),
    ] {
        std::os::unix::fs::symlink(target, scratch.root.join(link)).expect("a link");
    }

    let unread = ["hidden", "outside", "outside.py", "parent"].map(|link| format!("app/{link}"));
    assert_eq!(skipped_paths(&scratch, &["app"]), unread);
    // Another root of the same run reads `shared`, whatever the order and the spelling.
    let still_unread = ["app/hidden"];
    assert_eq!(skipped_paths(&scratch, &["app", "shared"]), still_unread);
    assert_eq!(
        skipped_paths(&scratch, &["app/outside.py", "app"]),
        still_unread
    );
    assert_eq!(skipped_paths(&scratch, &["."]), ["./app/hidden"]);

    let text = scratch.check_from("", "app");
    assert_eq!(
        stdout_of(&text),
        "No findings; check incomplete: 4 files skipped.\n"
    );
    assert!(
        stderr_of(&text).contains(
            "  app/outside: symlinks are not followed, so nothing behind this one was measured\n"
        ),
        "{text:?}"
    );
}

#[test]
#[cfg(unix)]
fn a_link_whose_target_cannot_be_examined_is_skipped() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("directory-link-locked");
    scratch.write("app/main.py", "x = 1\n");
    scratch.write("locked/shared/a.py", "x = 1\n");
    std::os::unix::fs::symlink("../locked/shared", scratch.root.join("app/shared"))
        .expect("a link");
    let locked = scratch.root.join("locked");
    let set_mode = |mode| {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode))
            .expect("the mode is settable");
    };

    set_mode(0o000);
    // Root ignores the mode, so the link resolves and is a skip all the same.
    let skipped = skipped_paths(&scratch, &["app"]);
    set_mode(0o755);

    assert_eq!(skipped, ["app/shared"]);
}

#[test]
#[cfg(unix)]
fn a_directory_link_into_a_repository_ignores_the_gitignore_above_it() {
    let scratch = Scratch::new("directory-link-repository");
    scratch.write("app/main.py", "x = 1\n");
    scratch.write("libs/.gitignore", "build/\n");
    scratch.write("libs/repo/build/a.py", "x = 1\n");
    std::os::unix::fs::symlink("../libs/repo", scratch.root.join("app/repo")).expect("a link");

    assert!(skipped_paths(&scratch, &["app"]).is_empty());
    scratch.write("libs/repo/.git/HEAD", "");
    assert_eq!(skipped_paths(&scratch, &["app"]), ["app/repo"]);

    // A search of `libs`, outside git, hides `build` and must not vouch for the repository in it.
    std::fs::create_dir(scratch.root.join("other")).expect("a directory");
    std::os::unix::fs::symlink("../libs", scratch.root.join("other/libs")).expect("a link");
    for roots in [["app", "other"], ["other", "app"]] {
        assert_eq!(skipped_paths(&scratch, &roots), ["app/repo"], "{roots:?}");
    }
}

// The target is searched as if it were named on the command line.
#[test]
#[cfg(unix)]
fn a_directory_link_is_skipped_only_when_unread_python_is_behind_it() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("directory-link-python");
    for file in [
        "app/main.py",
        "assets/logo.png",
        "assets/.hidden/a.py",
        "generated/a.py",
        "ring/readme.md",
        "sources/deep/a.py",
        "chain/readme.md",
        "aliases/readme.md",
        "build/a.py",
        "partly/locked/readme.md",
    ] {
        scratch.write(file, "x = 1\n");
    }
    scratch.write("generated/.gitignore", "*.py\n");
    scratch.write(".gitignore", "build\n");
    for (target, link) in [
        ("../ring", "ring/again"),
        ("../sources", "chain/next"),
        ("../sources/deep/a.py", "aliases/a.py"),
    ] {
        std::os::unix::fs::symlink(target, scratch.root.join(link)).expect("a link");
    }
    for target in [
        "aliases",
        "assets",
        "build",
        "chain",
        "generated",
        "partly",
        "ring",
        "sources",
    ] {
        let link = scratch.root.join("app").join(format!("to-{target}"));
        std::os::unix::fs::symlink(format!("../{target}"), link).expect("a link");
    }
    let locked = scratch.root.join("partly/locked");
    let set_mode = |mode| {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode))
            .expect("the mode is settable");
    };

    let readable = skipped_paths(&scratch, &["app"]);
    set_mode(0o000);
    let partly_locked = skipped_paths(&scratch, &["app"]);
    let refused = std::fs::read_dir(&locked).is_err();
    set_mode(0o755);

    assert_eq!(
        readable,
        [
            "app/to-aliases",
            "app/to-build",
            "app/to-chain",
            "app/to-sources"
        ]
    );
    assert!(refused, "running as root? `chmod 000` stopped nobody");
    assert_eq!(
        partly_locked,
        [
            "app/to-aliases",
            "app/to-build",
            "app/to-chain",
            "app/to-partly",
            "app/to-sources"
        ]
    );
}

// The project sits below a directory with the excluded name, which must not exclude everything in it.
#[test]
#[cfg(unix)]
fn a_link_into_an_excluded_directory_is_excluded_too() {
    let scratch = Scratch::new("directory-link-to-excluded");
    scratch.write(
        "vendor/project/pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"vendor\", \"*_pb2.py\"]\n",
    );
    for file in [
        "app/main.py",
        "vendor/deep/a.py",
        "protos/a_pb2.py",
        "lib/a.py",
    ] {
        scratch.write(&format!("vendor/project/{file}"), "x = 1\n");
    }
    for (target, link) in [
        ("../vendor", "third"),
        ("../vendor/deep", "third-deep"),
        ("../protos", "protos"),
        ("../lib", "lib"),
    ] {
        let link = scratch.root.join("vendor/project/app").join(link);
        std::os::unix::fs::symlink(target, link).expect("a link");
    }

    // Naming a target measures it, but the link stays what it is.
    for roots in [&["app"][..], &["app", "vendor"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .arg("check")
            .args(roots)
            .args(["--format", "json"])
            .current_dir(scratch.root.join("vendor/project"))
            .output()
            .expect("the binary cargo just built is executable");

        let document = document_of(&output);
        assert_eq!(
            document["excluded"],
            serde_json::json!(["app/third", "app/third-deep"]),
            "{roots:?}"
        );
        assert_eq!(document["skipped"].as_array().map(Vec::len), Some(1));
        assert_eq!(document["skipped"][0]["path"], "app/lib");
    }
}

#[test]
#[cfg(unix)]
fn a_directory_link_is_not_skipped_when_every_file_behind_it_was_named() {
    let scratch = Scratch::new("directory-link-named-files");
    for file in ["app/main.py", "shared/a.py", "shared/b.py"] {
        scratch.write(file, "x = 1\n");
    }
    std::os::unix::fs::symlink("../shared", scratch.root.join("app/link")).expect("a link");

    let one = skipped_paths(&scratch, &["app", "shared/a.py"]);
    let both = skipped_paths(&scratch, &["app/link/b.py", "app", "shared/a.py"]);

    assert_eq!(one, ["app/link"]);
    assert_eq!(both, [""; 0]);
}

// The matcher cuts its base off by bytes, so `appgen/a.py` would read as `gen/a.py` below `app`.
#[test]
#[cfg(unix)]
fn exclude_does_not_reach_behind_a_link_out_of_its_own_directory() {
    let scratch = Scratch::new("directory-link-prefix");
    scratch.write(
        "app/pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"gen/*.py\"]\n",
    );
    scratch.write("app/main.py", "x = 1\n");
    scratch.write("appgen/a.py", "x = 1\n");
    std::os::unix::fs::symlink("../appgen", scratch.root.join("app/link")).expect("a link");

    assert_eq!(skipped_paths(&scratch, &["app"]), ["app/link"]);
}

#[test]
#[cfg(unix)]
fn a_directory_link_named_as_the_root_is_walked_and_not_skipped() {
    let scratch = Scratch::new("directory-link-root");
    scratch.write("shared/a.py", &long_comment("retry policy"));
    for link in ["alias", "alias.py"] {
        std::os::unix::fs::symlink("shared", scratch.root.join(link)).expect("a link");

        let output = scratch.check_from("", link);

        assert!(
            stdout_of(&output).starts_with(&format!("{link}/a.py:")),
            "{output:?}"
        );
        assert_eq!(stderr_of(&output), "");
    }
}

#[test]
#[cfg(unix)]
fn an_excluded_directory_link_is_a_boundary_and_not_a_skip() {
    let scratch = Scratch::new("directory-link-excluded");
    scratch.write("shared/a.py", "x = 1\n");
    scratch.write("app/main.py", "x = 1\n");
    scratch.write(
        "app/pyproject.toml",
        "[tool.tooprolix]\nexclude = [\"shared\"]\n",
    );
    std::os::unix::fs::symlink("../shared", scratch.root.join("app/shared")).expect("a link");

    let output = scratch.check_from("app", ".");
    assert_eq!(stdout_of(&output), "All checks passed!\n", "{output:?}");

    let document = document_of(
        &Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .args(["check", "app", "--format", "json"])
            .current_dir(&scratch.root)
            .output()
            .expect("the binary cargo just built is executable"),
    );
    assert_eq!(document["complete"], true, "{document}");
    assert_eq!(document["excluded"], serde_json::json!(["app/shared"]));
}

// Not by a re-run: walk order is stable on one disk, so an unsorted output would match itself.
#[test]
fn the_marker_diagnostics_are_emitted_in_a_deterministic_order() {
    // Written out of alphabetical order, one nested, so the walk cannot agree with the sort by luck.
    let block = |name: &str| {
        format!(
            "# The {name} path is described here because the reason is not obvious from the code.\n\
             # It matters on retry, where the caller expects steady progress on every attempt.\n"
        )
    };
    let names = ["middle", "zebra", "beta", "alpha", "nested/deep"];

    let unknown = Scratch::new("order-unknown-code");
    let near_miss = Scratch::new("order-near-miss");
    for name in names {
        unknown.write(
            &format!("{name}.py"),
            &format!("# !TPX999\n{}", block(name)),
        );
        near_miss.write(
            &format!("{name}.py"),
            &format!("# !nonsense TPX001\n{}", block(name)),
        );
    }

    let unknown_output = unknown.check(&[]);
    let near_miss_output = near_miss.check(&[]);

    for (label, output, needle) in [
        ("unknown code", &unknown_output, "is not a rule code"),
        ("near miss", &near_miss_output, "is not an opt-out marker"),
    ] {
        let lines: Vec<&str> = stderr_of(output)
            .lines()
            .filter(|line| line.contains(needle))
            .collect();
        assert_eq!(
            lines.len(),
            names.len(),
            "{label}: the fixture did not produce one diagnostic per file, so ordering is \
             untestable: {:?}",
            stderr_of(output)
        );
        let mut sorted = lines.clone();
        sorted.sort_unstable();
        assert_eq!(
            lines, sorted,
            "{label}: the diagnostics are in walk order, so the run is only reproducible on a \
             filesystem that happens to enumerate in this order"
        );
    }
}

// The version is read off disk, not from `env!("CARGO_PKG_VERSION")`, which is the same self-report
// the CLI uses. The date is compared to `git log -1 --format=%cs`, so a literal or a stale build
// fails.
#[test]
fn the_version_is_the_one_in_cargo_toml_and_carries_a_build_date() {
    let manifest = std::fs::read_to_string(repository_root().join("Cargo.toml"))
        .expect("the manifest is next to the tests");
    let declared = manifest
        .lines()
        .take_while(|line| !line.starts_with("[lib]"))
        .find_map(|line| line.strip_prefix("version = \""))
        .and_then(|rest| rest.split('"').next())
        .expect("[package] declares a version");

    let output = tooprolix(&["--version"]);
    let printed = stdout_of(&output);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let date = printed
        .strip_prefix(&format!("tooprolix {declared} ("))
        .and_then(|rest| rest.strip_suffix(")\n"))
        .unwrap_or_else(|| {
            panic!("`--version` is not `tooprolix {declared} (<date>)`: {printed:?}")
        });
    match (
        std::env::var_os("SOURCE_DATE_EPOCH"),
        our_git(&["log", "-1", "--format=%cs"]),
    ) {
        (Some(epoch), _) => assert!(
            date.len() == 10
                && date.split('-').count() == 3
                && date.chars().all(|c| c.is_ascii_digit() || c == '-'),
            "SOURCE_DATE_EPOCH={epoch:?} was set, so the date is that epoch and there is no second \
             artifact to check it against — but it is not even an ISO date: {date:?}"
        ),
        (None, Some(committed)) => assert_eq!(
            date, committed,
            "`--version` does not print the commit date git reports. Either the build script is \
             not reading git, or cargo did not re-run it and the binary is carrying the date of an \
             older commit."
        ),
        (None, None) => assert_eq!(
            date, "unknown",
            "this package has no git history of its own and SOURCE_DATE_EPOCH is unset, so the \
             only honest answer is `unknown` — a date here comes from somewhere that is not this \
             package, which is what Decisions #14 forbids"
        ),
    }
}

// Abort is `SIGABRT`, not a 0/1/2 code, and drops whatever `cli::emit`'s `BufWriter` holds. Not
// `cfg!(panic = "unwind")`: cargo forces unwinding for test harnesses, so that is always true.
// Every `[profile…]` table is scanned, since the key could move.
#[test]
fn no_cargo_profile_aborts_on_panic() {
    let manifest = std::fs::read_to_string(repository_root().join("Cargo.toml"))
        .expect("the manifest is next to the tests");

    // Every `[profile…]` table, each with only its own keys.
    let mut section = String::new();
    let offenders: Vec<String> = manifest
        .lines()
        .map(str::trim)
        .filter_map(|line| {
            if let Some(name) = line
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
            {
                section = name.to_owned();
                return None;
            }
            let value = line.strip_prefix("panic")?.trim_start().strip_prefix('=')?;
            section
                .starts_with("profile")
                .then(|| format!("[{section}] panic ={value}"))
        })
        .collect();

    assert!(
        offenders.is_empty(),
        "a cargo profile sets `panic`, and the only value the 0/1/2 exit contract survives is the \
         default `unwind`: {offenders:?}"
    );
}

/// [`git`], but only when the discovered repository is this package's own: git walks upward, so an
/// sdist inside another checkout would grade the host's date as correct. Both sides are
/// canonicalised (`/tmp` is a symlink on macOS).
fn our_git(arguments: &[&str]) -> Option<String> {
    let canonical = |path: &str| std::fs::canonicalize(path).ok();
    let toplevel = git(&["rev-parse", "--show-toplevel"])?;
    if canonical(&toplevel)? != canonical(&repository_root().display().to_string())? {
        return None;
    }
    git(arguments)
}

/// One `git` invocation from the repository root, or `None` when git cannot answer, as in
/// `build.rs`. Use [`our_git`] for the date: this one answers for an enclosing repository too.
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(repository_root())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

#[test]
fn the_rules_listing_and_the_help_render_the_same_registry() {
    let rules = tooprolix(&["--rules"]);
    let help = tooprolix(&["--help"]);

    assert_eq!(rules.status.code(), Some(0), "{rules:?}");
    assert_eq!(help.status.code(), Some(0), "{help:?}");

    let listed: Vec<&str> = stdout_of(&rules).lines().collect();
    assert_eq!(
        listed.len(),
        3,
        "`--rules` does not list exactly the three shipping rules: {:?}",
        stdout_of(&rules)
    );
    for line in &listed {
        assert!(
            stdout_of(&help).contains(&format!("  {line}\n")),
            "`--help` does not carry the line `--rules` printed, so the two have separate copies \
             of the text: {line:?} not in {:?}",
            stdout_of(&help)
        );
    }
    for code in ["TPX001", "TPX002", "TPX003"] {
        assert!(
            listed.iter().any(|line| line.starts_with(code)),
            "`--rules` does not list {code}: {:?}",
            stdout_of(&rules)
        );
    }
}

#[test]
fn the_rules_listing_agrees_with_every_documented_table() {
    let rules = tooprolix(&["--rules"]);

    // An empty `--rules` output would make the loop below vacuous.
    assert_eq!(rules.status.code(), Some(0), "{rules:?}");
    assert_eq!(
        stdout_of(&rules).lines().count(),
        3,
        "`--rules` printed nothing to compare the tables against: {:?}",
        stdout_of(&rules)
    );
    let catalogue: Vec<(&str, &str, &str)> = stdout_of(&rules)
        .lines()
        .map(|line| {
            let (code, rest) = line.split_at(6);
            let (status, description) = rest
                .trim_start()
                .split_once(char::is_whitespace)
                .expect("every catalogue line is `code status description`");
            (code, status, description.trim_start())
        })
        .collect();

    // Whole-set equality. GFM allows three leading spaces and no leading pipe; the code cell and
    // two separators keep arbitrary prose out.
    for (document, with_status) in [
        ("README.md", false),
        ("docs/rules-and-configuration.md", true),
    ] {
        let expected: Vec<String> = catalogue
            .iter()
            .map(|(code, status, description)| {
                if with_status {
                    format!("| `{code}` | {description} | {status} |")
                } else {
                    format!("| `{code}` | {description} |")
                }
            })
            .collect();
        let text = std::fs::read_to_string(repository_root().join(document))
            .unwrap_or_else(|error| panic!("{document} is readable: {error}"));
        let rows: Vec<String> = text
            .lines()
            .map(|line| line.trim_end().to_owned())
            .filter(|line| {
                let row = line
                    .strip_prefix("   ")
                    .or_else(|| line.strip_prefix("  "))
                    .or_else(|| line.strip_prefix(' '))
                    .unwrap_or(line);
                row.strip_prefix('|')
                    .unwrap_or(row)
                    .trim_start()
                    .starts_with("`TPX")
                    && row.matches('|').count() >= 2
            })
            .collect();
        assert_eq!(
            rows, expected,
            "the rule rows in {document} are not the ones `--rules` printed"
        );
    }
}

#[test]
fn the_discovery_surface_names_every_flag_and_an_unknown_command_points_at_it() {
    let help = tooprolix(&["--help"]);
    let unknown = tooprolix(&["badcommand"]);
    let short = tooprolix(&["-V"]);

    assert_eq!(help.status.code(), Some(0), "{help:?}");
    for flag in ["--help", "--version", "--rules", "--format"] {
        assert!(
            stdout_of(&help).contains(flag),
            "`--help` does not document {flag}: {:?}",
            stdout_of(&help)
        );
    }

    assert_eq!(unknown.status.code(), Some(2), "{unknown:?}");
    assert!(
        stderr_of(&unknown).contains("unknown subcommand `badcommand`")
            && stderr_of(&unknown).contains("Run `tooprolix --help`"),
        "an unknown command no longer points at the help: {:?}",
        stderr_of(&unknown)
    );

    // As in ruff: `-V` and `--version` both work.
    assert_eq!(short.status.code(), Some(0), "{short:?}");
    assert_eq!(stdout_of(&short), stdout_of(&tooprolix(&["--version"])));
}

// `--help` keeps ignoring what follows it: shipped behaviour.
#[test]
fn two_reporting_flags_at_once_are_refused_rather_than_ranked() {
    for arguments in [
        vec!["--version", "--rules"],
        vec!["--rules", "--version"],
        vec!["--version", "check", "."],
        vec!["--rules", "src"],
    ] {
        let output = tooprolix(&arguments);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{arguments:?} was not refused: {output:?}"
        );
        assert!(
            stderr_of(&output).contains("takes no other arguments"),
            "{arguments:?} was refused without saying why: {:?}",
            stderr_of(&output)
        );
    }
}

#[test]
fn a_closed_stderr_pipe_preserves_exit_codes_and_json() {
    let check = |target: &str| {
        let (reader, writer) = std::io::pipe().expect("stderr pipe is creatable");
        drop(reader);
        Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .args(["check", target, "--format", "json"])
            .current_dir(repository_root())
            .stderr(writer)
            .output()
            .expect("the binary cargo just built is executable")
    };

    let missing = check("tests/fixtures/does-not-exist");
    assert_eq!(missing.status.code(), Some(2), "{missing:?}");
    assert!(missing.stdout.is_empty());

    let broken = "tests/fixtures/broken/syntax_error.py";
    let normal = tooprolix(&["check", broken, "--format", "json"]);
    let partial = check(broken);
    assert_eq!(partial.status.code(), Some(1), "{partial:?}");
    assert_eq!(document_of(&partial)["complete"], false);
    assert_eq!(stdout_of(&partial), stdout_of(&normal));
}

/// The write end of a pipe whose read end is already closed. Closing it after the child started let
/// a fast child finish first and exit 1.
fn pipe_without_a_reader() -> std::io::PipeWriter {
    let (_, writer) = std::io::pipe().expect("a pipe is creatable");
    writer
}

// The reader closes before the child writes, so there is no race. Both formats: JSON is one
// `write_all`, text is a loop.
#[test]
fn a_consumer_that_stops_reading_is_not_an_error() {
    // Enough findings that the writer is still writing when the reader is gone.
    let scratch = Scratch::new("broken-pipe");
    for name in ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"] {
        scratch.write(
            &format!("{name}.py"),
            &long_comment(&format!("{name} budget")),
        );
    }

    for format in [&[][..], &["--format", "json"][..]] {
        let mut arguments = vec!["check", "."];
        arguments.extend_from_slice(format);
        let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .args(&arguments)
            .current_dir(&scratch.root)
            .stdout(pipe_without_a_reader())
            .output()
            .expect("the binary cargo just built is executable");
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

        assert_eq!(
            output.status.code(),
            Some(0),
            "{arguments:?}: a closed pipe must be exit 0, got {:?} with stderr {stderr:?}",
            output.status.code()
        );
        assert!(
            !stderr.contains("panicked") && !stderr.contains("Broken pipe"),
            "{arguments:?}: the panic reached the user: {stderr:?}"
        );
    }

    for path in [
        "tests/fixtures/broken/syntax_error.py",
        "tests/fixtures/broken",
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .args(["check", path])
            .current_dir(repository_root())
            .stdout(pipe_without_a_reader())
            .output()
            .expect("the binary cargo just built is executable");
        let stderr = String::from_utf8_lossy(&output.stderr);

        assert_eq!(output.status.code(), Some(0), "{path}: {output:?}");
        assert!(
            stderr.contains("syntax_error.py") && stderr.contains("could not parse Python source"),
            "{path}: a closed stdout swallowed the skip detail: {stderr:?}"
        );
    }
}

// A reader that does read still gets exit 1: the clean stop keys on `ErrorKind::BrokenPipe` alone.
#[test]
fn a_readable_pipe_still_reports_findings() {
    let scratch = Scratch::new("broken-pipe-readable");
    for name in ["alpha", "bravo", "charlie"] {
        scratch.write(
            &format!("{name}.py"),
            &long_comment(&format!("{name} budget")),
        );
    }

    let output = scratch.check(&[]);

    assert_eq!(
        output.status.code(),
        Some(1),
        "a fully read run with findings is exit 1: {:?}",
        stderr_of(&output)
    );
    assert!(
        stdout_of(&output).contains("TPX001"),
        "the findings themselves went missing: {:?}",
        stdout_of(&output)
    );
}

// A write failure other than a closed pipe is exit 2 with the reason on stderr. A read-only fd as
// stdout makes every write fail with `EBADF`; `std::io::stdout()` would swallow it (see `emit`).
#[cfg(unix)]
#[test]
fn a_write_failure_that_is_not_a_closed_pipe_is_reported() {
    let scratch = Scratch::new("readonly-stdout");
    scratch.write("fat.py", &long_comment("retry budget"));
    let sink = scratch.write("sink.txt", "");

    // `check` (findings on stdout) and the three discovery commands all go through `emit`.
    for arguments in [
        vec!["check", "."],
        vec!["check", ".", "--format", "json"],
        vec!["--version"],
        vec!["--rules"],
    ] {
        let readonly = std::fs::File::open(&sink).expect("the sink is openable for reading");
        let output = Command::new(env!("CARGO_BIN_EXE_tooprolix"))
            .args(&arguments)
            .current_dir(&scratch.root)
            .stdout(std::process::Stdio::from(readonly))
            .stderr(std::process::Stdio::piped())
            .output()
            .expect("the binary cargo just built is executable");
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

        assert_eq!(
            output.status.code(),
            Some(2),
            "{arguments:?}: an unwritable stdout must be exit 2, got {:?} with stderr {stderr:?}",
            output.status.code()
        );
        assert!(
            stderr.contains("could not write to stdout"),
            "{arguments:?}: the failure was not named on stderr: {stderr:?}"
        );
    }
}

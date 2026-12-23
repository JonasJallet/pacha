use super::look_alikes::texts;
use super::reader::{event_of, hook};
use serde_json::{Value, json};

const RAW: &str = "cd /tmp/x\u{a0}; rm -rf ./*\ngit commit -m \"L’outil\"";
const RUN: &str = "cd /tmp/x‹U+00A0›; rm -rf ./*\ngit commit -m \"L‹’›outil\"";

fn written(path: &str, content: &str) -> String {
    let shown = texts("Write", &json!({"file_path": path, "content": content}));
    let (_, content) = shown.split_once('\n').unwrap_or_default();
    content.to_owned()
}

#[test]
fn a_script_that_is_written_is_shown_as_a_text_to_run() {
    for path in [
        "/x/install.sh",
        "/x/install.bash",
        "/x/install.zsh",
        "/x/install.fish",
        "/x/install.ksh",
        "/x/install.ps1",
        "/x/install.psm1",
        "/x/install.bat",
        "/x/install.cmd",
        "/x/INSTALL.SH",
        r"C:\x\Install.Ps1",
        "/x/install.sh ",
        "/x/install.bat.",
        "/x/install.ps1::$DATA",
        "install.sh",
        "/x/Makefile",
        "/x/makefile",
        "/x/Dockerfile",
        "/x/.bashrc",
        "/x/.bash_profile",
        "/x/.profile",
        "/x/.zshrc",
        "/x/.zprofile",
        "/x/.envrc",
        "/x/.git/hooks/pre-commit",
        "/x/shop.git/hooks/pre-commit",
        "/x/.git/modules/lib/hooks/pre-commit",
        r"C:\x\.git\hooks\pre-commit",
        ".git/hooks/pre-commit",
        "/x/.bashrc/",
        "/x/.bashrc/.",
        "/x/.bashrc//./",
        "/x/.bashrc/a/..",
        "/x/a/b/../../.bashrc/c/d/../..",
        "../../.zshrc",
        "/../.zshrc",
        r"C:\x\install.ps1\.",
        r"C:\x\install.ps1\a\..",
        "/x/.git/./hooks//pre-commit",
        "/x/.git/a/../hooks/pre-commit",
        r"/x/.git/hooks/a\..\..\..\b/../pre-commit",
        r"/x/.bashrc/a\b/..",
    ] {
        assert_eq!(written(path, RAW), RUN, "{path}");
    }
    let content = format!("#!/bin/sh\n{RAW}");
    assert_eq!(written("/x/run", &content), format!("#!/bin/sh\n{RUN}"));
}

#[test]
fn another_file_is_shown_as_a_text_to_read() {
    for path in [
        "/x/README.md",
        "/x/install.sh.md",
        "/x/sh",
        "/x/a.sh/b.txt",
        "/x/src/hooks/state.ts",
        "/x/.bashrc/..",
        "/x/.git/hooks/../description",
        "/x/install.sh/../a.txt",
        "/",
        "/x/hooks/.git",
        "/x/Makefile.txt",
        "/x/profile",
    ] {
        assert_eq!(written(path, RAW), RAW, "{path}");
    }
    let content = format!("\n#!/bin/sh\n{RAW}");
    assert_eq!(written("/x/run", &content), content);
}

#[test]
fn the_halves_of_a_script_are_shown_as_a_text_to_run() {
    let halves = |path: &str, old: &str| {
        let edit = json!({"file_path": path, "old_string": old, "new_string": "l’a\na\tb"});
        texts("Edit", &edit)
            .split_once('\n')
            .unwrap_or_default()
            .1
            .to_owned()
    };
    assert_eq!(halves("/x/a.sh", "a –"), "- a ‹–›\n+ l‹’›a\n+ a  b");
    assert_eq!(halves("/x/a.md", "a –"), "- a –\n+ l’a\n+ a  b");
    assert_eq!(
        halves("/x/a", "#!/bin/sh –"),
        "- #!/bin/sh ‹–›\n+ l‹’›a\n+ a  b"
    );
    let edits = json!({"file_path": "/x/a", "edits": [
        {"old_string": "–", "new_string": "a"},
        {"old_string": "b", "new_string": "#!/bin/sh"},
    ]});
    assert_eq!(
        texts("MultiEdit", &edits),
        "/x/a\n- ‹–›\n+ a\n- b\n+ #!/bin/sh"
    );
}

#[test]
fn the_source_of_a_cell_is_shown_as_a_text_to_run_unless_it_is_prose() {
    let source = |kind: Value| {
        let cell = json!({"notebook_path": "/a", "cell_type": kind, "new_source": "l’a\nb –"});
        let shown = texts("NotebookEdit", &cell);
        shown.lines().skip(1).take(2).collect::<Vec<_>>().join("\n")
    };
    for kind in [
        json!("code"),
        json!(null),
        json!("Markdown"),
        json!(["markdown"]),
    ] {
        assert_eq!(source(kind), "new_source: l‹’›a\n  b ‹–›");
    }
    assert_eq!(source(json!("markdown")), "new_source: l’a\n  b –");
}

#[test]
fn what_another_tool_runs_or_opens_is_shown_exactly() {
    let shown = |name: &str, value: Value| texts("mcp__x__y", &json!({name: value}));
    for name in [
        "command",
        "cmd",
        "script",
        "code",
        "args",
        "keys",
        "commands",
        "shell",
        "stdin",
        "url",
        "uri",
        "path",
        "paths",
        "file_path",
        "notebook_path",
        "CMD",
    ] {
        assert_eq!(shown(name, json!("a –\nb")), format!("{name}: a ‹–›\n  b"));
    }
    assert_eq!(shown("note", json!("l’a")), "note: l‹’›a");
    assert_eq!(shown("note", json!("l’a\nb")), "note: l’a\n  b");
    assert_eq!(
        shown("note", json!({"a": [{"b": "l’a"}], "c": "–\nd"})),
        r#"note: {"a":[{"b":"l‹’›a"}],"c":"‹–›\nd"}"#
    );
    assert_eq!(shown("cmd", json!(["ls", "–"])), r#"cmd: ["ls","‹–›"]"#);
    for tool in ["mcp__x__y", "Bash", "Edit"] {
        assert_eq!(
            texts(tool, &json!("a –\nb")),
            "tool_input: a ‹–›\n  b",
            "{tool}"
        );
    }
}

#[test]
fn a_tab_is_written_out_in_a_text_to_run_that_takes_tabs_off() {
    for (text, shown) in [
        (
            "cat <<-FIN\n\ta\n\tFIN\nsh x.sh",
            "cat <<-FIN\n‹U+0009›a\n‹U+0009›FIN\nsh x.sh",
        ),
        ("cat <<\\\n-FIN\n\tFIN", "cat <<\\\n-FIN\n‹U+0009›FIN"),
        ("cat <\\\n<-FIN\n\tFIN", "cat <\\\n<-FIN\n‹U+0009›FIN"),
        ("cat <<FIN\n\tFIN", "cat <<FIN\n  FIN"),
        ("cat << -FIN\n\tFIN", "cat << -FIN\n  FIN"),
    ] {
        assert_eq!(texts("Bash", &json!({"command": text})), shown);
        assert_eq!(written("/x/a.sh", text), shown);
    }
    assert_eq!(written("/x/a.md", "a <<-B\n\tB"), "a <<-B\n  B");
    let edits = json!({"file_path": "/x/a.sh", "edits": [
        {"old_string": "a", "new_string": "cat <<-FIN"},
        {"old_string": "b", "new_string": "\tFIN"},
    ]});
    assert_eq!(
        texts("MultiEdit", &edits),
        "/x/a.sh\n- a\n+ cat <<-FIN\n- b\n+ ‹U+0009›FIN"
    );
}

#[test]
fn a_text_to_read_of_a_known_tool_stays_as_it_is() {
    for (tool, input, last) in [
        (
            "Bash",
            json!({"command": "ls", "description": "L’outil"}),
            "description: L’outil",
        ),
        (
            "WebFetch",
            json!({"url": "https://a.fr", "prompt": "L’outil"}),
            "prompt: L’outil",
        ),
        ("WebSearch", json!({"query": "l’outil"}), "query: l’outil"),
        ("Grep", json!({"pattern": "l’outil"}), "pattern: l’outil"),
    ] {
        assert_eq!(texts(tool, &input).lines().last(), Some(last));
    }
}

#[test]
fn a_tab_is_written_out_in_a_path_an_address_and_a_name() {
    let path = "/x/x.sh\t--dry-run";
    let shown = "/x/x.sh‹U+0009›--dry-run";
    let first = |tool: &str, input: Value| texts(tool, &input).lines().next().map(str::to_owned);
    for tool in ["Write", "Edit"] {
        let input = json!({"file_path": path, "content": "a", "old_string": "a"});
        assert_eq!(first(tool, input).as_deref(), Some(shown), "{tool}");
    }
    for name in ["file_path", "path", "paths", "notebook_path", "url", "uri"] {
        let field = first("mcp__x__y", json!({name: path}));
        assert_eq!(field, Some(format!("{name}: {shown}")));
    }
    assert_eq!(
        first("mcp__x__y", json!({"to": path})),
        Some(format!("to: {shown}"))
    );
    assert_eq!(
        first("mcp__x__y", json!({"a\tb": 1})).as_deref(),
        Some("a‹U+0009›b: 1")
    );
    assert_eq!(
        first("mcp__x__y", json!({"cmd": "a\tb"})).as_deref(),
        Some("cmd: a  b")
    );
    assert_eq!(
        first("Bash", json!({"command": "a\tb"})).as_deref(),
        Some("a  b")
    );
}

#[test]
fn the_detail_of_a_tool_is_judged_before_it_is_cut() {
    let detail = |input: Value| event_of(&hook(json!({"tool_input": input}))).tool_detail;
    let folder = "‹U+0441›‹U+043E›‹U+0440›‹U+0443›";
    for name in ["file_path", "path", "notebook_path"] {
        assert_eq!(
            detail(json!({name: "/home/x/\u{441}\u{43e}\u{440}\u{443}"})),
            folder
        );
    }
    assert_eq!(detail(json!({"path": "/x/a\tb"})), "a‹U+0009›b");
    assert_eq!(
        detail(json!({"url": "https://a.fr/a\tb"})),
        "https://a.fr/a‹U+0009›b"
    );
    assert_eq!(detail(json!({"command": "a\tb"})), "a b");
}

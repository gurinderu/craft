use super::specs_of;

fn imports(file: &str, lines: &[&str]) -> Vec<String> {
    specs_of(file, &lines.join("\n")).unwrap()
}

#[test]
fn the_imports_read_are_static_re_exported_and_literal_dynamic_ones() {
    let got = imports(
        "p/a.ts",
        &[
            "import { a } from './a.ts'",
            "import type { T } from './types.js'",
            "export { b } from '../b.mjs'",
            "import fs from 'node:fs'",
            "const c = await import('../../../integrations/shared/c.mjs')",
            "/** @type {import('./d.mjs').D} */",
            "let e",
        ],
    );
    assert_eq!(
        got,
        [
            "./a.ts",
            "../b.mjs",
            "node:fs",
            "../../../integrations/shared/c.mjs",
            "./d.mjs"
        ]
    );
}

#[test]
fn a_type_only_statement_is_left_out_and_a_multi_line_clause_is_read() {
    let got = imports(
        "p/a.ts",
        &[
            "export type Shape = { kind: string }",
            "import { a } from './a.ts'",
            "export type { T } from './t.js'",
            "import {",
            "  b,",
            "  c as d,",
            "} from './b.ts'",
            "import * as ns from './ns.mjs'",
            "import { type V, w } from './v.ts'",
            "export * from './s.mjs'",
            "import './side.mjs'",
        ],
    );
    assert_eq!(
        got,
        [
            "./a.ts",
            "./b.ts",
            "./ns.mjs",
            "./v.ts",
            "./s.mjs",
            "./side.mjs"
        ]
    );
}

/// A type-position `import()` loads nothing, but a checker resolves it, so the module must ship as a `JSDoc` one's does.
#[test]
fn a_type_position_import_is_read_in_typescript() {
    let got = imports(
        "p/a.ts",
        &[
            "type X = import('./y.js').Z",
            "let q: typeof import('./q.mjs')",
        ],
    );
    assert_eq!(got, ["./y.js", "./q.mjs"]);
}

#[test]
fn an_import_in_a_string_is_not_read_and_a_plain_template_specifier_is_read_by_its_value() {
    let got = imports(
        "p/a.mjs",
        &[
            "const s = \"import('./in-a-string.mjs')\"",
            "const t = `import x from './in-a-template.mjs'`",
            "await import(`./template.mjs`)",
            "// a line comment names import('./named.mjs')",
        ],
    );
    assert_eq!(got, ["./template.mjs", "./named.mjs"]);
}

#[test]
fn a_dynamic_import_the_scan_cannot_read_is_refused_not_skipped() {
    for (text, written) in [
        ("await import(name)\n", "name"),
        ("await import(name, { with: { type: 'json' } })\n", "name"),
        ("await import(`./${name}.mjs`)\n", "`./${name}.mjs`"),
        ("await import('./a' + '.mjs')\n", "'./a' + '.mjs'"),
        ("await import(`./a\\x2emjs`)\n", "`./a\\x2emjs`"),
    ] {
        let err = specs_of("p/a.mjs", text).unwrap_err();
        assert_eq!(
            err,
            format!(
                "p/a.mjs: import({written}) names no module the scan can read; write it as a plain string"
            ),
            "{text}"
        );
    }
}

#[test]
fn the_dynamic_ones_come_after_the_static_ones_in_text_order() {
    let got = imports(
        "p/a.mjs",
        &[
            "await import('./one.mjs')",
            "/* import('./two.mjs') */",
            "import x from './three.mjs'",
        ],
    );
    assert_eq!(got, ["./three.mjs", "./one.mjs", "./two.mjs"]);
}

#[test]
fn nested_imports_and_later_siblings_are_read_in_order() {
    let got = imports(
        "p/a.ts",
        &[
            "import './setup.js'",
            "async function load(ready: boolean) {",
            "  if (ready) {",
            "    await Promise.all([import('./left.js'), import('./right.js')])",
            "  }",
            "  await import('./finish.js')",
            "}",
            "export * from './api.js'",
        ],
    );
    assert_eq!(
        got,
        [
            "./setup.js",
            "./api.js",
            "./left.js",
            "./right.js",
            "./finish.js"
        ]
    );
}

#[test]
fn javascript_is_read_with_its_own_grammar_and_typescript_with_its() {
    // A type annotation is a syntax error in JavaScript: refused, never read past.
    let err = specs_of("p/a.mjs", "let a: number = 1\nimport x from './x.mjs'\n").unwrap_err();
    assert!(
        err.contains("p/a.mjs: its syntax tree has an error"),
        "{err}"
    );
    assert_eq!(
        specs_of("p/a.ts", "let a: number = 1\nimport x from './x.mjs'\n").unwrap(),
        ["./x.mjs"]
    );
    assert_eq!(
        specs_of("p/a.d.ts", "export * from './x.js'\n").unwrap(),
        ["./x.js"]
    );
}

#[test]
fn a_dynamic_import_with_options_or_a_comment_among_its_arguments_is_read() {
    let got = imports(
        "p/a.mjs",
        &[
            "await import('./json.mjs', { with: { type: 'json' } })",
            "await import('./opts.mjs', opts)",
            "await import(/* why */ './commented.mjs')",
        ],
    );
    assert_eq!(got, ["./json.mjs", "./opts.mjs", "./commented.mjs"]);
}

#[test]
fn an_escaped_specifier_is_refused_wherever_it_is_written() {
    for (file, text, spec) in [
        ("p/a.mjs", "import x from './a\\x2emjs'\n", "'./a\\x2emjs'"),
        (
            "p/a.mjs",
            "export * from './e\\u002emjs'\n",
            "'./e\\u002emjs'",
        ),
        (
            "p/a.mjs",
            "await import('./b\\u{2e}mjs')\n",
            "'./b\\u{2e}mjs'",
        ),
        (
            "p/a.mjs",
            "/** @type {import('./c\\x2ejs').T} */\nlet c\n",
            "./c\\x2ejs",
        ),
    ] {
        let err = specs_of(file, text).unwrap_err();
        assert_eq!(
            err,
            format!(
                "{file}: the module specifier {spec} is written with an escape; write it plainly"
            ),
            "{text}"
        );
    }
}

#[test]
fn only_a_comment_a_type_position_or_a_declaration_files_import_is_type_only() {
    let kinds = |file: &str, lines: &[&str]| -> Vec<(String, bool)> {
        super::imports_of(file, &lines.join("\n"))
            .unwrap()
            .into_iter()
            .map(|i| (i.spec, i.value))
            .collect()
    };
    let got = kinds(
        "p/a.ts",
        &[
            "import { a } from './a.js'",
            "export * from './b.js'",
            "const c = await import('./c.js')",
            "type X = import('./x.js').Z",
            "let q: typeof import('./q.js')",
            "const m: Map<string, import('./g.js').G> = new Map()",
            "/** @type {import('./d.js').D} */",
            "let d",
        ],
    );
    let own = |s: &str, v: bool| (s.to_owned(), v);
    assert_eq!(
        got,
        [
            own("./a.js", true),
            own("./b.js", true),
            own("./c.js", true),
            own("./x.js", false),
            own("./q.js", false),
            own("./g.js", false),
            own("./d.js", false),
        ]
    );
    assert_eq!(
        kinds("p/a.d.ts", &["export * from './x.js'", "import './y.js'"]),
        [own("./x.js", false), own("./y.js", false)]
    );
}

#[test]
fn a_comments_import_is_placed_by_where_it_stands_in_the_text() {
    let got = imports(
        "p/a.mjs",
        &[
            "let a = 1;",
            "/* see below: import('./c.mjs') */",
            "await import('./d.mjs')",
        ],
    );
    assert_eq!(got, ["./c.mjs", "./d.mjs"]);
}

/// TypeScript's import-equals and a literal `require()` load their modules as an `import` does; a `require` that is a
/// member, or a call to any other function, names none.
#[test]
fn an_import_equals_and_a_literal_require_are_loads() {
    let kinds = |file: &str, text: &str| -> Vec<(String, bool)> {
        super::imports_of(file, text)
            .unwrap()
            .into_iter()
            .map(|i| (i.spec, i.value))
            .collect()
    };
    assert_eq!(
        kinds(
            "p/a.ts",
            "import eq = require('./eq.cjs')\nimport type teq = require('./teq.cjs')\nconst r = require('./r.cjs')\nthis.require('./member.cjs')\nother('./not.cjs')\n",
        ),
        [("./eq.cjs".to_owned(), true), ("./r.cjs".to_owned(), true)]
    );
    assert_eq!(
        kinds("p/a.cjs", "const t = require(`./tpl.cjs`)\nrequire()\n"),
        [("./tpl.cjs".to_owned(), true)]
    );
}

#[test]
fn a_require_the_scan_cannot_read_is_refused_not_skipped() {
    for (text, written) in [
        ("require(name)\n", "name"),
        ("require(`./${name}.cjs`)\n", "`./${name}.cjs`"),
        ("require('./a' + '.cjs')\n", "'./a' + '.cjs'"),
    ] {
        assert_eq!(
            specs_of("p/a.cjs", text).unwrap_err(),
            format!(
                "p/a.cjs: require({written}) names no module the scan can read; write it as a plain string"
            ),
            "{text}"
        );
    }
}

/// A type an `as` or `satisfies` names, an interface, an `implements` clause and a type parameter's bound are type
/// positions; the expression an `as` casts is a value.
#[test]
fn a_cast_an_interface_and_a_type_parameter_are_type_positions() {
    let got: Vec<(String, bool)> = super::imports_of(
        "p/a.ts",
        &[
            "const cast = (import('./left.js') as import('./as.js').A)",
            "const ok = import('./sat-left.js') satisfies import('./sat.js').S",
            "interface I { a: import('./iface.js').T }",
            "class C implements import('./impl.js').I {}",
            "function h<T extends import('./param.js').P>(t: T) { return t }",
        ]
        .join("\n"),
    )
    .unwrap()
    .into_iter()
    .map(|i| (i.spec, i.value))
    .collect();
    let own = |s: &str, v: bool| (s.to_owned(), v);
    assert_eq!(
        got,
        [
            own("./left.js", true),
            own("./as.js", false),
            own("./sat-left.js", true),
            own("./sat.js", false),
            own("./iface.js", false),
            own("./impl.js", false),
            own("./param.js", false),
        ]
    );
}

#[test]
fn tsx_is_read_with_its_own_grammar() {
    assert_eq!(
        specs_of(
            "p/a.tsx",
            "import x from './x.ts'\nconst e = <div>{x}</div>\n"
        )
        .unwrap(),
        ["./x.ts"]
    );
    let err = specs_of(
        "p/a.ts",
        "import x from './x.ts'\nconst e = <div>{x}</div>\n",
    )
    .unwrap_err();
    assert!(
        err.contains("p/a.ts: its syntax tree has an error"),
        "{err}"
    );
}

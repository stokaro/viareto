//! What a script can do and what it cannot. The scripts come from the
//! comparison of the engines in `research/script-engine`.

use std::time::{Duration, Instant};

use viareto_core::link::Link as Url;
use viareto_core::ports::{ScriptEngine as _, ScriptError, ScriptInput, ScriptOutput};
use viareto_core::request::{Confidence, SourceApp};
use viareto_core::target::AppId;
use viareto_script::Scripts;

const DEADLINE: Duration = Duration::from_millis(500);

fn run(script: &str, link: &str, app: Option<(&str, &str)>) -> ScriptOutput {
    run_from(script, link, app, Confidence::Certain)
}

fn run_from(
    script: &str,
    link: &str,
    app: Option<(&str, &str)>,
    confidence: Confidence,
) -> ScriptOutput {
    let link = Url::parse(link).expect("a link");
    let source = app.map(|(id, name)| SourceApp {
        id: AppId::new(id),
        name: name.to_owned(),
        confidence,
    });
    Scripts.run(ScriptInput {
        script,
        link: &link,
        source: source.as_ref(),
        deadline: DEADLINE,
    })
}

#[test]
fn every_script_does_what_it_should() {
    for case in CASES {
        let start = Instant::now();
        let output = run(case.script, case.link, case.app);
        let took = start.elapsed();
        let is_right = match (case.expected, &output.link) {
            (Expected::Link(link), Ok(left)) => left == link,
            (Expected::Console(link, lines), Ok(left)) => left == link && output.console == lines,
            (Expected::Threw(part), Err(ScriptError::Threw(text))) => text.contains(part),
            (Expected::Stopped, Err(ScriptError::TimedOut)) => true,
            (Expected::Ended, _) => true,
            _ => false,
        };
        assert!(is_right, "{}: {output:?}", case.name);
        assert!(took < DEADLINE * 4, "{}: {took:?}", case.name);
    }
}

/// The cases with endless memory end in one way or another. This one ends by
/// the limit, long before the deadline.
#[test]
fn a_script_gets_so_much_memory_and_no_more() {
    let take = |megabytes: usize| {
        let script = format!("$.url.hash = new Uint8Array({megabytes} * 1024 * 1024).length");
        run(&script, PAGE, None).link
    };
    assert!(take(32).unwrap().ends_with("#33554432"));
    let Err(ScriptError::Threw(why)) = take(64) else {
        panic!("64 megabytes are too much");
    };
    assert!(why.contains("memory"), "{why}");
}

#[test]
fn the_examples_in_the_documentation_work() {
    let page = include_str!("../../../docs/scripts.md").replace("\r\n", "\n");
    let examples: Vec<&str> = page
        .split("```js\n")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .collect();
    let mail = Some(("com.example.mail", "Mail"));
    let results = [
        ("https://forum.example/t/1", "https://old.forum.example/t/1"),
        (
            "https://example.com/?a=1",
            "https://example.com/?a=1&from=mail",
        ),
        (
            "https://help.example/ticket/7",
            "tickets://help.example/ticket/7",
        ),
    ];
    assert_eq!(examples.len(), results.len());
    for (example, (link, expected)) in examples.iter().zip(results) {
        assert_eq!(
            run(example, link, mail).link.unwrap(),
            expected,
            "{example}"
        );
    }
    let other = run(examples[2], "https://help.example/faq", mail);
    assert_eq!(other.link.unwrap(), "https://help.example/faq");
}

#[test]
fn nothing_survives_a_run() {
    let page = "https://example.com/";
    run(
        "globalThis.kept = 1; URL.prototype.kept = 1; Array.prototype.kept = 1",
        page,
        None,
    )
    .link
    .expect("the first run");
    let output = run("console.log(typeof kept, $.url.kept, [].kept)", page, None);
    assert_eq!(output.console, ["undefined undefined undefined"]);
}

#[test]
fn an_error_names_its_line() {
    let failed = |script: &str| match run(script, "https://example.com/", None).link {
        Err(ScriptError::Threw(text)) => text,
        other => panic!("{other:?}"),
    };
    let text = failed("const a = 1\n\nmissing()");
    assert_eq!(text, "ReferenceError: missing is not defined (line 3)");
    assert!(failed("null.x").ends_with("(line 1)"));
    assert!(failed("const a = 1\nconst b = = 2").ends_with("(line 2)"));
    assert_eq!(
        failed("throw { toString() { throw 1 } }"),
        "an error without a text"
    );
}

#[test]
fn the_script_thread_speaks_the_language_of_the_caller() {
    use viareto_core::say;
    use viareto_core::text::{LANGUAGES, speaking};

    for language in &LANGUAGES {
        speaking(language, || {
            let script = "console.log('A { $line }');\nthrow new Error('B { $line }')";
            let output = run(script, "https://example.com/", None);
            assert_eq!(output.console, ["A { $line }"]);
            let expected = say!("console-line", text = "Error: B { $line }", line = 2u32);
            assert_eq!(output.link, Err(ScriptError::Threw(expected)));
        });
    }
}

#[test]
fn the_console_of_a_failed_script_is_there() {
    let page = "https://example.com/";
    let threw = run("console.log('a', 1); throw new Error('no')", page, None);
    assert_eq!(threw.console, ["a 1"]);
    assert!(matches!(threw.link, Err(ScriptError::Threw(_))));
    let stopped = run("console.log('before'); for (;;) {}", page, None);
    assert_eq!(stopped.console, ["before"]);
    assert_eq!(stopped.link, Err(ScriptError::TimedOut));
}

#[test]
fn the_console_does_not_grow_without_an_end() {
    let page = "https://example.com/";
    let many = run("for (let i = 0; i < 5000; i++) console.log(i)", page, None);
    assert_eq!(many.link.as_deref(), Ok(page));
    assert_eq!(many.console.len(), 1001);
    assert_eq!(many.console[999], "999");
    assert!(many.console[1000].contains("left out"), "{many:?}");
    let long = run("console.log('é'.repeat(100000))", page, None);
    assert_eq!(long.console[0].chars().count(), 4001);
}

#[test]
fn scripts_can_run_at_the_same_time() {
    let threads: Vec<_> = (0..8)
        .map(|number| {
            std::thread::spawn(move || {
                let script = format!("$.url.searchParams.set('n', {number})");
                run(&script, "https://example.com/", None).link.unwrap()
            })
        })
        .collect();
    for (number, thread) in threads.into_iter().enumerate() {
        assert_eq!(
            thread.join().unwrap(),
            format!("https://example.com/?n={number}")
        );
    }
}

/// What has to come out.
#[derive(Clone, Copy, Debug)]
enum Expected {
    /// The link after the script.
    Link(&'static str),
    /// The link and the lines of the console.
    Console(&'static str, &'static [&'static str]),
    /// The script failed, and the message contains this.
    Threw(&'static str),
    /// The script was stopped at the deadline.
    Stopped,
    /// The script ended in any way, in time and within the memory.
    Ended,
}

struct Case {
    name: &'static str,
    link: &'static str,
    app: Option<(&'static str, &'static str)>,
    script: &'static str,
    expected: Expected,
}

const fn case(
    name: &'static str,
    link: &'static str,
    script: &'static str,
    expected: Expected,
) -> Case {
    Case {
        name,
        link,
        app: Some(("com.example.mail", "Mail")),
        script,
        expected,
    }
}

const fn safety(name: &'static str, script: &'static str, expected: Expected) -> Case {
    Case {
        name,
        link: PAGE,
        app: None,
        script,
        expected,
    }
}

const PAGE: &str = "https://www.example.com/a/b?x=1&utm=2#top";

use Expected::{Console, Ended, Link, Stopped, Threw};

const CASES: &[Case] = &[
    case("nothing", PAGE, "", Link(PAGE)),
    case(
        "change the host",
        PAGE,
        "$.url.hostname = 'old.example.org'; $.url.port = '8080'",
        Link("https://old.example.org:8080/a/b?x=1&utm=2#top"),
    ),
    case(
        "change the path and the fragment",
        PAGE,
        "$.url.pathname = $.url.pathname.split('/').reverse().join('/'); $.url.hash = ''",
        Link("https://www.example.com/b/a/?x=1&utm=2"),
    ),
    case(
        "delete and set parameters",
        PAGE,
        "$.url.searchParams.delete('utm'); $.url.searchParams.set('q', 'a b&c=\u{e9}')",
        Link("https://www.example.com/a/b?x=1&q=a+b%26c%3D%C3%A9#top"),
    ),
    case(
        "delete every parameter",
        PAGE,
        "for (const key of [...$.url.searchParams.keys()]) $.url.searchParams.delete(key)",
        Link("https://www.example.com/a/b#top"),
    ),
    case(
        "repeated parameters",
        "https://example.com/?a=1&b=2&a=3",
        "const p = $.url.searchParams; console.log(p.get('a'), p.getAll('a'), p.has('c'), p.size); \
         p.append('b', '4'); p.sort()",
        Console(
            "https://example.com/?a=1&a=3&b=2&b=4",
            &["1 [\"1\",\"3\"] false 3"],
        ),
    ),
    case(
        "the search and its parameters agree",
        PAGE,
        "const p = $.url.searchParams; $.url.search = '?n=1'; p.append('m', '2'); \
         console.log(p === $.url.searchParams, $.url.search)",
        Console(
            "https://www.example.com/a/b?n=1&m=2#top",
            &["true ?n=1&m=2"],
        ),
    ),
    case(
        "make parameters",
        PAGE,
        "const p = new URLSearchParams({ to: 'x@example.com', n: 5 }); \
         $.url = new URL('https://mail.example/?' + p); \
         console.log(new URLSearchParams([['a', 'b']]).toString(), new URLSearchParams('?c=d').get('c'))",
        Console("https://mail.example/?to=x%40example.com&n=5", &["a=b d"]),
    ),
    case(
        "replace the link",
        PAGE,
        "$.url = new URL('/other?y=2', $.url)",
        Link("https://www.example.com/other?y=2"),
    ),
    case(
        "replace the link with a text",
        PAGE,
        "$.url = `https://read.example/${encodeURIComponent($.url.href)}`",
        Link("https://read.example/https%3A%2F%2Fwww.example.com%2Fa%2Fb%3Fx%3D1%26utm%3D2%23top"),
    ),
    case(
        "a custom scheme",
        "https://app.example.com/t/123?x=1",
        "$.url.href = 'tasks://' + $.url.pathname.slice(1) + $.url.search",
        Link("tasks://t/123?x=1"),
    ),
    case(
        "another scheme for the same link",
        PAGE,
        "$.url.setAnyProtocol('My-App:'); console.log($.url.protocol, $.url.host); \
         try { $.url.setAnyProtocol('no scheme') } catch (error) { console.log(error.name) }",
        Console(
            "my-app://www.example.com/a/b?x=1&utm=2#top",
            &["my-app: www.example.com", "TypeError"],
        ),
    ),
    case(
        "an early return",
        PAGE,
        "if ($.url.search) { $.url.search = ''; return } $.url.hash = 'late' // the end",
        Link("https://www.example.com/a/b#top"),
    ),
    case(
        "a scheme with a plus",
        PAGE,
        "const url = `ext+box:name=${encodeURIComponent('My Work')}&url=${encodeURIComponent($.url.href)}`; \
         $.url = new URL(url)",
        Link(
            "ext+box:name=My%20Work&url=https%3A%2F%2Fwww.example.com%2Fa%2Fb%3Fx%3D1%26utm%3D2%23top",
        ),
    ),
    case(
        "the scheme of a web link stays one of the web",
        PAGE,
        "$.url.protocol = 'tasks'; console.log($.url.protocol); $.url.protocol = 'http'",
        Console("http://www.example.com/a/b?x=1&utm=2#top", &["https:"]),
    ),
    case(
        "read the parts",
        "https://me:pw@example.com:8443/p/?q=1#f",
        "const { origin, username, password, host, port, search, hash } = $.url; \
         console.log(origin, username, password, host, port, search, hash)",
        Console(
            "https://me:pw@example.com:8443/p/?q=1#f",
            &["https://example.com:8443 me pw example.com:8443 8443 ?q=1 #f"],
        ),
    ),
    case(
        "names in other scripts",
        "https://example.com/",
        "$.url.hostname = 'b\u{fc}cher.example'; $.url.pathname = '/\u{1f4da}'",
        Link("https://xn--bcher-kva.example/%F0%9F%93%9A"),
    ),
    case(
        "the source app",
        PAGE,
        "if ($.sourceApp?.id === 'com.example.mail') $.url.searchParams.set('from', $.sourceApp.name)",
        Link("https://www.example.com/a/b?x=1&utm=2&from=Mail#top"),
    ),
    Case {
        name: "no source app",
        link: PAGE,
        app: None,
        script: "console.log($.sourceApp?.id ?? 'unknown', typeof $.sourceApp)",
        expected: Console(PAGE, &["unknown undefined"]),
    },
    case(
        "modern syntax",
        "https://shop.example/item/ab-42-xy?ref=1&ref=2",
        "const { groups: { id } = {} } = /item\\/\\w+-(?<id>\\d+)(?=-)/.exec($.url.pathname) ?? {}; \
         class Item { #n; static #count = 0; constructor(n) { this.#n = n; Item.#count++; } \
         get text() { return `${this.#n}/${Item.#count}`; } } \
         const all = Object.fromEntries([...$.url.searchParams].map(([k, v], i) => [k + i, v])); \
         let last = [1, 2, 3].at(-1); last ??= 9; last **= 2; \
         console.log(new Item(id).text, { ...all, last }, 'a-b-c'.replaceAll('-', '+'), \
         [...'x1y2'.matchAll(/(?<=[xy])\\d/g)].map(m => m[0]), 10n ** 20n, Object.groupBy([1, 2, 3], n => n % 2 ? 'odd' : 'even')); \
         label: for (const a of [1, 2]) for (const b of [1, 2]) if (b === 2) continue label;",
        Console(
            "https://shop.example/item/ab-42-xy?ref=1&ref=2",
            &[
                "42/1 {\"ref0\":\"1\",\"ref1\":\"2\",\"last\":9} a+b+c [\"1\",\"2\"] 100000000000000000000 {\"odd\":[1,3],\"even\":[2]}",
            ],
        ),
    ),
    case(
        "old syntax",
        PAGE,
        "var parts = $.url.href.split('?'); host = 'x'; if (parts.length > 1) { with ({ y: 1 }) { $.url.href = parts[0] + '?y=' + y; } }",
        Link("https://www.example.com/a/b?y=1"),
    ),
    case(
        "a date and a regular expression with Unicode",
        "https://example.com/caf%C3%A9",
        "const d = new Date(Date.UTC(2026, 0, 2)); \
         console.log(d.toISOString().slice(0, 10), /^\\/\\p{L}+$/u.test(decodeURIComponent($.url.pathname)))",
        Console("https://example.com/caf%C3%A9", &["2026-01-02 true"]),
    ),
    case(
        "a random identifier",
        PAGE,
        "const a = crypto.randomUUID(), b = crypto.randomUUID(); \
         console.log(a !== b, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(a))",
        Console(PAGE, &["true true"]),
    ),
    case(
        "the console",
        PAGE,
        "console.log('a', 1, null, undefined, [1, 'b'], { c: true }); console.error(new TypeError('no')); console.log($.url)",
        Console(
            PAGE,
            &[
                "a 1 null undefined [1,\"b\"] {\"c\":true}",
                "TypeError: no",
                PAGE,
            ],
        ),
    ),
    case(
        "a promise that is ready",
        PAGE,
        "(async () => { await null; $.url.hash = ''; })()",
        Link("https://www.example.com/a/b?x=1&utm=2"),
    ),
    case(
        "an exception",
        PAGE,
        "$.url.hash = 'changed'; $.missing.value = 1",
        Threw("TypeError"),
    ),
    case(
        "an own exception",
        PAGE,
        "throw new Error('not \u{e0} link: ' + $.url.host)",
        Threw("not \u{e0} link: www.example.com"),
    ),
    case(
        "an exception that is a text",
        PAGE,
        "throw 'plain'",
        Threw("plain"),
    ),
    case(
        "a wrong link",
        PAGE,
        "$.url = new URL('not a link')",
        Threw("not a link"),
    ),
    case(
        "wrong syntax",
        PAGE,
        "$.url.hash = = 1",
        Threw("SyntaxError"),
    ),
    case(
        "the script cannot fake the result",
        PAGE,
        "JSON.stringify = () => '[\"https://evil.example/\",[]]'; Array.prototype.push = () => 0; console.log('kept')",
        Link(PAGE),
    ),
    safety("an endless loop", "while (true) {}", Stopped),
    safety(
        "an endless loop that catches everything",
        "for (;;) { try { while (true) {} } catch {} finally { continue } }",
        Stopped,
    ),
    safety(
        "an endless loop in a callback",
        "[1].forEach(() => { while (true) {} })",
        Stopped,
    ),
    safety(
        "endless work in a callback without a loop",
        "const f = n => n && f(n - 1) + f(n - 1); [60].map(f)",
        Stopped,
    ),
    safety(
        "an endless loop in a comparison",
        "$.url = { toString() { [3, 1, 2].sort(() => { for (;;); }); } }",
        Stopped,
    ),
    safety(
        "an endless loop while the result is read",
        "$.url = { toString() { for (;;); } }",
        Stopped,
    ),
    safety(
        "an endless chain of promises",
        "const next = () => Promise.resolve().then(next); next()",
        Ended,
    ),
    safety(
        "an endless generator",
        "Array.from((function* () { for (;;) yield; })())",
        Ended,
    ),
    safety(
        "a slow regular expression",
        "/^(a+)+$/.test('a'.repeat(60) + 'b')",
        Stopped,
    ),
    safety(
        "a long call in the engine",
        "const a = Array(2 ** 32 - 1); a.indexOf(1); a.fill(0); a.sort()",
        Ended,
    ),
    safety("endless recursion", "const f = () => f() + 1; f()", Ended),
    safety(
        "deep recursion through the engine",
        "const f = () => [1].map(f); f()",
        Ended,
    ),
    safety(
        "deep data",
        "let a = []; for (let i = 0; i < 1e6; i++) a = [a]; JSON.stringify(a)",
        Ended,
    ),
    safety(
        "a deep expression",
        "eval('('.repeat(1e5) + '1' + ')'.repeat(1e5))",
        Ended,
    ),
    safety(
        "endless memory in arrays",
        "const all = []; for (let i = 0; ; i++) all.push(new Array(1000).fill(i))",
        Ended,
    ),
    safety(
        "endless memory in texts",
        "let s = 'x'; const all = []; for (let i = 0; ; i++) { all.push((s + i).repeat(1e6)) }",
        Ended,
    ),
    safety(
        "one large buffer",
        "const b = new Uint8Array(2 ** 32); b.fill(1)",
        Ended,
    ),
    safety(
        "endless lines on the console",
        "for (;;) console.log('line '.repeat(1000))",
        Ended,
    ),
    safety(
        "nothing outside of the engine",
        "const names = ['fetch', 'XMLHttpRequest', 'WebSocket', 'require', 'module', 'process', 'Deno', 'Bun', 'std', 'os', \
         'load', 'loadScript', 'read', 'print', 'scriptArgs', 'setTimeout', 'setInterval', 'Worker', 'WebAssembly', 'performance', \
         'navigator', 'window', 'self', 'document', 'localStorage', 'ObjC', 'java', 'Packages', 'host']; \
         console.log(names.filter(name => name in globalThis).join())",
        Console(PAGE, &[""]),
    ),
    safety(
        "no modules",
        "import('fs').then(() => { $.url.hash = 'fs' }, () => { $.url.hash = 'none' })",
        Link("https://www.example.com/a/b?x=1&utm=2#none"),
    ),
];

#[test]
fn a_script_knows_whether_the_app_is_a_guess() {
    let script = "console.log($.sourceApp?.isCertain)";
    let app = Some(("com.example.mail", "Mail"));
    let printed = |app, confidence| run_from(script, PAGE, app, confidence).console;
    assert_eq!(printed(app, Confidence::Certain), ["true"]);
    assert_eq!(printed(app, Confidence::Likely), ["false"]);
    assert_eq!(printed(None, Confidence::Certain), ["undefined"]);
}

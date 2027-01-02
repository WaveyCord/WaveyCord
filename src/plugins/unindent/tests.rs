use super::{settings::Settings, unindent, unindent_message};

#[test]
fn defaults_are_disabled() {
    assert!(!Settings::default().enabled);
}

#[test]
fn unindents_spaces_and_tabs() {
    assert_eq!(unindent("    a\n      b\n    c"), "a\n  b\nc");
    assert_eq!(unindent("\ta\n\t\tb\n    c"), "a\n    b\nc");
    assert_eq!(unindent("  \ta\n      b"), "a\nb");
}

#[test]
fn mixed_indent_keeps_zero_baseline() {
    assert_eq!(unindent("a\n    b\n\tc"), "a\n    b\n    c");
}

#[test]
fn blank_lines_do_not_lower_min_indent() {
    assert_eq!(unindent("    a\n\n      b"), "a\n\n  b");
    assert_eq!(unindent("    a\n  \n      b"), "a\n  \n  b");
    assert_eq!(unindent("    a\n        \n      b"), "a\n    \n  b");
    assert_eq!(unindent("   \n   "), "   \n   ");
    assert_eq!(unindent(""), "");
}

#[test]
fn leaves_inline_codeblocks_and_plain_text_untouched() {
    assert_eq!(unindent_message("hello world"), "hello world");
    assert_eq!(
        unindent_message("use ```    foo()``` here"),
        "use ```    foo()``` here"
    );
}

#[test]
fn unindents_single_and_multiple_codeblocks() {
    let input = "before\n```rs\n    fn main() {\n        println!(\"hi\");\n    }\n```\nmiddle\n```\n\tone()\n\n\t\ttwo()\n```\nafter";
    let expected = "before\n```rs\nfn main() {\n    println!(\"hi\");\n}\n```\nmiddle\n```\none()\n\n    two()\n```\nafter";
    assert_eq!(unindent_message(input), expected);
}

#[test]
fn handles_closing_fence_on_last_code_line() {
    let input = "```js\n    const x = 1;```";
    assert_eq!(unindent_message(input), "```js\nconst x = 1;```\n");
}

#[test]
fn handles_empty_multiline_codeblock() {
    assert_eq!(unindent_message("```\n```"), "```\n\n```");
}

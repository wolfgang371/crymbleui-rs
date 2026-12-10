// The generator on the real dump (vocab.txt) and, for what crymbleui's vocabulary does not contain today (a flags
// enum, a rule-1 or rule-3 collision, a variant-only setter, a keyword as a name, a required callback parameter), on
// small dumps written here: the overload rule (host/docs/dump_format.md), order independence, the dump's checks,
// the handshake

use super::decode::VOCAB;
use crate::generator::{Set, compare_library_vocab, generate, hash_of, ident, parse, units};

fn names(dump: &str, set: &Set) -> String {
    let d = parse(dump).unwrap();
    let us = units(&d, set).unwrap();
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    for o in d.ops.iter().filter(|o| &o.set == set) {
        *counts.entry(&o.name).or_default() += 1;
    }
    let mut out = String::new();
    for u in us.iter().filter(|u| counts[u.crystal.as_str()] > 1) {
        let ops: Vec<String> = u
            .groups
            .iter()
            .flat_map(|g| g.members.iter())
            .map(|m| format!("{}{}", m.op, if m.live { "" } else { "s" }))
            .collect();
        let generated = u.groups.iter().any(|g| g.members.iter().any(|m| m.live));
        out += &format!(
            "{} -> {} (rule {}, ops {}{})\n",
            u.crystal,
            u.rust,
            u.rule,
            ops.join(" "),
            if generated { "" } else { ", reserved" }
        );
    }
    out
}

// Every overloaded builder of the dump under the overload rule ("s" a skip line, "reserved": no method is
// generated, the name is kept for when its kind exists)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn the_overloaded_builders_of_the_dump() {
    assert_eq!(
        names(VOCAB, &Set::Element),
        "checkbox -> checkbox (rule 2, ops 22 20 21)\n\
         combo_box -> combo_box (rule 1, ops 5 4)\n\
         combo_box -> combo_box_items (rule 3, ops 6 8 7)\n\
         custom -> custom (rule 1, ops 46 45)\n\
         image -> image (rule 2, ops 18 19)\n\
         menu_item -> menu_item (rule 1, ops 33 32)\n\
         text_input -> text_input (rule 1, ops 23 24)\n"
    );
}

// Splits a dump into its header (values) and its op blocks (a `call`/`skip` line with its parameter lines)
fn blocks(dump: &str) -> (String, Vec<String>) {
    let mut head = String::new();
    let mut blocks: Vec<String> = Vec::new();
    for l in dump.lines() {
        // the adapter's lines (`grid`, `skip grid`, `const`) are in the defs' order: they stay one block
        if l.starts_with("call ") || (l.starts_with("skip ") && !l.starts_with("skip grid ")) {
            blocks.push(String::new());
        }
        match blocks.last_mut() {
            Some(b) => {
                b.push_str(l);
                b.push('\n')
            }
            None => {
                head.push_str(l);
                head.push('\n')
            }
        }
    }
    (head, blocks)
}

// The numbers that are op numbers, and the hash, masked: what is left is the Rust API
fn masked(code: &str) -> String {
    let mut out = String::new();
    for l in code.lines() {
        if l.starts_with("pub const VOCABULARY_HASH") {
            out.push_str("HASH\n");
            continue;
        }
        let mut l = l.to_string();
        for pre in ["op: ", "dump ops ", "dump op ", "rt::call(", "open(", "ops "] {
            let mut from = 0;
            while let Some(i) = l[from..].find(pre) {
                let s = from + i + pre.len();
                let end = l[s..]
                    .find(|c: char| !(c.is_ascii_digit() || " ,()skip".contains(c)))
                    .map_or(l.len(), |e| s + e);
                l.replace_range(s..end, "#");
                from = s + 1;
            }
        }
        out.push_str(&l);
        out.push('\n');
    }
    out
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn reordering_the_overloads_in_the_dump_changes_nothing() {
    let (head, mut b) = blocks(VOCAB);
    b.reverse();
    let reordered = head.clone() + &b.concat();
    assert_ne!(reordered, VOCAB);
    let (a, r) = (generate(VOCAB).unwrap(), generate(&reordered).unwrap());
    // byte for byte, but for the hash of the dump's text
    let strip = |s: &str| {
        s.lines()
            .filter(|l| !l.starts_with("pub const VOCABULARY_HASH"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(strip(&a), strip(&r));
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn renumbering_the_overloads_as_a_reorder_in_crymbleui_does_changes_only_the_ops() {
    // crymbleui's source order sets the ops: swap the ops of every overloaded pair
    let swap = |t: &str, a: u32, b: u32| {
        t.lines()
            .map(|l| {
                let w: Vec<&str> = l.split(' ').collect();
                if (w[0] == "call" || w[0] == "skip") && w[1] == "element" {
                    let n: u32 = w[2].parse().unwrap();
                    let n = if n == a {
                        b
                    } else if n == b {
                        a
                    } else {
                        n
                    };
                    format!("{} {} {n} {}\n", w[0], w[1], w[3..].join(" "))
                } else {
                    format!("{l}\n")
                }
            })
            .collect::<String>()
    };
    let mut t = VOCAB.to_string();
    for (a, b) in [(20, 21), (23, 24), (32, 33), (4, 5), (18, 19), (6, 8)] {
        t = swap(&t, a, b);
    }
    let (orig, renum) = (generate(VOCAB).unwrap(), generate(&t).unwrap());
    assert_ne!(orig, renum);
    assert_eq!(masked(&orig), masked(&renum));
    assert_eq!(
        names(VOCAB, &Set::Element).replace(|c: char| c.is_ascii_digit(), ""),
        names(&t, &Set::Element).replace(|c: char| c.is_ascii_digit(), "")
    );
}

const VALUES: &str = "struct Color r:u8 g:u8 b:u8 a:u8=255\nenum Mode A=0 B=1\n";
// a wire revision's line and a callbacks line, last (the line numbers of the ops stay those after VALUES; the
// generator reads any revision: the wire's samples tie the crate's bytes to the dump's, tests/wire.rs)
const WIRE: &str = "wire 1\ncallbacks user build\n";

fn gen_err(ops: &str) -> String {
    generate(&format!("{VALUES}{ops}{WIRE}")).unwrap_err()
}

fn gen_ok(ops: &str) -> String {
    generate(&format!("{VALUES}{ops}{WIRE}")).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn rule_one_two_overloads_covering_the_same_setters_fail_naming_both() {
    let e = gen_err(
        "call element 0 f none F\n  arg a str req\n  arg x i32 opt 0\ncall element 1 f none F\n  arg a str req\n  arg y i32 opt 0\n",
    );
    assert_eq!(
        e,
        "f: overloads 0 (line 3) and 1 (line 6) both take the same setters: no setter tells them apart; rename one in crymbleui"
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn rule_one_a_setter_of_two_types_fails() {
    let e = gen_err("call element 0 f cb() F\n  arg x i32 opt 0\ncall element 1 f none F\n  arg x str opt \"\"\n");
    assert!(e.starts_with("f: two overloads give `x` two types"), "{e}");
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn rule_one_merges_a_block_and_a_callback_parameter() {
    let code = gen_ok(
        "call element 0 f cb(str) F\n  arg x i32 opt 0\ncall element 1 f none F\n  arg x i32 opt 0\n  arg on cb(str) opt nil\n",
    );
    assert!(code.contains("pub fn f(&mut self) -> crate::el::F<'_, S>"), "{code}");
    assert!(
        code.contains("pub fn action(mut self") && code.contains("pub fn on(mut self"),
        "{code}"
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn rule_two_a_generic_over_the_rust_different_types() {
    let d = "call element 0 f none F\n  arg a str req\n  arg v i32 req\n  arg only_i opt:str opt nil\n\
             call element 1 f none F\n  arg a str req\n  arg w u8 req\n\
             call element 2 f none F\n  arg a str req\n  arg s str req\n";
    let code = gen_ok(d);
    assert!(
        code.contains(
            "pub fn f<V: crate::FValue>(&mut self, a: impl AsRef<str>, s_or_v_or_w: V) -> crate::el::F<'_, S, V>"
        ),
        "{code}"
    );
    for t in ["i32", "u8", "&str", "String", "&String"] {
        assert!(code.contains(&format!("impl crate::FValue for {t} {{")), "{t}: {code}");
    }
    // the setter only overload 0 has lives on its variant's builder only
    assert!(
        code.contains("impl<'u, S: 'static> F<'u, S, i32> {\n        /// `only_i`"),
        "{code}"
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn rule_two_needs_rust_different_types() {
    // `x : str` and `y : str`: the same Rust type, so no rule 2; rule 3 then ties
    let e = gen_err("call element 0 f none F\n  arg x str req\ncall element 1 f none F\n  arg y str req\n");
    assert_eq!(
        e,
        "f: two overloads tie for the name with 1 required parameters (line 3, line 5): rename one in crymbleui"
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn rule_three_the_fewest_keep_the_name_the_others_their_first_new_parameter() {
    let d = "call element 0 f none F\n  arg a str req\ncall element 1 f none F\n  arg a str req\n  arg mode enum:Mode req\n\
             call element 2 f none F\n  arg c i32 req\n  arg d i32 req\n  arg e i32 req\n";
    let d = parse(&format!("{VALUES}{d}")).unwrap();
    let us: Vec<(String, u8)> = units(&d, &Set::Element)
        .unwrap()
        .into_iter()
        .map(|u| (u.rust, u.rule))
        .collect();
    assert_eq!(us, [("f".to_string(), 0), ("f_c".into(), 3), ("f_mode".into(), 3)]);
}

// `<name>_<p>` that is another def's own name takes the next parameter the base lacks; none left fails
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn rule_three_a_name_that_is_another_defs_takes_the_next_parameter_none_left_fails() {
    for other in [
        "call element 3 f_b none F\n",
        "skip element 3 f_b none F w: a Widget\n  omit w Widget req a Widget\n",
    ] {
        let d = format!(
            "{VALUES}call element 0 f none F\ncall element 1 f none F\n  arg b str req\n  arg c str req\n{other}"
        );
        let d = parse(&d).unwrap();
        let us: Vec<String> = units(&d, &Set::Element).unwrap().into_iter().map(|u| u.rust).collect();
        assert_eq!(us, ["f", "f_b", "f_b_c"], "{other}");
    }
    let e = gen_err("call element 0 f none F\ncall element 1 f none F\n  arg b str req\ncall element 2 f_b none F\n");
    assert_eq!(
        e,
        "f: the overload at line 4 would be named by its parameters `b`, and every such name is another def's: \
         rename one in crymbleui"
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn rule_three_two_names_alike_fail_naming_both() {
    let e = gen_err(
        "call element 0 f none F\ncall element 1 f none F\n  arg b str req\n  arg c str req\n\
         call element 2 f none F\n  arg b i32 req\n  arg d i32 req\n  arg e i32 req\n",
    );
    assert_eq!(e, "`f_b` names both f (line 7) and f (line 4): rename one in crymbleui");
    // a reserved name (a skip line's) collides as a generated one does: today, not when its kind is added
    let e = gen_err(
        "call element 0 f none F\ncall element 1 f none F\n  arg b str req\n  arg c str req\n\
         skip element 2 f none F e: a Widget\n  arg b i32 req\n  arg d i32 req\n  omit e Widget req a Widget\n",
    );
    assert_eq!(e, "`f_b` names both f (line 7) and f (line 4): rename one in crymbleui");
}

// Rule 2 groups by Crystal type; two Crystal types that are one Rust type (a union whose other member the wire drops)
// fail: they are not merged, and they do not fall back to a name of rule 3 that a later kind would change
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn rule_two_two_crystal_types_of_one_rust_type_fail() {
    let e = gen_err(
        "call element 0 f none F\n  arg c opt:struct:Color~ThemeColorRef req\ncall element 1 f none F\n  arg c opt:struct:Color req\n",
    );
    assert!(
        e.starts_with("f: overloads differ at one position by Crystal types that are one Rust type"),
        "{e}"
    );
}

// THE TWO ACCEPTED LIMITS of the rule (host/docs/dump_format.md, "The overload rule"): a release can change what an
// existing Rust call runs without a compile error. Pinned here, so that a change of the rule is a conscious one.

// A: an integer overload added beside a float one under the same name: rule 2 makes the method generic, and an
// integer argument (a literal `3` too) now chooses the new def, as a literal does in Crystal
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn limit_an_integer_overload_added_beside_a_float_one_takes_the_integer_arguments() {
    let float = "call element 0 f none F\n  arg x f64 req\n";
    let before = gen_ok(float);
    assert!(before.contains("pub fn f(&mut self, x: impl Into<f64>) {"), "{before}");
    let after = gen_ok(&format!("{float}call element 1 f none F\n  arg x i32 req\n"));
    assert!(
        after.contains("pub fn f<V: crate::FValue>(&mut self, x: V) {"),
        "{after}"
    );
    for t in ["f64", "i32"] {
        assert!(
            after.contains(&format!("impl crate::FValue for {t} {{")),
            "{t}: {after}"
        );
    }
}

// B: a def removed (or renamed) whose name a derived name had stepped over frees that name for the stepped def: an
// old call of `f_b(..)` with the same arity and types compiles against the other def
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn limit_a_removed_def_frees_the_name_a_derived_name_had_stepped_over() {
    let base = "call element 0 f none F\ncall element 1 f none F\n  arg b str req\n  arg c str req\n";
    // each Rust method with the Crystal def and op it runs
    let rust = |ops: &str| -> Vec<String> {
        let d = parse(&format!("{VALUES}{ops}")).unwrap();
        let us = units(&d, &Set::Element).unwrap();
        us.into_iter()
            .map(|u| format!("{} -> {} op {}", u.rust, u.crystal, u.groups[0].members[0].op))
            .collect()
    };
    let with = rust(&format!(
        "{base}call element 2 f_b none F\n  arg x str req\n  arg y str req\n"
    ));
    assert_eq!(with, ["f -> f op 0", "f_b -> f_b op 2", "f_b_c -> f op 1"]);
    assert_eq!(
        rust(base),
        ["f -> f op 0", "f_b -> f op 1"],
        "`f_b(x, y)` now runs f(b, c)"
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn keywords_become_raw_identifiers() {
    assert_eq!(ident("type"), "r#type");
    assert_eq!(ident("gen"), "r#gen");
    assert_eq!(ident("self"), "self_");
    assert_eq!(ident("crate"), "crate_");
    assert_eq!(ident("color"), "color");
    let code = gen_ok("call element 0 loop children F\n  arg type str req\n  arg move i32 opt 0\n");
    assert!(
        code.contains("pub fn r#loop(&mut self, r#type: impl AsRef<str>) -> crate::el::Loop<'_, S>"),
        "{code}"
    );
    assert!(code.contains("pub fn r#move(mut self, v: i32)"), "{code}");
}

// A line the format does not define fails the build naming it (the rest - names that resolve, ops unique - is the
// host's derivation, and a stale dump is caught by the library's `.vocab`)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_line_outside_the_format_fails_naming_it() {
    for (dump, err) in [
        ("call element 0 f none F extra\n", "dump line 3: not a dump line"),
        ("call method 0 f none nil\n", "a method `f` without its struct"),
        ("call element 0 f none F\n  arg x int req\n", "no wire kind `int`"),
        ("call element x f none F\n", "its op"),
        ("bogus\n", "not a dump line"),
    ] {
        let e = gen_err(dump);
        assert!(e.contains(err), "{dump:?}: {e}");
    }
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_skip_line_reserves_its_name_and_generates_nothing() {
    let code = gen_ok("skip element 0 f none F w: a Widget instance\n  omit w Widget req a Widget instance\n");
    assert!(!code.contains("pub fn f("), "{code}");
}

// A block's value that is rows of elements (`ret:arr:arr:el`) is the setter `rows` whatever the element's name (the
// arm follows the kind, no name list); another `ret:` value is not generated yet
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_block_returning_rows_of_elements_is_rows_by_its_kind_alone() {
    let code = gen_ok("call element 0 table ret:arr:arr:el Table\n  arg gap f64 opt 0.0\n");
    for t in [
        "pub fn table(&mut self) -> crate::el::Table<'_, S> {",
        "pub fn rows(mut self, f: impl FnOnce(&mut crate::Rows<'_, S>)) {",
        "tail: crate::rt::Tail::Rows",
        "pub fn gap(mut self, v: impl Into<f64>) -> Self {",
    ] {
        assert!(code.contains(t), "{t}\n{code}");
    }
    let other = gen_ok("call element 0 list ret:arr:el List\n");
    assert!(
        other.contains("// list: a block returning Array(El) is not generated yet"),
        "{other}"
    );
    assert!(!other.contains("pub fn list("));
    let real = generate(VOCAB).unwrap();
    assert!(real.contains("pub fn recursive_grid(&mut self) -> crate::el::RecursiveGrid<'_, S> {"));
}

// A block's setter is known by the block's kind, never by its name: a parameter named as another block's setter is
// an ordinary setter, and a parameter named as its own block's setter is a collision that fails the generator, naming
// the builder and the parameter (in one overload or across the overloads of one method: a rule-1 group's, a rule-2
// unit's; on a `skip` line too)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_parameter_named_as_its_blocks_setter_fails_naming_the_builder_and_the_parameter() {
    for (ops, name) in [
        (
            "call element 0 table ret:arr:arr:el Table\n  arg rows i32 opt 0\n",
            "rows",
        ),
        (
            "call element 0 stack children Stack\n  arg children i32 opt 0\n",
            "children",
        ),
        ("call element 0 f ! F\n  arg action i32 opt 0\n", "action"),
        ("call element 0 f cb() F\n  arg action cb() opt nil\n", "action"),
        (
            "call element 0 table ret:arr:arr:el Table\n  arg gap f64 opt 0.0\ncall element 1 table none Table\n  arg rows i32 opt 0\n",
            "rows",
        ),
        (
            "skip element 0 table ret:arr:arr:el Table rows: Fixed has no wire kind\n  omit rows Fixed opt Fixed has no wire kind\n",
            "rows",
        ),
        // across the groups of a rule-2 unit: one method, so one set of setters
        (
            "call element 0 table ret:arr:arr:el Table\n  arg x i32 req\ncall element 1 table none Table\n  arg x str req\n  arg rows i32 opt 0\n",
            "rows",
        ),
        (
            "call element 0 stack children Stack\n  arg x i32 req\ncall element 1 stack none Stack\n  arg x str req\n  arg children i32 opt 0\n",
            "children",
        ),
        (
            "call element 0 f cb() F\n  arg x i32 req\ncall element 1 f none F\n  arg x str req\n  arg action cb() opt nil\n",
            "action",
        ),
    ] {
        let e = gen_err(ops);
        let table = if ops.contains(" table ") {
            "table"
        } else if ops.contains(" stack ") {
            "stack"
        } else {
            "f"
        };
        assert_eq!(
            e,
            format!(
                "{table}: the parameter `{name}` has the name of its block's setter `{name}`: rename the parameter in crymbleui"
            ),
            "{ops}"
        );
    }
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_parameter_named_as_another_blocks_setter_is_an_ordinary_setter() {
    let code = gen_ok("call element 0 table children Table\n  arg rows i32 opt 0\n");
    assert!(code.contains("pub fn rows(mut self, v: i32) -> Self {"), "{code}");
    assert!(
        code.contains("pub fn children(mut self, f: impl FnOnce(&mut crate::Ui<S>)) {"),
        "{code}"
    );
    assert!(code.contains("tail: crate::rt::Tail::Children"), "{code}");
    assert!(!code.contains("crate::Rows"), "{code}");
    let code = gen_ok("call element 0 table ret:arr:arr:el Table\n  arg children i32 opt 0\n");
    assert!(code.contains("pub fn children(mut self, v: i32) -> Self {"), "{code}");
    assert!(
        code.contains("pub fn rows(mut self, f: impl FnOnce(&mut crate::Rows<'_, S>)) {"),
        "{code}"
    );
    assert!(code.contains("tail: crate::rt::Tail::Rows"), "{code}");
}

// A block with no empty value (`ret:el`: it makes the one element the method is) is required, so it is the method's
// last argument, not a setter: no builder, nothing to forget. With an optional parameter beside it (a builder would
// have to close with it), the generator refuses by name
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_block_that_makes_one_element_is_the_methods_argument() {
    let code = gen_ok("call element 0 unplaced ret:el Widget\n");
    assert!(
        code.contains("pub fn unplaced<R>(&mut self, f: impl FnOnce(&mut crate::Ui<S>) -> R) -> R {"),
        "{code}"
    );
    assert!(
        code.contains("crate::rt::element(self, &crate::shapes::UNPLACED, f)"),
        "{code}"
    );
    assert!(!code.contains("pub struct Unplaced"), "{code}");
    let shape = code.lines().find(|l| l.contains("pub static UNPLACED")).unwrap();
    assert!(
        shape.contains("setters: &[]") && shape.contains("tail: crate::rt::Tail::None"),
        "{shape}"
    );
    let code = gen_ok("call element 0 unplaced ret:el Widget\n  arg at str req\n");
    assert!(
        code.contains(
            "pub fn unplaced<R>(&mut self, at: impl AsRef<str>, f: impl FnOnce(&mut crate::Ui<S>) -> R) -> R {"
        ),
        "{code}"
    );
    let e = gen_err("call element 0 unplaced ret:el Widget\n  arg gap f64 opt 0.0\n");
    assert!(
        e.contains("unplaced: a block that makes one element is generated as the method's argument"),
        "{e}"
    );
}

// A REQUIRED parameter named as its block's setter is no collision: it is a positional argument of the method, never
// a setter, so the block keeps its setter beside it
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_required_parameter_named_as_its_blocks_setter_is_positional() {
    for (ops, param, block) in [
        (
            "call element 0 f cb() F\n  arg action str req\n",
            "action: impl AsRef<str>",
            "pub fn action(mut self, v: impl FnMut(&mut crate::State<'_, S>) + 'static) -> Self {",
        ),
        (
            "call element 0 table ret:arr:arr:el Table\n  arg rows i32 req\n",
            "rows: i32",
            "pub fn rows(mut self, f: impl FnOnce(&mut crate::Rows<'_, S>)) {",
        ),
        (
            "call element 0 stack children Stack\n  arg children i32 req\n",
            "children: i32",
            "pub fn children(mut self, f: impl FnOnce(&mut crate::Ui<S>)) {",
        ),
    ] {
        let code = gen_ok(ops);
        let method = code.lines().find(|l| l.contains("&mut self, ") && l.contains(param));
        assert!(method.is_some(), "{param} not a parameter of the method: {code}");
        assert!(code.contains(block), "{block}: {code}");
    }
}

// The `rows` block counts as a setter (overload rule 1): given, it is a bit of what the overload must have. A unit
// that merges an overload with rows and one that requires an action (the one pair of a rows block and another
// overload the collision rule lets through) then refuses `.action(..).rows(..)` at the build, naming both, instead
// of choosing the action overload and writing rows after it (a stream the host refuses)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn rows_given_is_a_setter_the_covering_overload_must_have() {
    let code = gen_ok(
        "call element 0 table ret:arr:arr:el Table\n  arg gap f64 opt 0.0\ncall element 1 table cb() Table\n  arg gap f64 opt 0.0\n",
    );
    let shape = code.lines().find(|l| l.contains("pub static TABLE")).unwrap();
    assert!(shape.contains(r#"setters: &["gap", "action", "rows"]"#), "{shape}");
    // the rows overload has gap and rows; the action one has gap and action, and needs it
    assert!(
        shape.contains("op: 0, has: 0x5, needs: 0x0, tail: crate::rt::Tail::Rows"),
        "{shape}"
    );
    assert!(
        shape.contains("op: 1, has: 0x3, needs: 0x2, tail: crate::rt::Tail::None"),
        "{shape}"
    );
    let rows = code.split("pub fn rows(mut self").nth(1).unwrap();
    let rows = &rows[..rows.find("\n        }").unwrap()];
    assert!(rows.contains("self.given |= 1 << 2;"), "{rows}");
}

// A skip line's reason is the host's, in the docs of the method it would join (the dump's checkbox with a binding
// skipped, as the dump had it before bindings crossed)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_skip_line_documents_its_reason() {
    let vocab = VOCAB
        .replace(
            "call element 22 checkbox none Checkbox",
            "skip element 22 checkbox none Checkbox bind: Source(Bool) has no wire kind",
        )
        .replace(
            "  arg bind bind:bool req",
            "  omit bind Source(Bool) req Source(Bool) has no wire kind",
        );
    let code = generate(&vocab).unwrap();
    assert!(
        code.contains("(not offered: bind: Source(Bool) has no wire kind)"),
        "{code}"
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_flags_enum_is_a_newtype_with_its_members_and_bitor() {
    let code =
        gen_ok("flags Edge None=0 Top=1 Left=2 TopLeft=3\ncall element 0 f none F\n  arg e enum:Edge opt Edge::Top\n");
    for t in [
        "pub struct Edge(i32);",
        "pub const NONE: Edge = Edge(0);",
        "pub const TOP_LEFT: Edge = Edge(3);",
        "impl std::ops::BitOr for Edge {",
        "pub fn e(mut self, v: crate::Edge) -> Self {",
    ] {
        assert!(code.contains(t), "{t}: {code}");
    }
}

// Value-struct methods: the receiver `self` first is a `&self` method, without it an associated function; a predicate
// drops its `?`; overloads named by the rule as builders are (`from_hsv`'s other overload, a skip, has fewer required
// parameters and keeps the name)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn value_struct_methods_and_associated_functions() {
    let code = generate(VOCAB).unwrap();
    for t in [
        "pub fn contains(&self, other: crate::Rect) -> bool {",
        "pub fn is_empty(&self) -> bool {",
        "pub fn intersection(&self, other: crate::Rect) -> Option<crate::Rect> {",
        "pub fn from_hex(hex: impl AsRef<str>) -> crate::Color {",
        "pub fn from_hsv_h(h: impl Into<f64>, s: impl Into<f64>, v: impl Into<f64>) -> crate::Color {",
        "pub fn of(pct: impl Into<f64>) -> crate::Percent {",
        "pub fn measure_text(text: impl AsRef<str>, font_scale: i32) -> crate::Size {",
        "fn after(&self, delay: std::time::Duration, f: impl FnOnce(&mut crate::State<'_, Self>) + 'static) {",
        "fn every(&self, interval: std::time::Duration, f: impl FnMut(&mut crate::State<'_, Self>) + 'static) -> crate::Timer {",
        "pub(crate) fn call_cancel(&self) {",
        "pub fn local_time(format: impl AsRef<str>) -> String {",
    ] {
        assert!(code.contains(t), "{t}");
    }
}

// A command whose block may run again answers the timer that stops it: its block is an FnMut, kept until then; a timer
// crosses nowhere else (no parameter, no payload, no other answer), and a block on a command that answers another value
// is refused
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_timer_is_a_repeating_commands_answer_and_its_methods_receiver_only() {
    let code = generate(VOCAB).unwrap();
    assert!(code.contains("let mut f = f; let slot = crate::rt::repeating_block::<Self>("));
    assert!(
        code.contains("let slot = crate::rt::command_block::<Self>("),
        "after: once"
    );
    assert!(code.contains("e.u32(self.id);"), "the receiver: its id");
    let swap = |from: &str, to: &str| {
        assert!(VOCAB.contains(from), "{from}");
        generate(&VOCAB.replacen(from, to, 1)).unwrap_err()
    };
    assert_eq!(
        swap("call command 6 every cb() timer", "call command 6 every cb() i32"),
        "every: a block on a query, or on a command that answers a value other than a timer"
    );
    assert_eq!(
        swap("call command 6 every cb() timer", "call command 6 every none timer"),
        "every: a timer answers only a command with a block"
    );
    assert_eq!(
        swap("call query 1 local_time none str", "call query 1 local_time none timer"),
        "local_time: a timer answers only a command with a block"
    );
    assert_eq!(
        swap("  arg format str req", "  arg format timer req"),
        "local_time: a Timer parameter of a call"
    );
    assert_eq!(
        swap(
            "call method 62 Timer.cancel none nil\n  arg self timer req",
            "call method 62 Timer.cancel none nil\n  arg self i32 req"
        ),
        "Timer.cancel: a method of neither a value struct nor a timer"
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn the_dump_generates_every_live_op() {
    let code = generate(VOCAB).unwrap();
    let d = parse(VOCAB).unwrap();
    for o in d.ops.iter().filter(|o| o.live) {
        let found = match &o.set {
            Set::Element | Set::Compose | Set::Paint => code.contains(&format!("op: {},", o.op)),
            _ => {
                code.contains(&format!("rt::call({}, \"", o.op))
                    || code.contains(&format!("rt::timer::<Self>(slot, {}, \"", o.op))
            }
        };
        assert!(found, "{} op {} is generated", o.name, o.op);
    }
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn the_hash_is_fnv1a_64_of_the_text() {
    assert_eq!(hash_of(""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(hash_of("a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(crate::VOCABULARY_HASH, hash_of(VOCAB));
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_library_of_another_dump_fails_the_build_naming_the_copy_step() {
    assert_eq!(compare_library_vocab("a\nb\n", "a\nb\n", "lib.vocab"), Ok(()));
    let e = compare_library_vocab("a\nc\n", "a\nb\n", "/x/libcrymbleui.vocab").unwrap_err();
    assert_eq!(
        e,
        "crymbleui: the crymbleui library's vocabulary /x/libcrymbleui.vocab differs from the dump this crate is generated \
         from (first at line 2: the library's `c`, this crate's `b`): copy it to rust/crymbleui/vocab.txt and review the diff"
    );
    // one dump longer than the other: the line the shorter one lacks
    let e = compare_library_vocab("a\n", "a\nwire 14\n", "lib.vocab").unwrap_err();
    assert!(
        e.contains("(first at line 2: the library's none, this crate's `wire 14`)"),
        "{e}"
    );
    // another wire revision: the line names both, in the dump's words
    let wire = VOCAB.lines().nth(1).unwrap();
    let n: u32 = wire.strip_prefix("wire ").unwrap().parse().unwrap();
    let older = VOCAB.replacen(wire, &format!("wire {}", n - 1), 1);
    let e = compare_library_vocab(&older, VOCAB, "lib.vocab").unwrap_err();
    let named = format!(
        "(first at line 2: the library's `wire {}`, this crate's `wire {n}`)",
        n - 1
    );
    assert!(e.contains(&named), "{e}");
    // dumps of other owner sets differ first in their comment header: the two wire lines come first, then that line
    let other = older.replacen("# crymbleui vocabulary", "# another vocabulary", 1);
    let e = compare_library_vocab(&other, VOCAB, "lib.vocab").unwrap_err();
    let first = VOCAB.lines().next().unwrap();
    let named = format!(
        "(the library's `wire {}`, this crate's `wire {n}`; first at line 1: the library's `{}`, this crate's `{first}`)",
        n - 1,
        first.replacen("# crymbleui vocabulary", "# another vocabulary", 1)
    );
    assert!(e.contains(&named), "{e}");
    // the same wire line on both sides: only the first differing line
    let e = compare_library_vocab(
        &VOCAB.replacen("# crymbleui vocabulary", "# another vocabulary", 1),
        VOCAB,
        "lib.vocab",
    )
    .unwrap_err();
    assert!(
        e.contains("(first at line 1: the library's `# another vocabulary"),
        "{e}"
    );
}

// ---- names stay what they are when a kind is added ----

// Every unit of a set: `<crystal> -> <rust>: <required parameters> (ops ..)`, a reserved one marked
fn named(dump: &str, set: &Set) -> Vec<String> {
    let d = parse(dump).unwrap();
    let mut v: Vec<String> = units(&d, set)
        .unwrap()
        .iter()
        .map(|u| {
            let g = &u.groups[0].members[0];
            let req: Vec<&str> = g
                .params
                .iter()
                .filter(|p| p.required)
                .map(|p| p.name.as_str())
                .collect();
            let ops: Vec<String> = u
                .groups
                .iter()
                .flat_map(|g| &g.members)
                .map(|m| m.op.to_string())
                .collect();
            let live = u.groups.iter().flat_map(|g| &g.members).any(|m| m.live);
            format!(
                "{} -> {}({}) ops {}{}",
                u.crystal,
                u.rust,
                req.join(", "),
                ops.join(" "),
                if live { "" } else { " reserved" }
            )
        })
        .collect();
    v.sort();
    v
}

// The real dump with `Fixed` given a wire kind (a struct of one field, as the host would derive one): its `skip`
// lines become `call` lines (the tuple `constrain` answers is given a kind too: only the naming is under test)
fn with_fixed_wired() -> String {
    let mut out = String::new();
    for l in VOCAB.lines() {
        let l = if l.starts_with("struct BoxConstraints ") {
            format!("struct Fixed raw:i32\n{l}")
        } else if l.starts_with("skip method 67 BoxConstraints.constrain ") {
            "call method 67 BoxConstraints.constrain none arr:struct:Fixed".into()
        } else if l.starts_with("skip method 77 BoxConstraints.deflate ") {
            "call method 77 BoxConstraints.deflate none struct:BoxConstraints".into()
        } else if let Some(p) = l.strip_prefix("  omit ").filter(|r| r.contains(" Fixed req ")) {
            format!("  arg {} struct:Fixed req", p.split(' ').next().unwrap())
        } else {
            l.to_string()
        };
        out += &l;
        out.push('\n');
    }
    assert!(!out.contains("omit width Fixed"), "the simulation replaced every Fixed");
    out
}

// THE NAMING RULE'S PROMISE: a kind the host adds later renames nothing. Today `BoxConstraints#constrain(width :
// Fixed, height : Fixed)` is a skip line; its name is reserved by the rule as `constrain_width_height` (`constrain_width`
// is the def of that name). With `Fixed` wired the same names stand for the same defs, the reserved ones generated
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_kind_added_later_renames_nothing() {
    let wired = with_fixed_wired();
    let set = Set::Method("BoxConstraints".into());
    let before = named(VOCAB, &set);
    let after = named(&wired, &set);
    let constrain: Vec<&String> = before
        .iter()
        .filter(|n| n.starts_with("constrain") || n.starts_with("deflate"))
        .collect();
    assert_eq!(
        constrain,
        [
            "constrain -> constrain(self, size) ops 68",
            "constrain -> constrain_width_height(self, width, height) ops 67 reserved",
            "constrain_height -> constrain_height(self, height) ops 70",
            "constrain_width -> constrain_width(self, width) ops 69",
            "deflate -> deflate(self, inset) ops 77 reserved",
        ]
    );
    let strip = |v: &[String]| -> Vec<String> { v.iter().map(|n| n.replace(" reserved", "")).collect() };
    assert_eq!(strip(&after), strip(&before), "every name the same, for the same def");
    for n in [
        "constrain -> constrain_width_height(self, width, height) ops 67",
        "deflate -> deflate(self, inset) ops 77",
    ] {
        assert!(after.iter().any(|a| a == n), "{n}: generated now");
    }
    // every set of the dump alike: builders, emitters, queries, commands, every struct's methods
    let d = parse(VOCAB).unwrap();
    let mut sets = vec![Set::Element, Set::Paint, Set::Query, Set::Command];
    sets.extend(d.structs.iter().map(|s| Set::Method(s.name.clone())));
    for set in &sets {
        assert_eq!(strip(&named(VOCAB, set)), strip(&named(&wired, set)), "{set:?}");
    }
    // and the generated methods: the new ones beside the old, unchanged
    let code = generate(&wired).unwrap();
    for t in [
        "pub fn constrain(&self, size: crate::Size) -> crate::Size {",
        "pub fn constrain_width(&self, width: impl Into<f64>) -> f64 {",
        "pub fn constrain_width_height(&self, width: crate::Fixed, height: crate::Fixed) -> Vec<crate::Fixed> {",
        "pub fn deflate(&self, inset: crate::Fixed) -> crate::BoxConstraints {",
    ] {
        assert!(code.contains(t), "{t}");
    }
    let today = generate(VOCAB).unwrap();
    assert!(!today.contains("constrain_width_height") && !today.contains("fn deflate("));
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_dump_without_a_callbacks_line_is_refused_naming_the_fix() {
    let e = generate(&format!("{VALUES}wire 1\n")).unwrap_err();
    assert!(e.contains("the dump has no `callbacks` line"), "{e}");
    assert!(
        generate(&format!("{VALUES}{WIRE}"))
            .unwrap()
            .contains("pub(crate) const CALLBACKS: usize = 2;")
    );
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_dump_without_a_wire_revision_is_refused_naming_the_fix() {
    let e = generate(VALUES).unwrap_err();
    assert!(e.contains("the dump has no `wire <revision>` line"), "{e}");
    assert!(
        VOCAB.lines().nth(1).is_some_and(|l| l.starts_with("wire ")),
        "the dump states it, second line"
    );
}

// THE WIRE CONSTRUCTOR's fields (host/docs/dump_format.md): beyond scalars, bytes, enums and value structs, each also
// nilable - crymbleui's ThemeData (a name, colours, constants) has this shape; nothing else is a field
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_value_struct_takes_fields_of_bytes_enums_and_structs_each_also_nilable() {
    let code = gen_ok(
        "struct Theme name:str bg:struct:Color tint:opt:struct:Color mode:enum:Mode raw:bytes more:opt:bytes=nil\n\
         struct Pair a:struct:Color b:opt:enum:Mode\n",
    );
    for want in [
        "pub struct Theme {",
        "    pub bg: crate::Color,",
        "    pub tint: Option<crate::Color>,",
        "    pub mode: crate::Mode,",
        "    pub raw: std::borrow::Cow<'static, [u8]>,",
        "    pub more: Option<std::borrow::Cow<'static, [u8]>>,",
        "pub fn new(name: impl Into<String>, bg: crate::Color, tint: Option<crate::Color>, mode: crate::Mode, raw: impl Into<std::borrow::Cow<'static, [u8]>>, more: Option<impl Into<std::borrow::Cow<'static, [u8]>>>) -> Self",
        "raw: raw.into(), more: more.map(Into::into)",
        // a bare `None` cannot tell which bytes it lacks: the doc says how to write it
        "    /// `more` absent is written `None::<&[u8]>` (a bare `None` needs a type)\n    pub fn new(",
    ] {
        assert!(code.contains(want), "{want}\n{code}");
    }
    // `Copy` exactly when every field is: a struct of Copy structs and enums is
    assert!(
        code.contains("#[derive(Clone, Debug, PartialEq)]\npub struct Theme {"),
        "{code}"
    );
    assert!(
        code.contains("#[derive(Clone, Copy, Debug, PartialEq)]\npub struct Pair {"),
        "{code}"
    );
    for bad in ["arr:i32", "opt:opt:i32", "cb()", "set:i32", "span", "drag", "timer"] {
        let e = generate(&format!("{VALUES}struct Bad x:{bad}\n{WIRE}")).unwrap_err();
        assert!(
            e.contains("a value struct's field is a scalar, bytes, an enum or a value struct"),
            "{bad}: {e}"
        );
    }
}

// A struct that crosses toward the foreign side only (its `oneway` line): its fields are read, it is not built here -
// no constructor, and `#[non_exhaustive]` keeps a struct literal out of every other crate; its constants (built in this
// crate) and its reading stay, and a struct that crosses both ways keeps its constructor
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_one_way_struct_has_no_constructor() {
    let code = gen_ok(
        "struct Theme name:str bg:struct:Color dim:f64=0.5\n  oneway its constructor's all_colors has no getter\n\
         struct Pair a:u8 b:u8\n  const zero 0 0\n",
    );
    // the structs in name order: Theme is the last
    let theme = &code[code.find("pub struct Theme {").unwrap()..];
    let doc = "/// crymbleui's `Theme`: it crosses toward Rust only (its constructor's all_colors has no getter): read, never \
               built here\n#[derive(Clone, Debug, PartialEq)]\n#[non_exhaustive]\npub struct Theme {";
    assert!(code.contains(doc), "{code}");
    assert!(!theme.contains("pub fn new("), "{theme}");
    assert!(code.contains("impl crate::Wire for Theme {"), "{code}");
    // a struct that crosses both ways keeps its constructor and its constants
    assert!(code.contains("pub fn new(a: u8, b: u8) -> Self"), "{code}");
    assert!(code.contains("pub const ZERO: Pair"), "{code}");
    assert!(
        code.contains("#[derive(Clone, Copy, Debug, PartialEq)]\npub struct Pair {"),
        "{code}"
    );
    // a one-way struct whose fields all have defaults has no `Default` either (it is read, never built here), where
    // one that crosses both ways has
    let code = gen_ok("struct Shade dim:f64=0.5 lit:bool=false\n  oneway it is read only\nstruct Tint dim:f64=0.5\n");
    assert!(!code.contains("impl Default for Shade"), "{code}");
    assert!(code.contains("impl Default for Tint"), "{code}");
    // the line belongs to a struct line
    let e = gen_err("enum E A=0\n  oneway why\n");
    assert!(e.contains("not a dump line"), "{e}");
}

#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_bytes_parameter_takes_a_slice_and_is_a_rule_two_variant() {
    let code = gen_ok(
        "call element 0 f none F\n  arg data bytes req\n  arg more opt:bytes opt nil\n\
         call element 1 g none G\n  arg path str req\ncall element 2 g none G\n  arg raw bytes req\n",
    );
    assert!(code.contains("pub fn f(&mut self, data: &[u8])"), "{code}");
    assert!(code.contains("pub fn more(mut self, v: &[u8])"), "{code}");
    assert!(code.contains("impl crate::GValue for &[u8] {"), "{code}");
    // the bytes are written by the wire's own writer (the encoder has no method of its own for them)
    assert!(
        code.contains("fn put(self, e: &mut crate::rt::Encoder) { crate::wire::put_bytes(&mut e.buf, self); }"),
        "{code}"
    );
    assert!(
        code.contains("crate::wire::put_bytes(&mut self.enc.buf, data);"),
        "{code}"
    );
    assert!(!code.contains(".bytes("), "{code}");
}

// A value struct is a rule-2 variant by value and by reference: an app names a value once (an image, put by reference
// on every build) and passes it where it is shown
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_value_struct_parameter_is_a_rule_two_variant_by_value_and_by_reference() {
    let code = gen_ok(
        "struct Src key:str\ncall element 0 g none G\n  arg path str req\ncall element 1 g none G\n  arg source struct:Src req\n",
    );
    assert!(code.contains("impl crate::GValue for crate::Src {"), "{code}");
    assert!(
        code.contains("impl crate::GValue for &crate::Src {\n    const SHAPE: &'static crate::rt::Shape = &crate::shapes::G_1;\n    fn put(self, e: &mut crate::rt::Encoder) { e.put(self); }\n}"),
        "{code}"
    );
}

// A function argument (`fn(..->..)`): a setter taking a closure of its inputs alone, borrowed (a string as `&str`),
// answering its output; registered in the build's answer table. Nowhere else: not a value, not a call's argument
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_function_argument_is_a_closure_of_its_inputs_registered_in_the_builds_answer_table() {
    let code = gen_ok(
        "call element 0 f none F\n  arg sum opt:fn(set:i32->str) opt nil\n  arg name opt:fn(str,i32->f64) opt nil\n",
    );
    assert!(
        code.contains("pub fn sum(mut self, v: impl Fn(&std::collections::BTreeSet<i32>) -> String + 'static) -> Self"),
        "{code}"
    );
    assert!(
        code.contains("pub fn name(mut self, v: impl Fn(&str, &i32) -> f64 + 'static) -> Self"),
        "{code}"
    );
    assert!(
        code.contains("crate::rt::answer_fn(&mut *self.ui, move |r, o| { let a0 = <String as crate::Wire>::get(r); let a1 = <i32 as crate::Wire>::get(r); crate::Wire::put(&f(a0.as_str(), &a1), o) })"),
        "{code}"
    );
    assert_eq!(
        gen_err("call query 0 q none str\n  arg f fn(i32->str) req\n"),
        "q: a Fn([I32], Str) parameter of a call"
    );
    assert!(
        gen_err("call element 0 f none F\n  arg f fn(i32) opt nil\n")
            .contains("a function `fn(i32)` without its answer")
    );
    assert!(gen_err("call element 0 f none F\n  arg f fn(i32->cb()) req\n").contains("is not a value"));
}

// A statement (an element answering nil): a method taking its block, written at once, its block a hook; with optional
// arguments or overloads it is refused (crymbleui's have neither)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_statement_is_a_method_taking_its_block_as_a_hook() {
    let code = generate(VOCAB).unwrap();
    assert!(
        code.contains("pub fn on_closed(&mut self, mut f: impl FnMut(&mut crate::State<'_, S>) + 'static) {"),
        "{code}"
    );
    assert!(
        code.contains("let h = crate::rt::hook(self, \"on_closed\", move |s, _r| { f(s) });"),
        "{code}"
    );
    let code = gen_ok("call element 0 st cb(i32) nil\n  arg a str req\n");
    assert!(
        code.contains(
            "pub fn st(&mut self, a: impl AsRef<str>, mut f: impl FnMut(&mut crate::State<'_, S>, i32) + 'static) {"
        ),
        "{code}"
    );
    assert_eq!(
        gen_err("call element 0 st cb() nil\n  arg a str opt \"\"\n"),
        "st: a statement with overloads or optional arguments is not generated (crymbleui's statements have neither)"
    );
    assert_eq!(
        gen_err("call element 0 st none nil\n"),
        "st: a statement without a block"
    );
}

// A composite's builders are `Slot`'s methods, one per `compose` line of the dump and none other (the host derives the
// set from crymbleui's builders' bodies: nothing is listed here), each taking the slot by value, writing `named` from
// the slot (the composite's name, else the class the line returns) and returning the builder of its own shape
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn the_composite_builders_are_the_slots_methods_one_per_compose_line() {
    let d = parse(VOCAB).unwrap();
    let composed: Vec<&str> = d
        .ops
        .iter()
        .filter(|o| o.set == Set::Compose && o.live)
        .map(|o| o.name.as_str())
        .collect();
    assert_eq!(composed, ["vstack", "hstack", "flow", "tabs", "decorated"]);
    let code = generate(VOCAB).unwrap();
    let slot_fns = code
        .split("impl<'u, S: 'static> crate::Slot<'u, S> {")
        .skip(1)
        .map(|b| {
            b.split("    pub fn ")
                .nth(1)
                .unwrap()
                .split('(')
                .next()
                .unwrap()
                .to_string()
        })
        .collect::<Vec<_>>();
    assert_eq!(slot_fns, ["decorated", "flow", "hstack", "tabs", "vstack"]);
    for t in [
        "pub fn vstack(self) -> crate::compose::Vstack<'u, S> {",
        "ui.enc.str(self.name.unwrap_or(\"ComposedVStack\"));",
        "let at = ui.enc.open(&crate::shapes::COMPOSE_VSTACK);",
        "pub fn decorated(self, decoration: &impl crate::Decoration) -> crate::compose::Decorated<'u, S> {",
        "crate::custom::put_decoration(&mut ui.enc, decoration);",
        "pub static COMPOSE_TABS: crate::rt::Shape",
    ] {
        assert!(code.contains(t), "{t}");
    }
    // the builder of a composite's vstack has the vstack's setters, under its own shape
    let compose_mod = code.split("pub mod compose {").nth(1).unwrap();
    assert!(compose_mod.contains("pub fn spacing(mut self, v: impl Into<f64>) -> Self {"));
    assert!(compose_mod.contains("crate::shapes::COMPOSE_VSTACK"));
    // its children are what places it: they answer the composite's one element
    assert!(
        compose_mod.contains("pub fn children(mut self, f: impl FnOnce(&mut crate::Ui<S>)) -> crate::Placed<'u> {")
    );
    let el_mod = code
        .split("pub mod el {")
        .nth(1)
        .unwrap()
        .split("pub mod paint {")
        .next()
        .unwrap();
    assert!(el_mod.contains("pub fn children(mut self, f: impl FnOnce(&mut crate::Ui<S>)) {"));
    assert!(!compose_mod.contains("pub fn handle("), "a container has no handle");
}

// A block builder that is not composable is a `skip compose` line with why (its third field a name): it generates
// nothing and numbers nothing; one without a reason is no dump line
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_skip_compose_line_names_a_builder_that_is_no_composite_and_generates_nothing() {
    let code = gen_ok(
        "call compose 0 vstack children ComposedVStack\n  arg named str req\n  arg id opt:str opt nil\n\
         skip compose expanded attaches by `current_container.add_child(exp)`, not `attach(exp)`\n",
    );
    assert!(code.contains("pub fn vstack(self) -> crate::compose::Vstack<'u, S> {"));
    assert!(!code.contains("expanded"), "nothing of the skipped builder");
    let e = gen_err("skip compose expanded\n");
    assert!(e.contains("not a dump line"), "{e}");
}

// A `compose` line whose first parameter is not `named : String` fails the generator, naming the builder
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_composite_builder_without_named_first_fails_naming_it() {
    let e = gen_err("call compose 0 card children ComposedCard\n  arg id opt:str opt nil\n");
    assert!(
        e.contains("card: a composite builder's first parameter is `named : String`"),
        "{e}"
    );
    let e = gen_err("call compose 0 card children ComposedCard\n  arg title str req\n");
    assert!(e.contains("not `title`"), "{e}");
    let ok = gen_ok("call compose 0 card children ComposedCard\n  arg named str req\n  arg gap f64 opt 2.0\n");
    assert!(
        ok.contains("pub fn card(self) -> crate::compose::Card<'u, S> {"),
        "{ok}"
    );
    assert!(
        ok.contains("ui.enc.str(self.name.unwrap_or(\"ComposedCard\"));"),
        "{ok}"
    );
}

// A query owner's class defs (`call query N Theme.set`): associated functions of a type of the owner's name, which
// nothing constructs; the rest of the query set stays free functions
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_query_owners_class_defs_are_associated_functions_of_its_type() {
    let code = gen_ok(
        "enum ThemeName light=0 dark=1\nstruct Theme2 name:str\n\
         call query 0 measure_text none i32\n  arg text str req\n\
         call query 1 Theme.current none struct:Theme2\n\
         call query 2 Theme.set none nil\n  arg name enum:ThemeName req\n",
    );
    for want in [
        "pub fn measure_text(text: impl AsRef<str>) -> i32 {",
        "#[non_exhaustive]\npub struct Theme;",
        "impl crate::Theme {\n    /// crymbleui's `Theme.current() : struct:Theme2` (dump op 1): a call into crymbleui, on the GUI thread only\n    pub fn current() -> crate::Theme2 {\n        let mut e = crate::rt::Encoder::call(); e.end_args(); crate::rt::call(1, \"Theme::current\", &e)\n    }\n}",
        "    pub fn set(name: crate::ThemeName) {\n",
        // a write of the process's state (a Globals def that answers nothing): refused inside a build, before it crosses
        "    pub fn set(name: crate::ThemeName) {\n        crate::rt::writes_global(\"Theme::set\"); let mut e",
        "e.end_args(); let () = crate::rt::call(2, \"Theme::set\", &e);\n    }",
    ] {
        assert!(code.contains(want), "{want}\n{code}");
    }
    assert_eq!(
        code.matches("writes_global(").count(),
        1,
        "a read and a free query write nothing"
    );
    assert_eq!(code.matches("pub struct Theme;").count(), 1, "one type per owner");
    // the owner's name taken by a value type: no second item of that name
    let e = gen_err("struct Theme r:u8\ncall query 0 Theme.set none nil\n");
    assert!(
        e.contains("Theme.set: the owner Theme is the name of a value type"),
        "{e}"
    );
}

// An enum's members as Rust names (a Symbol's text `light` is `Light`), and its `Display` the member's text as Crystal
// prints it (`light`; `TopLeft`)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn an_enums_display_is_its_members_text_and_a_lower_case_member_is_capitalised() {
    let code = gen_ok("enum ThemeName light=0 dark_blue=1\nenum Align TopLeft=1\n");
    for want in [
        "    /// `ThemeName::light`\n    Light = 0,",
        "    /// `ThemeName::dark_blue`\n    DarkBlue = 1,",
        "impl std::fmt::Display for ThemeName {\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {\n        f.write_str(match self { ThemeName::Light => \"light\", ThemeName::DarkBlue => \"dark_blue\" })\n    }\n}",
        "f.write_str(match self { Align::TopLeft => \"TopLeft\" })",
        "0 => ThemeName::Light, 1 => ThemeName::DarkBlue, ",
    ] {
        assert!(code.contains(want), "{want}\n{code}");
    }
}

// The version of the crymbleui the dump was made from: a constant, absent from a dump without the line
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn the_dumps_version_is_a_constant() {
    let code = generate(&format!("{VALUES}{WIRE}version 1.11.0\n")).unwrap();
    assert!(
        code.contains("pub const CRYMBLEUI_VERSION: &str = \"1.11.0\";"),
        "{code}"
    );
    assert!(!gen_ok("").contains("CRYMBLEUI_VERSION"));
    let e = generate(&format!("{VALUES}{WIRE}version 1\nversion 2\n")).unwrap_err();
    assert!(e.contains("one version line"), "{e}");
    // the header's order (dump_format.md, "Lines"): `wire`, `callbacks`, `version`, after the owners' comment
    let head: Vec<&str> = VOCAB
        .lines()
        .skip(1)
        .take(3)
        .map(|l| l.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        head,
        ["wire", "callbacks", "version"],
        "the dump's header lines, in order"
    );
}

// Two operators alike but for a `?` (ThemeData's `[]` and `[]?`): no Rust name, so no collision
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn operators_reserve_no_name() {
    let code = gen_ok(
        "skip method 0 Color.[] none i32 not a method name (an operator or a setter)\n  arg self struct:Color req\n\
         skip method 1 Color.[]? none opt:i32 not a method name (an operator or a setter)\n  arg self struct:Color req\n",
    );
    assert!(code.contains("pub struct Color"));
}

// User data on a builder with a children or rows block (a container of a later crymbleui that takes `user_data:`): the
// argument is left out, its reason in the builder's docs as for every argument the crate cannot carry - the crate
// still builds
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn user_data_on_a_builder_with_children_or_rows_is_left_out_with_its_reason() {
    for block in ["children", "ret:arr:arr:el"] {
        let code = gen_ok(&format!(
            "call element 0 boxed {block} Boxed\n  arg gap f64 opt 0.0\n  arg user_data userdata opt nil\n"
        ));
        assert!(code.contains("pub fn gap(mut self"), "{block}: {code}");
        assert!(!code.contains("pub fn user_data("), "{block}: {code}");
        assert!(
            code.contains(
                "/// - `user_data` not offered: user data on an element with a children or rows block (its place is \
                 taken when it is given, and the host counts an element's place when the element closes: the \
                 children's first)"
            ),
            "{block}: {code}"
        );
    }
}

// A binding (`bind:<k>`): a `Binding` of the state's field, the variant of a rule-2 parameter (its impl generic over
// the state) and an optional setter, written as its place; no value elsewhere (a field, a payload, an answer)
#[test]
#[cfg_attr(
    miri,
    ignore = "the generator on the whole dump: safe code, no pointer work, minutes a test under Miri"
)]
fn a_binding_is_a_binding_of_the_states_field_written_as_its_place() {
    let code = generate(VOCAB).unwrap();
    assert!(
        code.contains("impl<S> crate::CheckboxValue for crate::Binding<S, bool> {"),
        "{code}"
    );
    assert!(code.contains("fn put(self, e: &mut crate::rt::Encoder) { crate::binding::place(e, self, Self::SHAPE); }"));
    assert!(code.contains("impl<S> crate::ComboBoxItemsValue for crate::Binding<S, i32> {"));
    assert!(code.contains("impl<S> Value for crate::Binding<S, bool> {}"));
    let bind = code
        .split("pub fn bind(mut self, v: crate::Binding<S, String>) -> Self {")
        .nth(1)
        .unwrap();
    let bind = &bind[..bind.find("\n        }").unwrap()];
    assert!(
        bind.contains("self.ui.enc.tag(1); crate::binding::place(&mut self.ui.enc, v, &crate::shapes::TEXT_INPUT);"),
        "{bind}"
    );
    assert_eq!(
        crate::generator::parse_kind("opt:bind:str"),
        Ok(crate::generator::Kind::Opt(Box::new(crate::generator::Kind::Bind(
            Box::new(crate::generator::Kind::Str)
        ))))
    );
}

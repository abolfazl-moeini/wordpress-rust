//! Differential check for Slice 43 (`theme:tags-core-classes-batch8`):
//! All 73 remaining symbols in `wp-includes/Text/`:
//! - `Text_Diff`, `Text_MappedDiff`, `Text_Diff_Op`, `Text_Diff_Op_{copy,delete,add,change}`, `Text_Exception`
//! - `Text_Diff_Engine_{native,string,shell,xdiff}`
//! - `Text_Diff_Renderer`, `Text_Diff_Renderer_inline`

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::collections::VecDeque;
use wprs_hooks::text_diff::{
    TextDiff, TextDiffEngineNative, TextDiffEngineShell, TextDiffEngineString, TextDiffEngineXdiff,
    TextDiffOp, TextDiffRenderer, TextDiffRendererInline, TextException, TextMappedDiff,
};

fn svec(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn ops_json(ops: &[TextDiffOp]) -> Vec<Json> {
    ops.iter()
        .map(|op| {
            json!({
                "kind": op.kind(),
                "orig": op.orig(),
                "final": op.final_lines(),
                "norig": op.norig(),
                "nfinal": op.nfinal(),
            })
        })
        .collect()
}

pub fn run(_ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "diff_ops_and_mapped" => Ok(run_diff_ops_and_mapped()),
        "diff_engines" => Ok(run_diff_engines()),
        "diff_renderers" => Ok(run_diff_renderers()),
        other => Err(format!("unknown core_classes_batch8 op: {other}")),
    }
}

fn run_diff_ops_and_mapped() -> Json {
    // Individual Text_Diff_Op_* classes + reverse + norig + nfinal
    let op_copy = TextDiffOp::copy(svec(&["a", "b"]), None);
    let op_copy2 = TextDiffOp::copy(svec(&["a"]), Some(svec(&["A"])));
    let op_del = TextDiffOp::delete(svec(&["x", "y"]));
    let op_add = TextDiffOp::add(svec(&["z"]));
    let op_chg = TextDiffOp::change(svec(&["old1", "old2"]), svec(&["new1"]));

    let op_summary = ops_json(&[
        op_copy.clone(),
        op_copy2.reverse(),
        op_del.clone(),
        op_del.reverse(),
        op_add.clone(),
        op_add.reverse(),
        op_chg.clone(),
        op_chg.reverse(),
    ]);

    // Text_Diff full API
    let from = svec(&["line1", "line2", "line3", "line4"]);
    let to = svec(&["line1", "line2_mod", "line3", "line5", "line6"]);
    let diff = TextDiff::new("auto", &from, &to).unwrap();
    let rev = diff.reverse();
    let empty_diff = TextDiff::new("auto", &from, &from).unwrap();

    let mut trim_sample = "hello\r\nworld\r\n".to_string();
    TextDiff::trim_newlines(&mut trim_sample);
    let temp_dir_ok = TextDiff::get_temp_dir().ends_with('/');

    let check_ok = diff.check(&from, &to).unwrap_or(false);
    let check_err = diff
        .check(&svec(&["wrong"]), &to)
        .err()
        .map(|e: TextException| e.0);
    let nonopt_err = TextDiff::from_edits(vec![
        TextDiffOp::add(svec(&["a"])),
        TextDiffOp::add(svec(&["b"])),
    ])
    .check(&svec(&[]), &svec(&["a", "b"]))
    .err()
    .map(|e| e.0);

    // Text_MappedDiff (case-insensitive comparison)
    let m_from = svec(&["Hello", "World", "Foo"]);
    let m_to = svec(&["hello", "WORLD", "Bar"]);
    let mapped_from: Vec<String> = m_from.iter().map(|s| s.to_lowercase()).collect();
    let mapped_to: Vec<String> = m_to.iter().map(|s| s.to_lowercase()).collect();
    let mdiff = TextMappedDiff::new(&m_from, &m_to, &mapped_from, &mapped_to).unwrap();

    json!({
        "ops": op_summary,
        "diff": {
            "edits": ops_json(diff.get_diff()),
            "added": diff.count_added_lines(),
            "deleted": diff.count_deleted_lines(),
            "is_empty": diff.is_empty(),
            "empty_is_empty": empty_diff.is_empty(),
            "lcs": diff.lcs(),
            "orig": diff.get_original(),
            "final": diff.get_final(),
            "rev_edits": ops_json(rev.get_diff()),
            "trimmed": trim_sample,
            "temp_dir_ok": temp_dir_ok,
            "check_ok": check_ok,
            "check_err": check_err,
            "nonopt_err": nonopt_err,
        },
        "mapped": {
            "edits": ops_json(mdiff.get_diff()),
            "orig": mdiff.get_original(),
            "final": mdiff.get_final(),
            "lcs": mdiff.lcs(),
        },
    })
}

fn run_diff_engines() -> Json {
    // 1. Native engine with repeated lines to exercise _diag, _lcsPos, _compareseq, _shiftBoundaries
    let n_from = svec(&["a", "b", "c", "b", "d", "e", "f", "g"]);
    let n_to = svec(&["a", "x", "b", "d", "y", "f", "g", "h"]);
    let mut native = TextDiffEngineNative::default();
    let native_edits = native.diff(&n_from, &n_to);

    // Direct _lcsPos check on fresh engine
    let mut eng2 = TextDiffEngineNative {
        seq: vec![-1],
        ..Default::default()
    };
    let p1 = eng2.lcs_pos(5);
    let p2 = eng2.lcs_pos(10);
    let p3 = eng2.lcs_pos(7);

    // 2. String engine (unified + context + autodetect)
    let unified = "--- a.txt\n+++ b.txt\n@@ -1,4 +1,4 @@\n keep1\n-old1\n+new1\n keep2\n-gone\n+added1\n+added2\n";
    let u_edits = TextDiffEngineString.diff(unified, "autodetect").unwrap();

    let context = "*** a.txt\n--- b.txt\n***************\n*** 1,3 ****\n  same\n! before\n- removed\n--- 1,3 ----\n  same\n! after\n+ inserted\n";
    let c_edits = TextDiffEngineString.diff(context, "autodetect").unwrap();

    // 3. Shell engine (diff + _getLines)
    let sh_from = svec(&["one", "two", "three", "four"]);
    let sh_to = svec(&["one", "TWO", "three", "five", "six"]);
    let shell_edits = TextDiffEngineShell::default()
        .diff(&sh_from, &sh_to)
        .unwrap();
    let shell_same = TextDiffEngineShell::default()
        .diff(&sh_from, &sh_from)
        .unwrap();
    let mut q = VecDeque::from(svec(&["l1", "l2", "l3"]));
    let mut lno = 1usize;
    let gl1 = TextDiffEngineShell::get_lines(&mut q, &mut lno, None);
    let gl2 = TextDiffEngineShell::get_lines(&mut q, &mut lno, Some(3));

    // 4. Xdiff engine unified line parser
    let xdiff_edits = TextDiffEngineXdiff::parse_unified_lines(" ctx\n-del\n+add\n");

    json!({
        "native": ops_json(&native_edits),
        "lcs_pos": [p1, p2, p3, eng2.lcs],
        "string_unified": ops_json(&u_edits),
        "string_context": ops_json(&c_edits),
        "shell": ops_json(&shell_edits),
        "shell_same": ops_json(&shell_same),
        "shell_get_lines": [gl1, gl2, lno],
        "xdiff_parsed": ops_json(&xdiff_edits),
    })
}

fn run_diff_renderers() -> Json {
    let from = svec(&["alpha", "beta old", "gamma", "delta <1>", "epsilon"]);
    let to = svec(&["alpha", "beta new", "gamma", "delta <2>", "zeta", "eta"]);
    let diff = TextDiff::new("native", &from, &to).unwrap();

    // Base Text_Diff_Renderer
    let r_default = TextDiffRenderer::default();
    let r_ctx = TextDiffRenderer::new(1, 1);
    let rendered_default = r_default.render(&diff);
    let rendered_ctx = r_ctx.render(&diff);
    let headers = [
        r_default.block_header(1, 1, 1, 1),
        r_default.block_header(2, 3, 2, 0),
        r_default.block_header(2, 0, 2, 2),
        r_default.block_header(1, 2, 3, 4),
    ];
    let helpers = [
        r_default.start_diff(),
        r_default.end_diff(),
        r_default.start_block("1c1"),
        r_default.end_block(),
        r_default.lines(&svec(&["x", "y"]), "* "),
        r_default.context(&svec(&["c"])),
        r_default.added(&svec(&["a"])),
        r_default.deleted(&svec(&["d"])),
        r_default.changed(&svec(&["o"]), &svec(&["n"])),
    ];

    // Text_Diff_Renderer_inline (word-level & character-level)
    let r_inline = TextDiffRendererInline::default();
    let inline_words = r_inline.render(&diff);

    let r_inline_chars = TextDiffRendererInline {
        split_characters: true,
        ..TextDiffRendererInline::default()
    };
    let inline_chars = r_inline_chars.render(&diff);

    let split_words = TextDiffRendererInline::split_on_words("hello  world\nfoo bar", "<NL>");
    let mut enc = "a < b & \"c\" 'd'".to_string();
    TextDiffRendererInline::encode(&mut enc);

    json!({
        "params": r_ctx.get_params(),
        "default": rendered_default,
        "with_ctx": rendered_ctx,
        "headers": headers,
        "helpers": helpers,
        "inline_words": inline_words,
        "inline_chars": inline_chars,
        "inline_bh": r_inline.block_header(1, 1, 1, 1),
        "inline_sb": r_inline.start_block("H"),
        "split_words": split_words,
        "encoded": enc,
    })
}

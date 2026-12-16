//! Tests reading made-up ID cards and dog tags (tests/ai/ids.sh) with Gemma, off the phone.
//! cargo run --release -p taccare-guide --example ids -- make|grade <folder> <file>
//! Each picture is asked twice: with the text reading of a phone, mistakes included, and with none.
use serde_json::{json, Value};
use std::io::Write;
use taccare_core::{ai, ident};

/// What a phone's text reading makes of it: a swapped letter, a broken line.
fn read(text: &str, n: usize) -> Vec<String> {
    let mut v: Vec<String> = text.split('|').filter(|l| !l.is_empty()).map(String::from).collect();
    match n % 4 {
        1 => v = v.iter().map(|l| l.replace("O POS", "0 POS").replace('I', "1")).collect(),
        2 => { v.remove(v.len() / 2); }
        3 => v = v.iter().map(|l| if let Some(i) = l.find(" 0").or(l.starts_with('0').then_some(0)) { format!("{} {}", &l[..(i + 4).min(l.len())], &l[(i + 4).min(l.len())..]) } else { l.clone() }).collect(),
        _ => {}
    }
    v
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::Path::new(&a[1]);
    let rows: Vec<Vec<String>> = std::fs::read_to_string(dir.join("truth.tsv")).unwrap().lines().map(|l| l.split('\t').map(String::from).collect()).collect();
    let cases: Vec<(String, &Vec<String>, Vec<String>)> = rows.iter().enumerate().flat_map(|(n, r)| [(format!("{} with text", r[0]), r, read(&r[5], n)), (format!("{} alone", r[0]), r, vec![])]).collect();
    if a[0] == "make" {
        let mut f = std::fs::File::create(&a[2]).unwrap();
        for (id, r, lines) in &cases { writeln!(f, "{}", json!({"id": id, "prompt": ai::id_prompt(lines), "image": dir.join(format!("{}.jpg", r[0]))})).unwrap(); }
        return;
    }
    let said: std::collections::HashMap<String, String> = std::fs::read_to_string(&a[2]).unwrap().lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).map(|v| (v["id"].as_str().unwrap().into(), v["answer"].as_str().unwrap().into())).collect();
    let (mut right, mut all, mut rules, mut marked, mut silent) = (0, 0, 0, 0, 0);
    for (id, r, lines) in &cases {
        let Some(raw) = said.get(id) else { continue };
        let f = ident::from_text(lines);
        let got = ai::id_read(raw, lines, f.as_ref());
        let i = got.as_ref().map(|g| g.identity.clone()).unwrap_or_default();
        let old = f.map(|f| f.identity).unwrap_or_default();
        let num = |i: &taccare_core::Identity| if r[3].len() == 4 { i.last4.clone() } else { i.dod_id.clone() };
        let key = if r[3].len() == 4 { "last4" } else { "dod_id" };
        for (k, want, is, was) in [("last", &r[1], i.last.clone(), old.last.clone()), ("first", &r[2], i.first.clone(), old.first.clone()), (key, &r[3], num(&i), num(&old)), ("blood", &r[4], i.blood.clone(), old.blood.clone())] {
            let ok = is.as_deref().unwrap_or("") == want;
            if !want.is_empty() { all += 1; right += ok as i32; rules += (was.as_deref() == Some(want)) as i32; }
            if !ok && is.is_some() {
                let m = got.as_ref().is_some_and(|g| g.check.iter().any(|c| c == k));
                if m { marked += 1 } else { silent += 1 }
                println!("{} {id}: {k} is {is:?}, should be {want}", if m { "marked" } else { "SILENT" });
            } else if !ok { println!("missed {id}: {k} should be {want}") }
        }
    }
    println!("{right} of {all} fields right, {rules} by the old fixed rules. Wrong: {marked} marked to check, {silent} not marked");
}

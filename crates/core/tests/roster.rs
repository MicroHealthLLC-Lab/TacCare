use std::collections::HashMap;
use taccare_core::roster::*;

fn load(f: &str) -> Parsed {
    let p = format!("{}/../../docs/roster/{f}", env!("CARGO_MANIFEST_DIR"));
    let g = grids_from_file(&p, &std::fs::read(&p).unwrap()).unwrap();
    parse_best(&g, &HashMap::new()).expect("a roster").1
}
fn who(p: &Parsed, i: usize) -> (&str, &str, &str, &str) {
    let d = &p.rows[i].person.identity;
    (d.last.as_deref().unwrap_or(""), d.first.as_deref().unwrap_or(""), d.blood.as_deref().unwrap_or(""), d.allergies.as_deref().unwrap_or(""))
}

#[test]
fn our_own_layout_loads_with_no_questions() {
    for f in ["test-samples/0-exact-format.csv", "roster-example.xlsx"] {
        let p = load(f);
        assert_eq!((p.rows.len(), p.ready()), (4, 4), "{f} {:?}", p.rows);
        assert_eq!(who(&p, 0), ("TEST-ADAMS", "JORDAN", "O+", "NKDA"));
        assert_eq!(who(&p, 3), ("TEST-DIAZ", "RILEY", "AB+", ""));
        let a = &p.rows[0].person;
        assert_eq!(a.identity.last4.as_deref(), Some("0417"));
        assert_eq!(a.low_titer_o, Some(true));
        assert_eq!(a.identity.battle_roster().as_deref(), Some("JT0417"));
        assert!(p.unsure.is_empty() && p.ignored.is_empty());
    }
}

#[test]
fn the_empty_template_is_not_a_roster() {
    let p = format!("{}/../../docs/roster/roster-template.xlsx", env!("CARGO_MANIFEST_DIR"));
    let g = grids_from_file(&p, &std::fs::read(&p).unwrap()).unwrap();
    assert!(parse_best(&g, &HashMap::new()).is_none_or(|(_, p)| p.rows.is_empty()));
}

#[test]
fn other_names_and_order() {
    let p = load("test-samples/1-other-names-and-order.csv");
    assert_eq!((p.rows.len(), p.ready()), (4, 4), "{:?}", p.rows);
    assert_eq!(p.ignored, ["Shoe Size"]);
    assert_eq!(who(&p, 1), ("TEST-BAKER", "CASEY", "A-", "Penicillin"));
    assert_eq!(who(&p, 2), ("TEST-CRUZ", "MORGAN", "B+", "Sulfa; Latex"));
    let d = &p.rows[0].person.identity;
    assert_eq!((d.rank.as_deref(), d.service.as_deref(), d.unit.as_deref(), d.sex.as_deref()), (Some("E-6"), Some("USA"), Some("B Co"), Some("M")));
}

#[test]
fn no_header_and_names_with_rank() {
    let p = load("test-samples/2-no-header-combined-name.csv");
    assert_eq!((p.rows.len(), p.ready()), (4, 4), "{:?}", p);
    assert_eq!(who(&p, 0), ("TEST-ADAMS", "JORDAN", "O+", "NKDA"));
    assert_eq!(p.rows[2].person.identity.rank.as_deref(), Some("HM2"));
    assert_eq!(p.rows[2].person.identity.mi.as_deref(), Some("L"));
    assert_eq!(p.rows[3].person.identity.allergies, None);
}

#[test]
fn problems_are_flagged_and_never_guessed() {
    let p = load("test-samples/3-problems.csv");
    assert_eq!((p.rows.len(), p.ready()), (5, 0), "{:?}", p.rows);
    let r = &p.rows;
    assert_eq!(r[0].person.identity.blood, None);
    assert_eq!(r[0].flags[0].suggestion.as_deref(), Some("O+"));
    assert_eq!(r[0].person.identity.last4.as_deref(), Some("0417"));
    assert_eq!(r[1].person.identity.dod_id, None);
    assert_eq!(r[1].person.identity.blood, None);
    assert_eq!(r[2].person.identity.dod_id, None);
    assert_eq!(r[2].person.identity.allergies, None);
    assert_eq!(r[3].person.identity.last4, None);
    assert!(r[3].flags.iter().any(|f| f.suggestion.as_deref() == Some("0516")));
    assert!(r[3].flags.iter().any(|f| f.message.contains("more than one row")));
    assert!(r[4].flags.iter().any(|f| f.message.contains("more than one row")));
    assert_eq!(p.full_ssn_cut, 1);
    assert!(!serde_json::to_string(&p).unwrap().contains("000-00"), "a full SSN leaked");
    let mut row = r[0].clone();
    fix(&mut row, 0, "O+");
    assert!(row.flags.is_empty() && row.person.identity.blood.as_deref() == Some("O+"));
}

#[test]
fn pasted_columns_and_search() {
    let g = grid_from_text("NAME                 RANK   DODID        BLOOD TYPE\nSmith, John A        SGT    1234567890   O POS\nSmythe, Alex         PFC    1234567891   A NEG\n");
    let p = parse(&g, &HashMap::new());
    assert_eq!(p.ready(), 2, "{p:?}");
    let people: Vec<Person> = p.rows.into_iter().map(|r| r.person).collect();
    assert_eq!(search(&people, "sm", 10).len(), 2);
    assert_eq!(search(&people, "smy", 10)[0].identity.first.as_deref(), Some("ALEX"));
    assert_eq!(search(&people, "john sm", 10).len(), 1);
    assert_eq!(search(&people, "1234567891", 10).len(), 1);
}

#[test]
fn a_thousand_people_search_fast() {
    let people: Vec<Person> = (0..1000).map(|i| Person { id: i.to_string(), identity: taccare_core::Identity { last: Some(format!("NAME{i:04}")), first: Some("TEST".into()), ..Default::default() }, ..Default::default() }).collect();
    let t = std::time::Instant::now();
    for _ in 0..20 { assert_eq!(search(&people, "name09", 50).len(), 50); }
    assert!(t.elapsed().as_millis() / 20 < 50);
}

#[test]
fn reimport_shows_what_changes() {
    let a = load("test-samples/0-exact-format.csv").rows.into_iter().map(|r| r.person).collect::<Vec<_>>();
    let mut b = a.clone();
    b.remove(0);
    b[0].identity.blood = Some("O-".into());
    let d = diff(&a, &b);
    assert_eq!((d.added, d.changed, d.same, d.removed.len()), (0, 1, 2, 1));
}

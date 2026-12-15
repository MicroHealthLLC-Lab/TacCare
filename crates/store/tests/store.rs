use std::path::Path;
use taccare_core::body::Limb;
use taccare_core::*;
use taccare_store::*;

fn open(d: &Path) -> Store {
    // The stand-in hardware key lives beside the store, as real hardware keys do.
    let mut s = Store::open(&d.join("data"), Box::new(SoftHardware(d.join("hw.key")))).unwrap();
    s.rounds = 1000;
    s
}
fn me() -> Author {
    Author { id: "u1".into(), name: "TEST MEDIC".into(), role: "Medic".into(), verified: true }
}
fn ev(c: &str, body: Body) -> Event {
    Event { id: uuid::Uuid::new_v4().to_string(), casualty: c.into(), at: 1000, recorded: 1000, author: me(), device: "d".into(), method: Method::Tap, confirmed: true, check: None, body }
}
fn tq(c: &str) -> Event {
    ev(c, Body::Tq { limb: Limb::RLeg, action: TqAction::Applied, kind: None })
}
fn on_disk(d: &Path, needle: &str) -> bool {
    fn walk(p: &Path, n: &[u8]) -> bool {
        std::fs::read_dir(p).unwrap().flatten().any(|e| {
            let p = e.path();
            if p.is_dir() { walk(&p, n) } else { std::fs::read(&p).unwrap().windows(n.len()).any(|w| w == n) }
        })
    }
    walk(d, needle.as_bytes())
}

#[test]
fn records_survive_a_restart_and_are_unreadable_on_disk() {
    let d = tempfile::tempdir().unwrap();
    let mut s = open(d.path());
    assert_eq!(s.state(), State::NotSetUp);
    s.setup("123456", None).unwrap();
    let c = s.new_casualty(1000, &me(), "d").unwrap();
    s.append(&[tq(&c), ev(&c, Body::Note { text: "SECRETNOTE".into() })], false).unwrap();
    s.put("roster", &vec!["SECRETNAME"]).unwrap();
    s.add_photo(&c, "aa-01", 5, b"JPEGSECRET", b"THUMBSECRET").unwrap();
    drop(s);
    for n in ["SECRETNOTE", "SECRETNAME", "JPEGSECRET", "THUMBSECRET", "TEST MEDIC"] {
        assert!(!on_disk(d.path(), n), "{n} is readable on disk");
    }
    let mut s = open(d.path());
    assert_eq!(s.state(), State::Locked);
    assert!(s.cards().unwrap().is_empty());
    assert_eq!(s.events(&c), Err(Error::Sealed));
    assert_eq!(s.unlock_pin("123456", 0).unwrap(), Unlock::Open);
    let cards = s.cards().unwrap();
    assert_eq!((cards.len(), cards[0].tqs.len(), cards[0].notes.len()), (1, 1, 1));
    assert_eq!(s.photo("aa-01", false).unwrap(), b"JPEGSECRET");
    assert_eq!(s.get::<Vec<String>>("roster").unwrap().unwrap(), ["SECRETNAME"]);
}

#[test]
fn locked_capture_records_but_cannot_read() {
    let d = tempfile::tempdir().unwrap();
    let mut s = open(d.path());
    s.setup("123456", None).unwrap();
    let old = s.new_casualty(1000, &me(), "d").unwrap();
    s.lock();
    let new = s.new_casualty(2000, &Author::default(), "d").unwrap();
    s.append(&[tq(&new)], false).unwrap();
    assert_eq!(s.cards().unwrap().len(), 1, "only the new casualty shows");
    assert_eq!(s.events(&old), Err(Error::Sealed));
    s.seal_capture();
    assert_eq!(s.events(&new), Err(Error::Sealed), "once sealed, not even the new one");
    s.unlock_pin("123456", 0).unwrap();
    assert_eq!(s.cards().unwrap().len(), 2);
    assert_eq!(Card::build(&s.events(&new).unwrap()).tqs.len(), 1);
    // and again after a restart, once the key has been taken over
    drop(s);
    let mut s = open(d.path());
    s.unlock_pin("123456", 0).unwrap();
    assert_eq!(s.events(&new).unwrap().len(), 2);
}

#[test]
fn wrong_pins_wait_and_never_destroy() {
    let d = tempfile::tempdir().unwrap();
    let mut s = open(d.path());
    s.setup("123456", None).unwrap();
    s.lock();
    for left in [4, 3, 2, 1] {
        assert_eq!(s.unlock_pin("000000", 100).unwrap(), Unlock::Wrong { left });
    }
    assert_eq!(s.unlock_pin("000000", 100).unwrap(), Unlock::Wait { ms: 60_000 });
    assert_eq!(s.unlock_pin("123456", 200).unwrap(), Unlock::Wait { ms: 59_900 });
    let mut s = open(d.path());
    assert!(matches!(s.unlock_pin("123456", -5_000_000).unwrap(), Unlock::Wait { .. }), "turning the clock back does not help");
    assert!(s.new_casualty(1, &Author::default(), "d").is_ok(), "a lockout never stops recording");
    assert_eq!(s.unlock_pin("123456", 70_000).unwrap(), Unlock::Open);
}

#[test]
fn biometric_key_is_checked() {
    let d = tempfile::tempdir().unwrap();
    let mut s = open(d.path());
    s.setup("123456", None).unwrap();
    let k = s.export_key().unwrap();
    s.lock();
    assert!(s.unlock_key(&[0; 32]).is_err());
    s.unlock_key(&*k).unwrap();
    assert_eq!(s.state(), State::Unlocked);
    s.set_pins("654321", None).unwrap();
    s.lock();
    assert!(matches!(s.unlock_pin("123456", 0).unwrap(), Unlock::Wrong { .. }));
    assert_eq!(s.unlock_pin("654321", 0).unwrap(), Unlock::Open);
}

#[test]
fn wipe_removes_everything_and_finishes_if_interrupted() {
    let d = tempfile::tempdir().unwrap();
    let mut s = open(d.path());
    s.setup("123456", None).unwrap();
    let c = s.new_casualty(1, &me(), "d").unwrap();
    s.add_photo(&c, "aa-02", 5, &vec![7; 2_000_000], b"t").unwrap();
    s.lock();
    let t = std::time::Instant::now();
    s.wipe();
    assert!(t.elapsed().as_millis() < 1000, "took {:?}", t.elapsed());
    assert_eq!(std::fs::read_dir(d.path().join("data")).unwrap().count(), 0);
    assert!(!d.path().join("hw.key").exists());
    // Interrupted: the mark is there, files remain.
    s.reset().unwrap();
    s.setup("123456", None).unwrap();
    s.new_casualty(1, &me(), "d").unwrap();
    drop(s);
    std::fs::write(d.path().join("data/wiping"), b"1").unwrap();
    let s = open(d.path());
    assert_eq!(s.state(), State::NotSetUp);
    assert!(!d.path().join("data/wiping").exists());
}

#[test]
fn duress_pin_opens_an_empty_app() {
    let d = tempfile::tempdir().unwrap();
    let mut s = open(d.path());
    s.setup("123456", Some("999999")).unwrap();
    s.new_casualty(1, &me(), "d").unwrap();
    let old = s.export_key().unwrap();
    s.lock();
    assert_eq!(s.unlock_pin("999999", 0).unwrap(), Unlock::Open);
    assert!(s.cards().unwrap().is_empty());
    assert_ne!(*s.export_key().unwrap(), *old);
    s.lock();
    assert!(matches!(s.unlock_pin("123456", 0).unwrap(), Unlock::Wrong { .. }));
}

#[test]
fn offload_only_takes_what_the_server_has_proven() {
    let d = tempfile::tempdir().unwrap();
    let mut s = open(d.path());
    s.setup("123456", None).unwrap();
    let mut ids = Vec::new();
    for i in 0..3u8 {
        let c = s.new_casualty(i as i64, &me(), "d").unwrap();
        s.append(&[ev(&c, Body::Closed)], false).unwrap();
        s.add_photo(&c, &format!("aa-1{i}"), 5, &vec![i; 100_000], b"thumb").unwrap();
        ids.push(c);
    }
    assert_eq!(s.offload(1, false).unwrap(), 0, "nothing is synced yet");
    for c in &ids[..2] {
        let (a, _) = s.unsent(c).unwrap();
        s.mark_sent(&a).unwrap();
        s.mark_verified(c, 2, 9).unwrap();
    }
    s.mark_photo_sent("aa-10").unwrap();
    // 0: ready. 1: photo unsent. 2: nothing sent.
    let freed = s.offload(1, false).unwrap();
    assert!(freed > 100_000);
    assert_eq!(s.stubs().unwrap().iter().map(|x| x.id.clone()).collect::<Vec<_>>(), [ids[0].clone()]);
    assert!(s.photo("aa-11", false).is_ok() && s.photo("aa-12", false).is_ok());
    assert_eq!(s.cards().unwrap().len(), 2);
    // Download it again.
    let e = ev(&ids[0], Body::Created { number: 1 });
    assert_eq!(s.merge(&[e.clone()], true).unwrap(), 1);
    assert_eq!(s.merge(&[e], true).unwrap(), 0, "a second copy adds nothing");
    assert_eq!((s.cards().unwrap().len(), s.stubs().unwrap().len()), (3, 0));
}

#[test]
fn changing_a_sent_entry_queues_it_again() {
    let d = tempfile::tempdir().unwrap();
    let mut s = open(d.path());
    s.setup("123456", None).unwrap();
    let c = s.new_casualty(1, &me(), "d").unwrap();
    let t = tq(&c);
    s.append(&[t.clone()], false).unwrap();
    let (a, b) = s.unsent(&c).unwrap();
    assert_eq!((a.len(), b.len()), (2, 0));
    s.mark_sent(&a).unwrap();
    assert!(s.pending().unwrap().is_empty());
    s.append(&[ev(&c, Body::Void { target: t.id.clone() })], false).unwrap();
    let (a, b) = s.unsent(&c).unwrap();
    assert_eq!((a.len(), b), (1, vec![t.id]));
}

#[test]
fn saving_is_fast() {
    let d = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let mut s = open(d.path());
    s.setup("123456", None).unwrap();
    let c = s.new_casualty(1, &me(), "d").unwrap();
    let t = std::time::Instant::now();
    for _ in 0..50 { s.append(&[tq(&c)], false).unwrap(); }
    let each = t.elapsed().as_micros() / 50;
    println!("save: {each} us each");
    assert!(each < 100_000);
}

#[test]
fn old_synced_cards_are_removed_by_age() {
    let d = tempfile::tempdir().unwrap();
    let mut s = open(d.path());
    s.setup("123456", None).unwrap();
    let mut ids = Vec::new();
    // Synced long ago; synced lately; synced long ago but still open; closed but never synced.
    for (i, (closed, synced)) in [(true, Some(100)), (true, Some(900)), (false, Some(100)), (true, None)].into_iter().enumerate() {
        let c = s.new_casualty(i as i64, &me(), "d").unwrap();
        if closed {
            s.append(&[ev(&c, Body::Closed)], false).unwrap();
        }
        if let Some(t) = synced {
            let (a, _) = s.unsent(&c).unwrap();
            s.mark_sent(&a).unwrap();
            s.mark_verified(&c, a.len(), t).unwrap();
        }
        ids.push(c);
    }
    assert_eq!(s.offload_older(500).unwrap(), 1);
    assert_eq!(s.stubs().unwrap()[0].id, ids[0]);
    assert_eq!(s.cards().unwrap().len(), 3);
}

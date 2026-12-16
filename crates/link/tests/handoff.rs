use std::{collections::HashMap, sync::mpsc::*, time::Duration};
use taccare_core::*;
use taccare_link::*;
use zeroize::Zeroizing;

/// Two ends of a pipe that cuts data into odd pieces, as a radio does. `cut` breaks the
/// link after that many bytes; `seen` keeps everything for the eavesdropper.
struct Pipe { tx: Option<Sender<Vec<u8>>>, rx: Receiver<Vec<u8>>, cut: Option<usize>, seen: Vec<u8> }
fn pipe() -> (Pipe, Pipe) {
    let ((a, b), (c, d)) = (channel(), channel());
    (Pipe { tx: Some(a), rx: d, cut: None, seen: vec![] }, Pipe { tx: Some(c), rx: b, cut: None, seen: vec![] })
}
impl Wire for Pipe {
    fn send(&mut self, data: &[u8]) -> Res<()> {
        for c in data.chunks(997) {
            if let Some(n) = &mut self.cut {
                if *n < c.len() { self.tx = None; } else { *n -= c.len(); }
            }
            self.seen.extend(c);
            self.tx.as_ref().ok_or(Fault::Lost)?.send(c.to_vec()).map_err(|_| Fault::Lost)?;
        }
        Ok(())
    }
    fn recv(&mut self, _: usize, _: Duration) -> Res<Vec<u8>> { self.rx.recv_timeout(Duration::from_secs(5)).map_err(|_| Fault::Lost) }
}

#[derive(Default)]
struct Phone { me: Author, recs: HashMap<String, Vec<Event>>, pics: HashMap<String, (String, Vec<u8>, Vec<u8>)>, give: Vec<String>, over: Vec<Event> }
fn who(n: &str) -> Author { Author { id: n.into(), name: n.into(), role: "medic".into(), ..Default::default() } }
fn ev(c: &str, id: &str, body: Body) -> Event { Event { id: id.into(), casualty: c.into(), at: 1, recorded: 1, author: who("A"), device: "d".into(), method: Method::Tap, confirmed: true, check: None, body } }
impl Phone {
    fn merge(&mut self, r: &[Vec<Event>]) { for e in r.iter().flatten() { let v = self.recs.entry(e.casualty.clone()).or_default(); if !v.iter().any(|x| x.id == e.id) { v.push(e.clone()); } } }
    fn ids(&self, c: &str) -> Vec<String> { let mut v: Vec<_> = self.recs[c].iter().map(|e| e.id.clone()).collect(); v.sort(); v }
}
impl Shelf for Phone {
    fn me(&self) -> (Author, String) { (self.me.clone(), "phone".into()) }
    fn records(&mut self, to: &Author) -> Res<Vec<Vec<Event>>> {
        self.over = self.give.iter().map(|c| ev(c, &format!("over-{c}"), Body::Handover { from: self.me.clone(), to: to.clone() })).collect();
        Ok(self.give.iter().map(|c| { let mut v = self.recs[c].clone(); v.extend(self.over.iter().filter(|e| &e.casualty == c).cloned()); v }).collect())
    }
    fn handed(&mut self, _: &Author) -> Res<()> { let o: Vec<_> = self.over.drain(..).map(|e| vec![e]).collect(); self.merge(&o); Ok(()) }
    fn photos(&mut self) -> Res<Vec<PhotoRef>> { Ok(self.pics.iter().filter(|(_, p)| self.give.contains(&p.0)).map(|(id, p)| PhotoRef { casualty: p.0.clone(), id: id.clone() }).collect()) }
    fn photo(&mut self, id: &str) -> Res<(Vec<u8>, Vec<u8>)> { self.pics.get(id).map(|p| (p.1.clone(), p.2.clone())).ok_or(Fault::Store("gone".into())) }
    fn has_photo(&mut self, id: &str) -> bool { self.pics.contains_key(id) }
    fn save(&mut self, r: &[Vec<Event>]) -> Res<Vec<Vec<Event>>> { self.merge(r); Ok(r.iter().map(|r| self.recs[&r[0].casualty].clone()).collect()) }
    fn save_photo(&mut self, at: &PhotoRef, j: &[u8], t: &[u8]) -> Res<()> { self.pics.insert(at.id.clone(), (at.casualty.clone(), j.into(), t.into())); Ok(()) }
}
fn giver() -> Phone {
    let mut p = Phone { me: who("GIVER"), give: vec!["c1".into()], ..Default::default() };
    p.merge(&[vec![ev("c1", "1", Body::Created { number: 1 }), ev("c1", "2", Body::Note { text: "SECRETWORD".into() })], vec![ev("c2", "9", Body::Note { text: "not given".into() })]]);
    // Bytes that do not compress, larger than one sealed piece.
    let mut x = 0x9e37_79b9_7f4a_7c15u64; let big: Vec<u8> = (0..150_000).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect();
    p.pics.insert("p1".into(), ("c1".into(), big, vec![7; 900])); p.pics.insert("p2".into(), ("c1".into(), vec![1; 5000], vec![2; 10])); p.pics.insert("x".into(), ("c2".into(), vec![1], vec![1]));
    p
}
type Ran = (Res<Author>, Phone, Res<Vec<String>>, Phone, Vec<u8>, Vec<Stage>);
fn run(offer: &Offer, beacon: Beacon, pass: Pass, mut g: Phone, mut t: Phone, cut: Option<usize>) -> Ran {
    let (mut a, mut b) = pipe(); a.cut = cut; let keys = offer.keys();
    let h = std::thread::spawn(move || { let mut steps = vec![]; let r = give(&mut a, &keys, &mut g, |s| steps.push(s)); let seen = std::mem::take(&mut a.seen); drop(a); (r, g, seen, steps) });
    let r = take(&mut b, &beacon, &pass, &mut t, |_| {}); let mut seen = std::mem::take(&mut b.seen); drop(b);
    let (gr, g, s2, steps) = h.join().unwrap(); seen.extend(s2); (gr, g, r, t, seen, steps)
}

#[test]
fn a_ticket_moves_the_whole_record_and_both_phones_go_on() {
    let o = Offer::new(); let (b, p) = read_ticket(&o.ticket()).unwrap(); assert_eq!(b, o.beacon);
    let mut t = Phone { me: who("TAKER"), ..Default::default() }; t.merge(&[vec![ev("c1", "7", Body::Note { text: "added by the receiver earlier".into() })]]);
    let (gr, g, tr, t, seen, steps) = run(&o, b, p, giver(), t, None);
    assert_eq!((gr.unwrap().name.as_str(), tr.unwrap()), ("TAKER", vec!["c1".to_string()]));
    assert_eq!(g.ids("c1"), ["1", "2", "7", "over-c1"]); assert_eq!(t.ids("c1"), g.ids("c1"));
    assert!(!t.recs.contains_key("c2") && t.pics.len() == 2 && t.pics["p1"] == g.pics["p1"], "only the chosen casualty, with its photos");
    assert_eq!(steps.last(), Some(&Stage::Done)); assert!(steps.contains(&Stage::Photo(2, 2)));
    for w in [&b"SECRETWORD"[..], b"TAKER", b"GIVER"] { assert!(!seen.windows(w.len()).any(|x| x == w), "readable in the air"); }
}

#[test]
fn six_digits_work_and_wrong_digits_give_nothing() {
    let mut o = Offer::new(); assert!(o.code().len() == 6 && o.code().bytes().all(|b| b.is_ascii_digit()));
    let pass = |s: &str| Pass::Code(Zeroizing::new(s.to_string())); let new = || Phone { me: who("TAKER"), ..Default::default() };
    let (gr, _, tr, t, _, _) = run(&o, o.beacon.clone(), pass(o.code()), giver(), new(), None); assert!(gr.is_ok() && tr.is_ok() && t.recs.len() == 1);
    let wrong = if o.code() == "000000" { "000001" } else { "000000" };
    let (gr, g, tr, t, _, steps) = run(&o, o.beacon.clone(), pass(wrong), giver(), new(), None);
    assert_eq!((gr, tr), (Err(Fault::Wrong), Err(Fault::Wrong))); assert!(t.recs.is_empty() && steps.is_empty() && g.ids("c1") == ["1", "2"]);
    let old = o.code().to_string(); assert!(!o.missed() && !o.missed() && o.missed()); assert_ne!(old, o.code());
}

#[test]
fn another_offers_ticket_opens_nothing() {
    let (a, b) = (Offer::new(), Offer::new()); let (_, p) = read_ticket(&b.ticket()).unwrap();
    let (gr, _, tr, t, _, _) = run(&a, a.beacon.clone(), p, giver(), Phone::default(), None); assert!(gr.is_err() && tr.is_err() && t.recs.is_empty());
    for bad in ["", "TC2/", "TC1/x/1/1/y", "TC2/AAAA/BBBB", "https://example.com"] { assert!(read_ticket(bad).is_none()); }
}

#[test]
fn a_broken_link_keeps_the_record_and_a_second_try_finishes() {
    let o = Offer::new(); let t = || read_ticket(&o.ticket()).unwrap();
    let (b, p) = t(); let (gr, g, tr, taker, _, _) = run(&o, b, p, giver(), Phone { me: who("TAKER"), ..Default::default() }, Some(60_000));
    assert!(gr.is_err() && tr.is_err()); assert!(taker.recs.contains_key("c1"), "the record came first"); assert!(g.ids("c1").contains(&"over-c1".into()));
    let (b, p) = t(); let (gr, _, tr, taker, _, _) = run(&o, b, p, g, taker, None); assert!(gr.is_ok() && tr.is_ok() && taker.pics.len() == 2);
}

#[test]
fn several_phones_can_take_the_same_casualty() {
    let o = Offer::new(); let mut g = giver();
    for n in ["ONE", "TWO", "THREE"] { let (b, p) = read_ticket(&o.ticket()).unwrap(); let r = run(&o, b, p, g, Phone { me: who(n), ..Default::default() }, None); assert_eq!(r.0.unwrap().name, n); assert!(r.3.pics.len() == 2); g = r.1; }
}

#[test]
fn noise_is_refused_without_a_crash() {
    for junk in [vec![], vec![0; 5], vec![2, 2], [vec![2, 1], vec![0; 200]].concat(), [vec![2, 2], vec![255; 400]].concat(), vec![9; 5000]] {
        let o = Offer::new(); let (mut a, mut b) = pipe(); b.send(&junk).unwrap(); drop(b);
        assert!(give(&mut a, &o.keys(), &mut giver(), |_| {}).is_err());
    }
}

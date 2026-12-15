//! Run against a real server: FHIR_URL=http://localhost:8474/fhir cargo test -p taccare-sync
//! Without FHIR_URL only the tests that need no server run.
use super::*;
use std::sync::atomic::{AtomicI64, Ordering};
use taccare_core::body::{Limb, Region, View};
use taccare_core::*;
use taccare_store::SoftHardware;

const T: Ms = 1_781_531_520_000;
static N: AtomicI64 = AtomicI64::new(0);
fn me() -> Author {
    Author { id: "m1".into(), name: "TEST, MEDIC".into(), role: "Medic".into(), verified: true }
}
fn ev(c: &str, dev: &str, body: Body) -> Event {
    let at = T + N.fetch_add(1000, Ordering::Relaxed);
    Event { id: uuid::Uuid::new_v4().to_string(), casualty: c.into(), at, recorded: at, author: me(), device: dev.into(), method: Method::Tap, confirmed: true, check: None, body }
}
fn phone(d: &std::path::Path) -> Mutex<Store> {
    let mut s = Store::open(&d.join("vault"), Box::new(SoftHardware(d.join("hw")))).unwrap();
    s.setup("271828", None).unwrap();
    Mutex::new(s)
}
fn go_on(store: &Mutex<Store>, dev: &str, s: &Server) -> SyncReport {
    run(&Job { store, device: dev.into(), now: &|| T + 9_000_000, go: &|| true }, s)
}
fn url() -> Option<Server> {
    Some(Server { url: std::env::var("FHIR_URL").ok()?, download: true, adapter: "fhir".into(), auth: "none".into(), ..Default::default() })
}
fn count(c: &Client, q: &str) -> u64 {
    c.call("GET", &format!("{q}&_summary=count&_total=accurate"), None).unwrap().1["total"].as_u64().unwrap()
}
fn care(c: &str, dev: &str) -> Vec<Event> {
    vec![
        ev(c, dev, Body::Identity { id: Identity { last: Some("TEST-ADAMS".into()), first: Some("JORDAN".into()), last4: Some("0417".into()), allergies: Some("NKDA".into()), blood: Some("O POS".into()), ..Default::default() } }),
        ev(c, dev, Body::Evac { value: Evac::Urgent }),
        ev(c, dev, Body::Mechanism { value: Mechanism::Gsw, on: true, text: None }),
        ev(c, dev, Body::Tq { limb: Limb::RLeg, action: TqAction::Applied, kind: Some("CAT".into()) }),
        ev(c, dev, Body::Wound { region: Region::RThigh, view: View::Front, mechanism: Some(Mechanism::Gsw), kind: Some("Gunshot wound".into()) }),
        ev(c, dev, Body::Vitals { v: Vitals { pulse: Some(120), sys: Some(90), dia: Some(60), resp: Some(24), spo2: Some(94), avpu: Some(Avpu::V), ..Default::default() } }),
        ev(c, dev, Body::Med { class: MedClass::Analgesic, name: "Ketamine".into(), dose: Some("50".into()), unit: Some("mg".into()), route: Some("IN".into()) }),
    ]
}

#[test]
fn unsafe_or_missing_servers_are_refused() {
    let d = tempfile::tempdir().unwrap();
    let st = phone(d.path());
    let c = st.lock().unwrap().new_casualty(T, &me(), "d").unwrap();
    for (u, want) in [("http://ehr.example.mil/fhir", "https"), ("", "No server"), ("http://localhost:9/fhir", "No answer")] {
        let r = go_on(&st, "d", &Server { url: u.into(), ..Default::default() });
        assert!(!r.ok && r.message.contains(want), "{u}: {}", r.message);
    }
    let r = go_on(&st, "d", &Server { url: "https://x".into(), adapter: "simplr".into(), ..Default::default() });
    assert!(!r.ok && r.sent == 0);
    let r = run(&Job { store: &st, device: "d".into(), now: &|| T, go: &|| false }, &Server { url: "http://localhost:9".into(), ..Default::default() });
    assert!(r.message.contains("stopped"), "radio silence makes no request");
    assert_eq!(st.lock().unwrap().pending().unwrap(), vec![c], "nothing is lost");
}

#[test]
fn the_whole_trip() {
    let Some(s) = url() else { return };
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (pa, pb) = (phone(a.path()), phone(b.path()));
    let (da, db) = (uuid::Uuid::new_v4().to_string(), uuid::Uuid::new_v4().to_string());
    let c = pa.lock().unwrap().new_casualty(T, &me(), &da).unwrap();
    let events = care(&c, &da);
    let mut guess = ev(&c, &da, Body::PhotoFinding { photo: "p1".into(), text: "SECRET-GUESS".into() });
    (guess.method, guess.confirmed) = (Method::Photo, false);
    {
        let mut st = pa.lock().unwrap();
        st.append(&events, false).unwrap();
        st.append(&[guess], false).unwrap();
        st.add_photo(&c, &uuid::Uuid::new_v4().to_string(), T, &vec![0xAB; 300_000], &[1; 500]).unwrap();
    }
    let r = go_on(&pa, &da, &s);
    assert!(r.ok && r.kept_back.is_empty() && r.photos == 1, "{r:?}");
    assert!(pa.lock().unwrap().pending().unwrap().is_empty() && pa.lock().unwrap().unsent_photos().unwrap().is_empty());

    let cl = Client::connect(&s).unwrap();
    let pat = cl.find("Patient", &fhir::patient_id(&c)).unwrap().expect("patient on server");
    let tally = || ["Patient", "Encounter", "Procedure", "Condition", "Observation", "MedicationAdministration", "AllergyIntolerance", "DocumentReference", "Composition"]
        .map(|k| count(&cl, &if k == "Patient" { format!("Patient?identifier={}", enc(&format!("{SYS}|{}", fhir::patient_id(&c)))) } else { format!("{k}?patient={}", enc(&pat)) }));
    let first = tally();
    println!("on server: {first:?}");
    assert!(first[0] == 1 && first[1] == 1 && first[2] >= 1 && first[5] == 1 && first[7] == 2, "{first:?}");
    assert!(logs(&cl, &c).unwrap().iter().all(|e| !matches!(e.body, Body::PhotoFinding { .. })), "an unaccepted photo guess left the phone");

    // Sending again, as after a lost answer, adds nothing.
    let all = pa.lock().unwrap().events(&c).unwrap();
    let ids: Vec<&str> = all.iter().map(|e| e.id.as_str()).collect();
    cl.send(&fhir::bundle(&all, &ids, &[], &Ctx { device: da.clone(), ..Default::default() })).unwrap();
    assert_eq!(tally(), first, "a resend made duplicates");

    // A second medic continues from a handoff and both phones end with the same record.
    pb.lock().unwrap().merge(&all, false).unwrap();
    pb.lock().unwrap().append(&[ev(&c, &db, Body::Note { text: "from B".into() })], false).unwrap();
    assert!(go_on(&pb, &db, &s).ok);
    let r = go_on(&pa, &da, &s);
    assert!(r.ok && r.received == 1, "{r:?}");
    assert!(pa.lock().unwrap().events(&c).unwrap().iter().any(|e| e.body == Body::Note { text: "from B".into() }));

    // Undo after upload marks the server's copy as an error.
    let med = events.last().unwrap().id.clone();
    pa.lock().unwrap().append(&[ev(&c, &da, Body::Void { target: med })], false).unwrap();
    assert!(go_on(&pa, &da, &s).ok);
    assert_eq!(count(&cl, &format!("MedicationAdministration?patient={}&status=entered-in-error", enc(&pat))), 1);

    // Open records stay. A closed and proven one can be offloaded.
    assert_eq!(pa.lock().unwrap().offload(0, true).unwrap(), 0);
    pa.lock().unwrap().append(&[ev(&c, &da, Body::Closed)], false).unwrap();
    assert_eq!(pa.lock().unwrap().offload(0, true).unwrap(), 0, "not proven yet");
    assert!(go_on(&pa, &da, &s).ok);
    let (before, photo) = { let mut st = pa.lock().unwrap(); (st.events(&c).unwrap(), st.usage().unwrap().photos) };
    assert!(pa.lock().unwrap().offload(0, true).unwrap() > 300_000);

    // It comes back whole, photo included, and can be removed again.
    assert!(photo > 300_000 && pa.lock().unwrap().cards().unwrap().is_empty());
    let job = Job { store: &pa, device: da.clone(), now: &|| T + 9_000_000, go: &|| true };
    assert_eq!(restore(&job, &s, &c).unwrap(), 0);
    let mut st = pa.lock().unwrap();
    let by_id = |v: Vec<Event>| v.into_iter().map(|e| (e.id.clone(), e)).collect::<HashMap<_, _>>();
    let back = by_id(st.events(&c).unwrap());
    assert!(fhir::shareable(&before).iter().all(|e| back.get(&e.id) == Some(*e)), "the record changed on the way");
    assert!(st.usage().unwrap().photos > 300_000 && st.unsent_photos().unwrap().is_empty() && st.stubs().unwrap().is_empty());
    assert!(st.offload(0, true).unwrap() > 300_000);
}

#[test]
fn a_person_is_found_by_number_and_by_name() {
    let Some(s) = url() else { return };
    let c = Client::connect(&s).unwrap();
    let n = T as u64 % 1000 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 % 10_000_000_000;
    let last = format!("Test-Lookup{}", n % 1_000_000);
    let p = json!({"resourceType": "Patient", "identifier": [{"system": fhir::DOD_ID, "value": n.to_string()}], "name": [{"family": last, "given": ["Morgan"]}], "gender": "female"});
    assert!(c.call("POST", "Patient", Some(&p)).unwrap().0 < 300);
    let (_, v) = c.call("GET", &format!("Patient?identifier={}", enc(&format!("{}|{n}", fhir::DOD_ID))), None).unwrap();
    let a = json!({"resourceType": "AllergyIntolerance", "patient": {"reference": format!("Patient/{}", v["entry"][0]["resource"]["id"].as_str().unwrap())}, "code": {"text": "Penicillin"}});
    assert!(c.call("POST", "AllergyIntolerance", Some(&a)).unwrap().0 < 300);
    for q in [n.to_string(), format!("{last}, mor"), last.to_lowercase()] {
        let f = people(&s, &q).unwrap();
        assert!(f.len() == 1 && f[0].last.as_deref() == Some(last.to_uppercase().as_str()) && f[0].allergies.as_deref() == Some("Penicillin") && f[0].sex.as_deref() == Some("F"), "{q}: {f:?}");
    }
    assert!(people(&s, "nobody-has-this-name").unwrap().is_empty());
}

/// A server whose certificate comes from a private authority, as on military networks.
#[test]
fn a_private_authority_is_trusted_only_when_given() {
    use std::io::{Read, Write};
    let (ck, other) = (rcgen::KeyPair::generate().unwrap(), rcgen::KeyPair::generate().unwrap());
    let ca = |k: &rcgen::KeyPair| { let mut p = rcgen::CertificateParams::new(vec![]).unwrap(); p.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained); (p.self_signed(k).unwrap().pem(), p) };
    let ((ca_pem, cap), (wrong_pem, _)) = (ca(&ck), ca(&other));
    let sk = rcgen::KeyPair::generate().unwrap();
    let cert = rcgen::CertificateParams::new(vec!["localhost".into()]).unwrap().signed_by(&sk, &rcgen::Issuer::new(cap, &ck)).unwrap();
    let cfg = std::sync::Arc::new(rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![cert.der().clone()], rustls::pki_types::PrivateKeyDer::Pkcs8(sk.serialize_der().into())).unwrap());
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || for s in l.incoming() {
        let mut t = rustls::StreamOwned::new(rustls::ServerConnection::new(cfg.clone()).unwrap(), s.unwrap());
        let mut b = [0; 4096];
        if t.read(&mut b).is_ok() {
            let m = r#"{"resourceType":"CapabilityStatement","fhirVersion":"4.0.1","software":{"name":"Private"}}"#;
            let _ = write!(t, "HTTP/1.1 200 OK\r\nContent-Type: application/fhir+json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{m}", m.len());
            let _ = t.flush();
        }
    });
    let ask = |ca: &str| test(&Server { url: format!("https://localhost:{port}/fhir"), ca: ca.into(), ..Default::default() });
    for ca in ["", wrong_pem.as_str()] {
        let r = ask(ca);
        assert!(!r.ok && r.message.contains("not trusted"), "{}", r.message);
    }
    let r = ask(&ca_pem);
    assert!(r.ok && r.message == "Connected to Private.", "{}", r.message);
    assert!(ask("not a certificate").message.contains("No certificate"));
}

#[test]
fn a_server_without_transactions_gets_the_same_record() {
    let Some(s) = url() else { return };
    let d = tempfile::tempdir().unwrap();
    let st = phone(d.path());
    let dev = uuid::Uuid::new_v4().to_string();
    let c = st.lock().unwrap().new_casualty(T, &me(), &dev).unwrap();
    st.lock().unwrap().append(&care(&c, &dev), false).unwrap();
    let mut cl = Client::connect(&s).unwrap();
    cl.transaction = false;
    let all = st.lock().unwrap().events(&c).unwrap();
    let ids: Vec<&str> = all.iter().map(|e| e.id.as_str()).collect();
    let bundle = fhir::bundle(&all, &ids, &[], &Ctx { device: dev, ..Default::default() });
    assert_eq!(cl.send(&bundle).unwrap(), Vec::<String>::new());
    assert_eq!(cl.send(&bundle).unwrap(), Vec::<String>::new());
    let pat = cl.find("Patient", &fhir::patient_id(&c)).unwrap().unwrap();
    assert_eq!(count(&cl, &format!("MedicationAdministration?patient={}", enc(&pat))), 1);
    assert_eq!(logs(&cl, &c).unwrap().len(), all.len());
    cl.types.remove("Procedure");
    assert!(cl.send(&bundle).unwrap().iter().any(|k| k.contains("treatments")));
}

#[test]
fn a_download_resumes_and_a_changed_file_is_refused() {
    use std::io::{Read, Write};
    let data: Vec<u8> = (0..900_000u32).map(|i| (i % 251) as u8).collect();
    let sum: String = { use sha2::Digest; sha2::Sha256::digest(&data).iter().map(|x| format!("{x:02x}")).collect() };
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/m", l.local_addr().unwrap());
    let d2 = data.clone();
    std::thread::spawn(move || for (n, s) in l.incoming().enumerate() {
        let mut s = s.unwrap();
        let mut b = [0; 2048];
        let k = s.read(&mut b).unwrap();
        let q = String::from_utf8_lossy(&b[..k]).to_lowercase();
        let from: usize = q.split("bytes=").nth(1).unwrap().split('-').next().unwrap().parse().unwrap();
        let body = &d2[from..];
        let _ = write!(s, "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        // The first connection drops halfway.
        let _ = s.write_all(if n == 0 { &body[..400_000] } else { body });
    });
    let d = tempfile::tempdir().unwrap();
    let to = d.path().join("m.litertlm");
    assert!(fetch::fetch(&url, &to, data.len() as u64, &sum, &|_| true).is_err());
    assert!(!to.exists());
    let first = std::cell::Cell::new(u64::MAX);
    fetch::fetch(&url, &to, data.len() as u64, &sum, &|n| { first.set(first.get().min(n)); true }).unwrap();
    assert!(first.get() > 0, "started over instead of resuming");
    assert_eq!(std::fs::read(&to).unwrap(), data);
    std::fs::remove_file(&to).unwrap();
    assert!(matches!(fetch::fetch(&url, &to, data.len() as u64, &"0".repeat(64), &|_| true), Err(Fail::Refused(_))));
    assert!(!to.exists());
}

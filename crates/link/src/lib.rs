//! Handing casualties from one phone to another, with no network.
//!
//! The giver shows an offer. The receiver joins it in one of two ways:
//! * by reading the offer's QR code or NFC tag, which carries a random 256-bit secret, or
//! * by picking the phone from a list and typing the six digits on its screen. SPAKE2 turns
//!   those into a key, so someone listening learns nothing and each guess costs a connection.
//!
//! Either way both sides add fresh X25519 keys, so that a QR code photographed later opens
//! nothing. Everything after the first two messages is AES-256-GCM.
//!
//! This crate knows nothing about Bluetooth. A `Wire` moves the bytes.
mod secure;
pub use secure::{Secure, CHUNK};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use taccare_core::{Author, Event};
use zeroize::Zeroizing;

#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// The phones are too far apart, or one of them stopped.
    Lost,
    /// Wrong code, or someone in between.
    Wrong,
    /// The other side sent something that makes no sense.
    Garbled,
    /// This phone could not save or read a record.
    Store(String),
}
impl Fault {
    pub fn words(&self) -> String {
        match self {
            Fault::Lost => "The phones lost each other. Hold them close and try again.".into(),
            Fault::Wrong => "That code does not match. Check the other phone and try again.".into(),
            Fault::Garbled => "The other phone sent something this one cannot read. Update TacCare on both.".into(),
            Fault::Store(s) => s.clone(),
        }
    }
}
pub type Res<T> = Result<T, Fault>;

/// A two-way stream of bytes.
pub trait Wire {
    fn send(&mut self, data: &[u8]) -> Res<()>;
    /// At least one byte, at most `max`. `Lost` when the link closes or `wait` runs out.
    fn recv(&mut self, max: usize, wait: Duration) -> Res<Vec<u8>>;
}

/// What the giver's phone announces. Nothing in it names a person or a unit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Beacon {
    pub tag: u32,
    pub psm: u16,
    /// Shown on both screens so that people pick the right phone.
    pub number: u16,
}
impl Beacon {
    pub fn bytes(&self) -> [u8; 8] {
        let mut b = [0; 8];
        b[..4].copy_from_slice(&self.tag.to_be_bytes());
        b[4..6].copy_from_slice(&self.psm.to_be_bytes());
        b[6..].copy_from_slice(&self.number.to_be_bytes());
        b
    }
    pub fn read(b: &[u8]) -> Option<Beacon> {
        (b.len() == 8).then(|| Beacon { tag: u32::from_be_bytes([b[0], b[1], b[2], b[3]]), psm: u16::from_be_bytes([b[4], b[5]]), number: u16::from_be_bytes([b[6], b[7]]) })
    }
    /// "Phone 27"
    pub fn name(&self) -> String {
        format!("Phone {:02}", self.number)
    }
}

/// One showing of the hand-off screen.
pub struct Offer {
    pub beacon: Beacon,
    secret: Zeroizing<[u8; 32]>,
    code: Zeroizing<String>,
    /// Wrong codes so far. The code changes after three.
    misses: u8,
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    aws_lc_rs::rand::fill(&mut b).expect("the phone has no random numbers");
    b
}
fn digits() -> Zeroizing<String> {
    // Reject the top of the range, so that every code is equally likely.
    loop {
        let n = u32::from_be_bytes(random());
        if n < u32::MAX - u32::MAX % 1_000_000 {
            return Zeroizing::new(format!("{:06}", n % 1_000_000));
        }
    }
}

impl Offer {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Offer {
        let number = u16::from_be_bytes(random()) % 90 + 10;
        Offer { beacon: Beacon { tag: u32::from_be_bytes(random()), psm: 0, number }, secret: Zeroizing::new(random()), code: digits(), misses: 0 }
    }
    pub fn code(&self) -> &str {
        &self.code
    }
    /// The text of the QR code and the NFC tag.
    pub fn ticket(&self) -> String {
        format!("TC2/{}/{}", B64.encode(self.beacon.bytes()), B64.encode(*self.secret))
    }
    /// Call after a join with a wrong code. True when the code was changed.
    pub fn missed(&mut self) -> bool {
        self.misses += 1;
        if self.misses < 3 {
            return false;
        }
        (self.misses, self.code) = (0, digits());
        true
    }
    pub fn keys(&self) -> Keys {
        Keys { tag: self.beacon.tag, secret: self.secret.clone(), code: self.code.clone() }
    }
}

/// The giver's half of the secrets, for one connection.
pub struct Keys {
    tag: u32,
    secret: Zeroizing<[u8; 32]>,
    code: Zeroizing<String>,
}

/// How the receiver proves that it may have the record.
pub enum Pass {
    Ticket(Zeroizing<[u8; 32]>),
    Code(Zeroizing<String>),
}

/// Read a scanned QR code or NFC tag.
pub fn read_ticket(text: &str) -> Option<(Beacon, Pass)> {
    let (b, s) = text.trim().strip_prefix("TC2/")?.split_once('/')?;
    let s: [u8; 32] = B64.decode(s).ok()?.try_into().ok()?;
    Some((Beacon::read(&B64.decode(b).ok()?)?, Pass::Ticket(Zeroizing::new(s))))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhotoRef {
    pub casualty: String,
    pub id: String,
}

/// What goes across, in this order: Who, Records, Back, Photo..., End, End.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "m")]
pub enum Msg {
    /// The receiver says who is taking over. The giver answers the same way.
    Who { who: Author, device: String },
    /// All records first, so that they are safe before the slower photos.
    Records { records: Vec<Vec<Event>>, photos: Vec<PhotoRef> },
    /// Saved. Entries the receiver already had that the giver may not, and the photos wanted.
    Back { records: Vec<Vec<Event>>, want: Vec<String> },
    Photo { casualty: String, id: String, jpeg: String, thumb: String },
    End,
}

/// The phone's storage, as far as a hand-off needs it.
pub trait Shelf {
    fn me(&self) -> (Author, String);
    /// The records to give, with the handover to `to` written into each.
    fn records(&mut self, to: &Author) -> Res<Vec<Vec<Event>>>;
    /// The receiver has saved them. Write the handover into this phone's copy too.
    fn handed(&mut self, to: &Author) -> Res<()>;
    fn photos(&mut self) -> Res<Vec<PhotoRef>>;
    fn photo(&mut self, id: &str) -> Res<(Vec<u8>, Vec<u8>)>;
    fn has_photo(&mut self, id: &str) -> bool;
    /// Merge what arrived. Returns this phone's own version of the same casualties.
    fn save(&mut self, records: &[Vec<Event>]) -> Res<Vec<Vec<Event>>>;
    fn save_photo(&mut self, at: &PhotoRef, jpeg: &[u8], thumb: &[u8]) -> Res<()>;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// The other person is known and the records are on their way.
    Met(Author),
    /// The records are saved on the receiving phone.
    Records(usize),
    Photo(usize, usize),
    Done,
}

/// Give to one receiver. Returns who took over.
pub fn give(wire: &mut dyn Wire, keys: &Keys, shelf: &mut dyn Shelf, mut tell: impl FnMut(Stage)) -> Res<Author> {
    let mut s = Secure::host(wire, keys)?;
    let Msg::Who { who, .. } = s.recv()? else { return Err(Fault::Garbled) };
    let (me, device) = shelf.me();
    s.send(&Msg::Who { who: me, device })?;
    tell(Stage::Met(who.clone()));
    let records = shelf.records(&who)?;
    let photos = shelf.photos()?;
    let ids: Vec<String> = records.iter().filter_map(|r| r.first()).map(|e| e.casualty.clone()).collect();
    let n = records.len();
    s.send(&Msg::Records { records, photos: photos.clone() })?;
    let Msg::Back { records: back, want } = s.recv()? else { return Err(Fault::Garbled) };
    // The receiver has them now, whatever happens to the link from here on.
    shelf.handed(&who)?;
    // Only casualties that were given may come back with more. `save` merges; it never deletes.
    if !back.iter().flatten().all(|e| ids.contains(&e.casualty)) || back.iter().any(|r| r.is_empty() || r.iter().any(|e| e.casualty != r[0].casualty)) {
        return Err(Fault::Garbled);
    }
    if !back.is_empty() {
        shelf.save(&back)?;
    }
    tell(Stage::Records(n));
    let want: Vec<&PhotoRef> = photos.iter().filter(|p| want.contains(&p.id)).collect();
    for (i, p) in want.iter().enumerate() {
        // A photo that was moved to the server to free space is simply not here.
        if let Ok((j, t)) = shelf.photo(&p.id) {
            s.send(&Msg::Photo { casualty: p.casualty.clone(), id: p.id.clone(), jpeg: B64.encode(j), thumb: B64.encode(t) })?;
        }
        tell(Stage::Photo(i + 1, want.len()));
    }
    s.send(&Msg::End)?;
    let Msg::End = s.recv()? else { return Err(Fault::Garbled) };
    tell(Stage::Done);
    Ok(who)
}

/// Take from a giver. Returns the casualties received, newest record first saved.
pub fn take(wire: &mut dyn Wire, beacon: &Beacon, pass: &Pass, shelf: &mut dyn Shelf, mut tell: impl FnMut(Stage)) -> Res<Vec<String>> {
    let mut s = Secure::join(wire, beacon.tag, pass)?;
    let (me, device) = shelf.me();
    s.send(&Msg::Who { who: me, device })?;
    let Msg::Who { who, .. } = s.recv()? else { return Err(Fault::Garbled) };
    tell(Stage::Met(who));
    let Msg::Records { records, photos } = s.recv()? else { return Err(Fault::Garbled) };
    let ok = |r: &Vec<Event>| r.first().is_some_and(|f| r.iter().all(|e| e.casualty == f.casualty));
    if records.is_empty() || !records.iter().all(ok) {
        return Err(Fault::Garbled);
    }
    let ids: Vec<String> = records.iter().map(|r| r[0].casualty.clone()).collect();
    let mine = shelf.save(&records)?;
    // Send back only what the giver does not have.
    let sent: std::collections::HashSet<&str> = records.iter().flatten().map(|e| e.id.as_str()).collect();
    let extra: Vec<Vec<Event>> = mine.into_iter().filter(|r| r.first().is_some_and(|e| ids.contains(&e.casualty))).map(|r| r.into_iter().filter(|e| !sent.contains(e.id.as_str())).collect::<Vec<_>>()).filter(|r| !r.is_empty()).collect();
    let want: Vec<PhotoRef> = photos.into_iter().filter(|p| ids.contains(&p.casualty) && !shelf.has_photo(&p.id)).collect();
    s.send(&Msg::Back { records: extra, want: want.iter().map(|p| p.id.clone()).collect() })?;
    tell(Stage::Records(ids.len()));
    let mut n = 0;
    loop {
        match s.recv()? {
            Msg::Photo { casualty, id, jpeg, thumb } => {
                // Only photos that were asked for, and only for casualties in this hand-off.
                let at = PhotoRef { casualty, id };
                if !want.contains(&at) {
                    return Err(Fault::Garbled);
                }
                let un = |t: String| B64.decode(t).map_err(|_| Fault::Garbled);
                shelf.save_photo(&at, &un(jpeg)?, &un(thumb)?)?;
                n += 1;
                tell(Stage::Photo(n, want.len()));
            }
            Msg::End => break,
            _ => return Err(Fault::Garbled),
        }
    }
    s.send(&Msg::End)?;
    tell(Stage::Done);
    Ok(ids)
}

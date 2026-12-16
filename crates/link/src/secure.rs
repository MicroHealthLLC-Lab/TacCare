//! The encrypted channel.
use crate::{random, Fault, Keys, Msg, Pass, Res, Wire};
use aws_lc_rs::{aead, agreement, digest, hkdf};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::time::Duration;
use zeroize::Zeroizing;

/// Plain bytes in one sealed piece.
pub const CHUNK: usize = 16 * 1024;
/// A record with its photos' names, or one photo. Anything larger is refused.
const MOST: usize = 24 * 1024 * 1024;
const HELLO: Duration = Duration::from_secs(12);
const WAIT: Duration = Duration::from_secs(25);

pub struct Secure<'a> {
    wire: &'a mut dyn Wire,
    held: Vec<u8>,
    out: (aead::LessSafeKey, u64),
    inn: (aead::LessSafeKey, u64),
}

struct Len(usize);
impl hkdf::KeyType for Len {
    fn len(&self) -> usize {
        self.0
    }
}

fn exactly(wire: &mut dyn Wire, held: &mut Vec<u8>, n: usize, wait: Duration) -> Res<Vec<u8>> {
    while held.len() < n {
        let got = wire.recv((n - held.len()).max(4096), wait)?;
        if got.is_empty() {
            return Err(Fault::Lost);
        }
        held.extend(got);
    }
    Ok(held.drain(..n).collect())
}

fn pair() -> (agreement::EphemeralPrivateKey, Vec<u8>) {
    let k = agreement::EphemeralPrivateKey::generate(&agreement::X25519, &aws_lc_rs::rand::SystemRandom::new()).expect("the phone has no random numbers");
    let p = k.compute_public_key().expect("x25519").as_ref().to_vec();
    (k, p)
}

fn spake(code: &str, tag: u32) -> (Spake2<Ed25519Group>, Vec<u8>) {
    // Both sides are equal here: whoever knows the six digits may join.
    Spake2::<Ed25519Group>::start_symmetric(&Password::new(code.as_bytes()), &Identity::new(format!("taccare-handoff-2/{tag:08x}").as_bytes()))
}

/// Keys for the two directions and one to prove that both sides have them.
#[allow(clippy::type_complexity)]
fn derive(psk: &[u8], dh: &[u8], talk: &[u8]) -> Res<(aead::LessSafeKey, aead::LessSafeKey)> {
    let ikm = Zeroizing::new([psk, dh].concat());
    let h = digest::digest(&digest::SHA256, talk);
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, h.as_ref()).extract(&ikm);
    let key = |what: &[u8]| -> Res<aead::LessSafeKey> {
        let mut k = Zeroizing::new([0u8; 32]);
        prk.expand(&[what], Len(32)).and_then(|o| o.fill(&mut *k)).map_err(|_| Fault::Garbled)?;
        Ok(aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, &*k).map_err(|_| Fault::Garbled)?))
    };
    Ok((key(b"giver to receiver")?, key(b"receiver to giver")?))
}

const TICKET: u8 = 1;
const CODE: u8 = 2;

impl<'a> Secure<'a> {
    /// Receiver: kind, 32-byte key, 33-byte SPAKE2 message. Random bytes stand in for the
    /// last when a ticket is used, so that all hellos have one length.
    pub fn join(wire: &'a mut dyn Wire, tag: u32, pass: &Pass) -> Res<Secure<'a>> {
        let (k, public) = pair();
        let (kind, sp, msg) = match pass {
            Pass::Ticket(_) => (TICKET, None, random::<33>().to_vec()),
            Pass::Code(c) => {
                let (s, m) = spake(c, tag);
                (CODE, Some(s), m)
            }
        };
        let hello = [&[2u8, kind][..], &public, &msg].concat();
        wire.send(&hello)?;
        let mut held = vec![];
        let answer = exactly(wire, &mut held, 65, HELLO)?;
        let psk = match (pass, sp) {
            (Pass::Code(_), Some(s)) => Zeroizing::new(s.finish(&answer[32..]).map_err(|_| Fault::Wrong)?),
            (Pass::Ticket(t), _) => Zeroizing::new(t.to_vec()),
            _ => return Err(Fault::Garbled),
        };
        let talk = [&tag.to_be_bytes()[..], &hello, &answer].concat();
        let (inn, out) = agree(k, &answer[..32], &psk, &talk)?;
        let mut s = Secure { wire, held, out: (out, 0), inn: (inn, 0) };
        // Prove the key both ways before anything else is said.
        s.seal(b"ready", true)?;
        // A giver that could not read that hangs up, so a lost link here means a wrong code.
        s.check().map_err(|e| if matches!(pass, Pass::Code(_)) { Fault::Wrong } else { e })?;
        Ok(s)
    }

    pub fn host(wire: &'a mut dyn Wire, keys: &Keys) -> Res<Secure<'a>> {
        let mut held = vec![];
        let hello = exactly(wire, &mut held, 67, HELLO)?;
        if hello[0] != 2 {
            return Err(Fault::Garbled);
        }
        let (k, public) = pair();
        let (psk, msg) = match hello[1] {
            TICKET => (Zeroizing::new(keys.secret.to_vec()), random::<33>().to_vec()),
            CODE => {
                let (s, m) = spake(&keys.code, keys.tag);
                (Zeroizing::new(s.finish(&hello[34..]).map_err(|_| Fault::Wrong)?), m)
            }
            _ => return Err(Fault::Garbled),
        };
        let answer = [&public[..], &msg].concat();
        wire.send(&answer)?;
        let talk = [&keys.tag.to_be_bytes()[..], &hello, &answer].concat();
        let (out, inn) = agree(k, &hello[2..34], &psk, &talk)?;
        let mut s = Secure { wire, held, out: (out, 0), inn: (inn, 0) };
        s.check()?;
        s.seal(b"ready", true)?;
        Ok(s)
    }

    fn check(&mut self) -> Res<()> {
        // With the wrong key the other side hangs up or sends what does not open.
        match self.open() {
            Ok((b, true)) if b == b"ready" => Ok(()),
            Ok(_) => Err(Fault::Garbled),
            Err(e) => Err(e),
        }
    }

    fn seal(&mut self, plain: &[u8], last: bool) -> Res<()> {
        let mut b = Vec::with_capacity(plain.len() + 17);
        b.push(u8::from(last));
        b.extend_from_slice(plain);
        let head = ((b.len() + 16) as u32).to_be_bytes();
        self.out.0.seal_in_place_append_tag(nonce(self.out.1), aead::Aad::from(head), &mut b).map_err(|_| Fault::Garbled)?;
        self.out.1 += 1;
        self.wire.send(&[&head[..], &b].concat())
    }

    fn open(&mut self) -> Res<(Vec<u8>, bool)> {
        let head = exactly(self.wire, &mut self.held, 4, WAIT)?;
        let head = [head[0], head[1], head[2], head[3]];
        let n = u32::from_be_bytes(head) as usize;
        if !(17..=CHUNK + 17).contains(&n) {
            return Err(Fault::Garbled);
        }
        let mut b = exactly(self.wire, &mut self.held, n, WAIT)?;
        let p = self.inn.0.open_in_place(nonce(self.inn.1), aead::Aad::from(head), &mut b).map_err(|_| Fault::Wrong)?;
        self.inn.1 += 1;
        Ok((p[1..].to_vec(), p[0] == 1))
    }

    pub fn send(&mut self, m: &Msg) -> Res<()> {
        let raw = Zeroizing::new(serde_json::to_vec(m).map_err(|_| Fault::Garbled)?);
        let z = miniz_oxide::deflate::compress_to_vec(&raw, 6);
        let n = z.chunks(CHUNK).count();
        for (i, c) in z.chunks(CHUNK).enumerate() {
            self.seal(c, i + 1 == n)?;
        }
        Ok(())
    }

    pub fn recv(&mut self) -> Res<Msg> {
        let mut z = vec![];
        loop {
            let (b, last) = self.open()?;
            z.extend(b);
            if z.len() > MOST {
                return Err(Fault::Garbled);
            }
            if last {
                break;
            }
        }
        let raw = Zeroizing::new(miniz_oxide::inflate::decompress_to_vec_with_limit(&z, MOST).map_err(|_| Fault::Garbled)?);
        serde_json::from_slice(&raw).map_err(|_| Fault::Garbled)
    }
}

fn nonce(n: u64) -> aead::Nonce {
    let mut b = [0; 12];
    b[4..].copy_from_slice(&n.to_be_bytes());
    aead::Nonce::assume_unique_for_key(b)
}

fn agree(k: agreement::EphemeralPrivateKey, theirs: &[u8], psk: &[u8], talk: &[u8]) -> Res<(aead::LessSafeKey, aead::LessSafeKey)> {
    agreement::agree_ephemeral(k, &agreement::UnparsedPublicKey::new(&agreement::X25519, theirs), Fault::Garbled, |dh| derive(psk, dh, talk))
}

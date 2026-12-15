//! Thin, misuse-resistant wrappers over aws-lc-rs. Every ciphertext is
//! nonce (12) + AES-256-GCM output, and is bound to a context string.
use aws_lc_rs::{aead, agreement, hkdf, pbkdf2, rand, rand::SecureRandom};
use std::num::NonZeroU32;
use zeroize::Zeroizing;

pub type Key = Zeroizing<[u8; 32]>;
#[derive(Debug, PartialEq)]
pub struct Bad;

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    rand::SystemRandom::new().fill(&mut b).expect("system random source");
    b
}
pub fn new_key() -> Key {
    Zeroizing::new(random())
}

pub fn seal(key: &[u8; 32], context: &str, plain: &[u8]) -> Vec<u8> {
    let k = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, key).expect("key length"));
    let nonce: [u8; 12] = random();
    let mut buf = plain.to_vec();
    k.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(nonce), aead::Aad::from(context.as_bytes()), &mut buf).expect("seal");
    let mut out = nonce.to_vec();
    out.append(&mut buf);
    out
}

pub fn open(key: &[u8; 32], context: &str, data: &[u8]) -> Result<Zeroizing<Vec<u8>>, Bad> {
    if data.len() < 28 {
        return Err(Bad);
    }
    let k = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, key).map_err(|_| Bad)?);
    let mut buf = Zeroizing::new(data[12..].to_vec());
    let n = k.open_in_place(aead::Nonce::try_assume_unique_for_key(&data[..12]).map_err(|_| Bad)?, aead::Aad::from(context.as_bytes()), &mut buf).map_err(|_| Bad)?.len();
    buf.truncate(n);
    Ok(buf)
}

pub fn open_key(key: &[u8; 32], context: &str, data: &[u8]) -> Result<Key, Bad> {
    let p = open(key, context, data)?;
    Ok(Zeroizing::new(p.as_slice().try_into().map_err(|_| Bad)?))
}

pub fn pin_key(pin: &str, salt: &[u8], rounds: u32) -> Key {
    let mut out = Zeroizing::new([0u8; 32]);
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, NonZeroU32::new(rounds).expect("rounds"), salt, pin.as_bytes(), &mut *out);
    out
}

fn kdf(shared: &[u8], salt: &[u8], info: &[u8]) -> Key {
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(shared);
    let mut out = Zeroizing::new([0u8; 32]);
    prk.expand(&[info], hkdf::HKDF_SHA256).and_then(|o| o.fill(&mut *out)).expect("hkdf length");
    out
}

/// A key pair whose private half is only readable when unlocked: (private DER, public).
pub fn box_keys() -> (Zeroizing<Vec<u8>>, Vec<u8>) {
    use aws_lc_rs::encoding::{AsDer, EcPrivateKeyRfc5915Der};
    let k = agreement::PrivateKey::generate(&agreement::ECDH_P256).expect("key generation");
    let der: EcPrivateKeyRfc5915Der = k.as_der().expect("der");
    (Zeroizing::new(der.as_ref().to_vec()), k.compute_public_key().expect("public key").as_ref().to_vec())
}

/// Encrypt to the public key. The caller cannot read the result back.
pub fn box_seal(public: &[u8], context: &str, plain: &[u8]) -> Result<Vec<u8>, Bad> {
    let eph = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rand::SystemRandom::new()).map_err(|_| Bad)?;
    let epub = eph.compute_public_key().map_err(|_| Bad)?.as_ref().to_vec();
    let k = agreement::agree_ephemeral(eph, agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, public), Bad, |s| Ok(kdf(s, &epub, b"taccare box 1")))?;
    let mut out = vec![epub.len() as u8];
    out.extend(&epub);
    out.extend(seal(&k, context, plain));
    Ok(out)
}

pub fn box_open(private_der: &[u8], context: &str, data: &[u8]) -> Result<Zeroizing<Vec<u8>>, Bad> {
    let n = *data.first().ok_or(Bad)? as usize;
    let (epub, rest) = (data.get(1..1 + n).ok_or(Bad)?, data.get(1 + n..).ok_or(Bad)?);
    let k = agreement::PrivateKey::from_private_key_der(&agreement::ECDH_P256, private_der).map_err(|_| Bad)?;
    let key = agreement::agree(&k, agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, epub), Bad, |s| Ok(kdf(s, epub, b"taccare box 1")))?;
    open(&key, context, rest)
}

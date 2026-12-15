//! Fetches a large model file. Picks up where it stopped, and refuses a changed file.
use crate::Fail;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

fn hash(path: &Path) -> std::io::Result<String> {
    let (mut h, mut f, mut b) = (Sha256::new(), File::open(path)?, vec![0u8; 1 << 20]);
    loop {
        match f.read(&mut b)? {
            0 => return Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect()),
            n => h.update(&b[..n]),
        }
    }
}

/// `step` is called with bytes so far, and stops the download by returning false.
pub fn fetch(url: &str, to: &Path, size: u64, sha256: &str, step: &dyn Fn(u64) -> bool) -> Result<(), Fail> {
    let full = |_| Fail::Store("There is not enough space on this phone.".into());
    if let Some(d) = to.parent() {
        fs::create_dir_all(d).map_err(full)?;
    }
    let part = to.with_extension("part");
    let mut have = fs::metadata(&part).map_or(0, |m| m.len());
    if have > size {
        let _ = fs::remove_file(&part);
        have = 0;
    }
    if have < size {
        let http: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).https_only(url.starts_with("https://")).timeout_connect(Some(Duration::from_secs(15))).timeout_recv_response(Some(Duration::from_secs(30))).user_agent("TacCare").build().into();
        let mut r = http.get(url).header("Range", format!("bytes={have}-")).call().map_err(|_| Fail::Offline)?;
        let append = r.status().as_u16() == 206;
        if !append && r.status().as_u16() != 200 {
            return Err(Fail::Refused("The model could not be downloaded.".into()));
        }
        if !append {
            have = 0;
        }
        let mut out = OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(&part).map_err(full)?;
        let (mut body, mut b) = (r.body_mut().as_reader(), vec![0u8; 1 << 18]);
        while have < size {
            if !step(have) {
                return Err(Fail::Stopped);
            }
            match body.read(&mut b).map_err(|_| Fail::Offline)? {
                0 => return Err(Fail::Offline),
                n => {
                    out.write_all(&b[..n]).map_err(full)?;
                    have += n as u64;
                }
            }
        }
        out.sync_all().map_err(full)?;
    }
    if hash(&part).map_err(full)? != sha256 {
        let _ = fs::remove_file(&part);
        return Err(Fail::Refused("The download was damaged and has been deleted. Try again.".into()));
    }
    fs::rename(&part, to).map_err(full)
}

//! Fetching lists and files. Everything has a size limit taken from the signed list, so a server can't fill the disk
//! or memory, and every address is resolved against the list's own folder.

use crate::{Error, Result};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

pub(crate) struct Net {
    agent: ureq::Agent,
    install_id: String,
    auth: Option<String>,
}

/// The largest list accepted.
const MAX_LIST: u64 = 1 << 20;

impl Net {
    // ring builds everywhere without extra tools; post-quantum key exchange isn't needed to fetch signed files
    #[allow(deprecated)]
    pub fn new(user_agent: &str, install_id: &str, bearer: Option<&str>) -> Net {
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let agent = ureq::Agent::config_builder()
            .tls_config(tls)
            .user_agent(user_agent)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_body(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        Net { agent, install_id: install_id.to_string(), auth: bearer.map(|t| format!("Bearer {t}")) }
    }

    fn get(&self, url: &str) -> Result<ureq::http::Response<ureq::Body>> {
        let mut req = self.agent.get(url).header("x-install-id", &self.install_id);
        if let Some(a) = &self.auth {
            req = req.header("authorization", a);
        }
        let res = req
            .call()
            .map_err(|e| Error::Net(format!("Could not reach the update server ({e}).")))?;
        match res.status().as_u16() {
            200 => Ok(res),
            401 | 403 => Err(Error::Net("Sign in again to get updates.".into())),
            404 => Err(Error::Net("The update server has nothing for this app yet.".into())),
            code => Err(Error::Net(format!("The update server answered {code}."))),
        }
    }

    /// A small file (a list) into memory.
    pub fn bytes(&self, url: &str) -> Result<Vec<u8>> {
        self.bytes_max(url, MAX_LIST)
    }

    /// A file of at most `max` bytes into memory.
    pub fn bytes_max(&self, url: &str, max: u64) -> Result<Vec<u8>> {
        let res = self.get(url)?;
        let mut out = Vec::new();
        res.into_body()
            .into_reader()
            .take(max + 1)
            .read_to_end(&mut out)
            .map_err(|e| Error::Net(format!("The download was interrupted ({e}).")))?;
        if out.len() as u64 > max {
            return Err(Error::Refused("A download was far too big, so it was refused.".into()));
        }
        Ok(out)
    }

    /// A file of `size` bytes to `dest`. Refuses anything longer; `progress` gets the bytes as they arrive.
    pub fn file(&self, url: &str, dest: &Path, size: u64, progress: &mut dyn FnMut(u64)) -> Result<()> {
        let res = self.get(url)?;
        let mut body = res.into_body().into_reader().take(size + 1);
        let mut out = std::fs::File::create(dest)?;
        let mut buf = vec![0u8; 1 << 16];
        let mut got = 0u64;
        loop {
            let n = body.read(&mut buf).map_err(|e| Error::Net(format!("The download was interrupted ({e}).")))?;
            if n == 0 {
                break;
            }
            got += n as u64;
            if got > size {
                return Err(Error::Refused("A download was bigger than the signed list says, so it was refused.".into()));
            }
            out.write_all(&buf[..n])?;
            progress(n as u64);
        }
        out.flush()?;
        if got != size {
            return Err(Error::Refused("A download was not the size the signed list says, so it was refused.".into()));
        }
        Ok(())
    }

    /// Sends a short report (best effort: failures are ignored).
    pub fn report(&self, url: &str, body: &serde_json::Value) {
        let mut req = self.agent.post(url).header("x-install-id", &self.install_id).header("content-type", "application/json");
        if let Some(a) = &self.auth {
            req = req.header("authorization", a);
        }
        let _ = req.send(body.to_string().as_bytes());
    }
}

/// `rel` resolved against the folder `base` (which ends in `/`). Absolute https addresses are used as they are.
pub(crate) fn join(base: &str, rel: &str) -> String {
    if rel.starts_with("https://") {
        rel.to_string()
    } else {
        format!("{base}{rel}")
    }
}

/// Only https, except for this computer itself (for tests and local servers).
pub(crate) fn base_ok(base: &str) -> bool {
    base.ends_with('/')
        && (base.starts_with("https://") || base.starts_with("http://127.0.0.1:") || base.starts_with("http://localhost:"))
}

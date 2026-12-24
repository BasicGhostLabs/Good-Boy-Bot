//! A song streamed from the web, as a plain reader for AudioHowl's decoder (which reads on its own thread).
//!
//! A download task fetches the song and hands it over a little at a time. When the connection drops or stalls, it
//! connects again and carries on from where it was, so a short drop is covered by the sound decoded ahead. Long
//! songs are fetched in pieces (the way yt-dlp does), which keeps sites from slowing one long download down.

use std::io::{Error, ErrorKind, Read};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, TrySendError};
use std::time::Duration;

/// How much is fetched at a time when the site allows it.
const PIECE: u64 = 8 << 20;
/// A connection that sends nothing for this long is dropped and made again.
const STALL: Duration = Duration::from_secs(8);
/// Times in a row a connection is made again before the song is given up on.
const TRIES: u32 = 6;
/// The reader gives up when nothing has come for this long (the download task has stopped trying by then).
const GIVE_UP: Duration = Duration::from_secs(90);

pub struct HttpReader {
    // in a lock only so the reader can be handed between threads (the decoder's reader must be); never contended
    rx: std::sync::Mutex<Receiver<Result<bytes::Bytes, String>>>,
    buf: bytes::Bytes,
}

impl HttpReader {
    /// Starts fetching. `live` is for radio: it never ends, can't be fetched in pieces and picks up at "now".
    pub fn open(web: reqwest::Client, url: String, headers: reqwest::header::HeaderMap, live: bool) -> HttpReader {
        // about 1 MB in flight between the download and the decoder
        let (tx, rx) = sync_channel(64);
        tokio::spawn(async move {
            if let Err(why) = fetch(&web, &url, &headers, live, &tx).await {
                let _ = tx.try_send(Err(why));
            }
        });
        HttpReader { rx: std::sync::Mutex::new(rx), buf: bytes::Bytes::new() }
    }
}

impl Read for HttpReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.buf.is_empty() {
            let got = self.rx.get_mut().unwrap_or_else(|p| p.into_inner()).recv_timeout(GIVE_UP);
            match got {
                Ok(Ok(b)) => self.buf = b,
                Ok(Err(why)) => return Err(Error::other(why)),
                Err(RecvTimeoutError::Disconnected) => return Ok(0),
                Err(RecvTimeoutError::Timeout) => {
                    return Err(Error::new(ErrorKind::TimedOut, "the song stopped arriving"))
                }
            }
        }
        let n = out.len().min(self.buf.len());
        out[..n].copy_from_slice(&self.buf.split_to(n));
        Ok(n)
    }
}

/// What the song's address says its kind is, so the decoder knows what to expect.
pub fn kind_of(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    // YouTube's audio addresses carry their kind in the query
    if lower.contains("mime=audio%2fwebm") {
        return Some("webm".into());
    }
    if lower.contains("mime=audio%2fmp4") {
        return Some("m4a".into());
    }
    let path = lower.split(['?', '#']).next().unwrap_or("");
    let ext = path.rsplit_once('/').map_or(path, |(_, f)| f).rsplit_once('.')?.1;
    matches!(ext, "mp3" | "m4a" | "mp4" | "aac" | "ogg" | "oga" | "opus" | "webm" | "mka" | "flac" | "wav")
        .then(|| ext.to_string())
}

/// Sends one piece, waiting while the decoder is full. False once the reader is gone (the song was stopped).
async fn hand_over(tx: &std::sync::mpsc::SyncSender<Result<bytes::Bytes, String>>, mut b: bytes::Bytes) -> bool {
    loop {
        match tx.try_send(Ok(b)) {
            Ok(()) => return true,
            Err(TrySendError::Disconnected(_)) => return false,
            Err(TrySendError::Full(Ok(back))) => {
                b = back;
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            Err(TrySendError::Full(Err(_))) => return false,
        }
    }
}

async fn fetch(
    web: &reqwest::Client,
    url: &str,
    headers: &reqwest::header::HeaderMap,
    live: bool,
    tx: &std::sync::mpsc::SyncSender<Result<bytes::Bytes, String>>,
) -> Result<(), String> {
    let mut got: u64 = 0;
    let mut total: Option<u64> = None;
    let mut tries = 0u32;
    // the site said it can't send pieces, so the whole song comes in one go
    let mut whole = live;
    loop {
        if total.is_some_and(|t| got >= t) {
            return Ok(());
        }
        let mut req = web.get(url).headers(headers.clone());
        if !whole {
            req = req.header(reqwest::header::RANGE, format!("bytes={got}-{}", got + PIECE - 1));
        }
        let sent = tokio::time::timeout(Duration::from_secs(20), req.send()).await;
        let mut r = match sent {
            Ok(Ok(r)) if r.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && got > 0 => return Ok(()),
            Ok(Ok(r)) if r.status().is_success() => r,
            Ok(Ok(r)) if got == 0 && tries == 0 => return Err(format!("the song's site answered {}", r.status())),
            other => {
                tries += 1;
                if tries > TRIES {
                    return Err(match other {
                        Ok(Ok(r)) => format!("the song's site answered {}", r.status()),
                        _ => "the song could not be reached".into(),
                    });
                }
                tokio::time::sleep(Duration::from_millis(500 << (tries - 1).min(3))).await;
                continue;
            }
        };
        // a piece was asked for, but the whole song came: skip what was already played
        let mut skip = 0u64;
        if !whole {
            if r.status() == reqwest::StatusCode::PARTIAL_CONTENT {
                total = total.or_else(|| {
                    r.headers()
                        .get(reqwest::header::CONTENT_RANGE)
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.rsplit_once('/'))
                        .and_then(|(_, t)| t.trim().parse().ok())
                });
            } else {
                whole = true;
                skip = got;
                total = r.content_length();
            }
        } else if !live && got > 0 {
            skip = got;
        }
        let mut piece_ended = false;
        loop {
            match tokio::time::timeout(STALL, r.chunk()).await {
                Ok(Ok(Some(mut c))) => {
                    tries = 0;
                    if skip > 0 {
                        let n = skip.min(c.len() as u64);
                        skip -= n;
                        let _ = c.split_to(n as usize);
                        if c.is_empty() {
                            continue;
                        }
                    }
                    got += c.len() as u64;
                    if !hand_over(tx, c).await {
                        return Ok(());
                    }
                }
                // this piece is done (or, when fetched whole, the song is)
                Ok(Ok(None)) => {
                    piece_ended = true;
                    break;
                }
                // dropped or stalled: connect again
                _ => break,
            }
        }
        if piece_ended && (whole && !live) {
            return Ok(());
        }
        if piece_ended && !whole && total.is_none() {
            // the site gave no total: carry on until it says there is no more
            continue;
        }
        if !piece_ended {
            tries += 1;
            if tries > TRIES {
                return Err("the song stopped arriving".into());
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use std::net::TcpListener;

    /// A tiny web server for one song. It sends pieces when asked, and drops the first connection halfway.
    fn server(data: Vec<u8>, ranges: bool, drop_once_at: Option<usize>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut dropped = false;
            for conn in l.incoming().flatten() {
                let mut conn = conn;
                let mut req = [0u8; 2048];
                let n = std::io::Read::read(&mut conn, &mut req).unwrap_or(0);
                let req = String::from_utf8_lossy(&req[..n]).to_string();
                let range = req
                    .lines()
                    .find_map(|l| l.to_ascii_lowercase().strip_prefix("range: bytes=").map(str::to_string))
                    .and_then(|r| {
                        let (a, b) = r.trim().split_once('-')?;
                        Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()))
                    });
                let (from, to, status) = match range {
                    Some((a, b)) if ranges => {
                        if a >= data.len() {
                            let _ = conn.write_all(b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\n\r\n");
                            continue;
                        }
                        (a, b.map_or(data.len(), |b| (b + 1).min(data.len())), "206 Partial Content")
                    }
                    _ => (0, data.len(), "200 OK"),
                };
                let body = &data[from..to];
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{}\r\nConnection: close\r\n\r\n",
                    body.len(),
                    to.saturating_sub(1),
                    data.len()
                );
                let _ = conn.write_all(head.as_bytes());
                match drop_once_at {
                    Some(at) if !dropped && body.len() > at => {
                        dropped = true;
                        let _ = conn.write_all(&body[..at]);
                        // the connection just goes away
                    }
                    _ => {
                        let _ = conn.write_all(body);
                    }
                }
            }
        });
        format!("http://{addr}/song.mp3")
    }

    fn read_all(url: String) -> Result<Vec<u8>, String> {
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().worker_threads(1).build().unwrap();
        let reader = rt.block_on(async { HttpReader::open(reqwest::Client::new(), url, Default::default(), false) });
        let done = std::thread::spawn(move || {
            let mut r = reader;
            let mut all = Vec::new();
            r.read_to_end(&mut all).map(|_| all).map_err(|e| e.to_string())
        });
        let out = done.join().unwrap();
        drop(rt);
        out
    }

    fn song(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 31 % 251) as u8).collect()
    }

    #[test]
    fn a_song_comes_through_whole_in_pieces() {
        let data = song(20 << 20);
        assert_eq!(read_all(server(data.clone(), true, None)).unwrap(), data);
    }
    #[test]
    fn a_site_that_cant_send_pieces_still_works() {
        let data = song(3 << 20);
        assert_eq!(read_all(server(data.clone(), false, None)).unwrap(), data);
    }
    #[test]
    fn a_dropped_connection_carries_on_where_it_was() {
        let data = song(12 << 20);
        assert_eq!(read_all(server(data.clone(), true, Some(1 << 20))).unwrap(), data);
        // and on a site with no pieces, the part already played is skipped
        let data = song(3 << 20);
        assert_eq!(read_all(server(data.clone(), false, Some(1 << 20))).unwrap(), data);
    }
    #[test]
    fn a_missing_song_says_so() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut c in l.incoming().flatten() {
                let mut b = [0u8; 1024];
                let _ = std::io::Read::read(&mut c, &mut b);
                let _ = c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });
        let e = read_all(format!("http://{addr}/gone.mp3")).unwrap_err();
        assert!(e.contains("404"), "{e}");
    }
    #[test]
    fn song_kinds_are_read_from_their_addresses() {
        assert_eq!(kind_of("https://x.googlevideo.com/videoplayback?mime=audio%2Fwebm&x=1").as_deref(), Some("webm"));
        assert_eq!(kind_of("https://x.googlevideo.com/videoplayback?mime=audio%2Fmp4").as_deref(), Some("m4a"));
        assert_eq!(kind_of("https://example.com/a/b/song.MP3?token=1").as_deref(), Some("mp3"));
        assert_eq!(kind_of("https://example.com/stream"), None);
        assert_eq!(kind_of("https://example.com/v1.2/stream"), None);
    }
}

//! Minecraft's RCON: log in with the server's password, send one command.
//! A packet is: length (i32, little end first), request id, type, the text, then two zero bytes.

use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const LOGIN: i32 = 3;
const COMMAND: i32 = 2;

fn packet(id: i32, kind: i32, body: &str) -> Vec<u8> {
    let mut p = Vec::with_capacity(body.len() + 14);
    p.extend_from_slice(&((body.len() + 10) as i32).to_le_bytes());
    p.extend_from_slice(&id.to_le_bytes());
    p.extend_from_slice(&kind.to_le_bytes());
    p.extend_from_slice(body.as_bytes());
    p.extend_from_slice(&[0, 0]);
    p
}
async fn read(s: &mut TcpStream) -> Result<(i32, String), String> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len).await.map_err(|e| e.to_string())?;
    let len = i32::from_le_bytes(len);
    if !(10..=4110).contains(&len) {
        return Err("The server sent something that isn't RCON.".into());
    }
    let mut rest = vec![0u8; len as usize];
    s.read_exact(&mut rest).await.map_err(|e| e.to_string())?;
    let id = i32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]);
    Ok((id, String::from_utf8_lossy(&rest[8..rest.len() - 2]).into_owned()))
}
/// Sends one command and gives the server's answer.
pub async fn run(address: &str, password: &str, command: &str) -> Result<String, String> {
    let address = if address.contains(':') { address.to_string() } else { format!("{address}:25575") };
    let work = async {
        let mut s = TcpStream::connect(&address).await.map_err(|e| format!("I couldn't reach the server's RCON at {address} ({e}). Check enable-rcon=true and rcon.port in server.properties."))?;
        s.write_all(&packet(1, LOGIN, password)).await.map_err(|e| e.to_string())?;
        // some servers send an empty answer before the login result
        let mut who = read(&mut s).await?;
        if who.0 != -1 && who.0 != 1 {
            who = read(&mut s).await?;
        }
        if who.0 == -1 {
            return Err("The RCON password is wrong (rcon.password in server.properties).".to_string());
        }
        s.write_all(&packet(2, COMMAND, command)).await.map_err(|e| e.to_string())?;
        Ok(read(&mut s).await?.1)
    };
    tokio::time::timeout(Duration::from_secs(6), work)
        .await
        .map_err(|_| format!("The server at {address} didn't answer."))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packet_shape() {
        let p = packet(7, COMMAND, "list");
        assert_eq!(&p[..4], &14i32.to_le_bytes());
        assert_eq!(&p[4..8], &7i32.to_le_bytes());
        assert_eq!(&p[12..16], b"list");
        assert_eq!(&p[16..], &[0, 0]);
    }
    #[tokio::test]
    async fn talks_to_a_server() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let (id, pw) = read(&mut s).await.unwrap();
            s.write_all(&packet(if pw == "secret" { id } else { -1 }, 2, "")).await.unwrap();
            let (id, cmd) = read(&mut s).await.unwrap();
            s.write_all(&packet(id, 0, &format!("ran {cmd}"))).await.unwrap();
        });
        assert_eq!(run(&addr, "secret", "say hi").await.unwrap(), "ran say hi");
    }
}

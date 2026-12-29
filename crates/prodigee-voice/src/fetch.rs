//! Brings the network to this computer, only when the person asks for it.

use crate::weights::shrink;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const FROM: &str = "https://huggingface.co/Soul-AILab/SoulX-Singer/resolve/6a2191717ed90cc1e33e10a34f40b4f4952261a0/model-mf.pt";
const SUM: &str = "99a8e26efce24b75bca9dcebe3455841d478643da7da0290a903c3cca5fa5d61";
/// What comes, and what stays in this computer.
pub const COMES: u64 = 2_822_276_153;
pub const STAYS: u64 = 972_160_976;

/// Where the network is kept.
pub fn place() -> Option<PathBuf> {
    Some(prodigee_core::voice::folder()?.join("singers.net"))
}

/// It is in this computer.
pub fn here() -> bool {
    place().is_some_and(|p| p.exists())
}

pub fn forget() -> Result<(), String> {
    place().map_or(Ok(()), |p| std::fs::remove_file(p)).map_err(|e| e.to_string())
}

/// Brings it and makes it small. `go_on` is told how much is done, from 0 to 1, and
/// says whether to go on. What had come when it stopped is not asked for again.
pub fn fetch(go_on: &(dyn Fn(f32) -> bool + Sync)) -> Result<(), String> {
    let to = place().ok_or("there is no folder for it")?;
    let folder = to.parent().ok_or("there is no folder for it")?;
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let part = to.with_extension("part");
    bring(FROM, &part, COMES, &|x| go_on(x * 0.93))?;
    if sum(&part, &|x| go_on(0.93 + x * 0.03))? != SUM {
        let _ = std::fs::remove_file(&part);
        return Err("what came is not what it should be: try again".into());
    }
    shrink(&part, &to, &|x| go_on(0.96 + x * 0.04))?;
    let _ = std::fs::remove_file(&part);
    Ok(())
}

fn sum(file: &Path, go_on: &dyn Fn(f32) -> bool) -> Result<String, String> {
    let mut file = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let (mut hash, mut some, mut had) = (Sha256::new(), vec![0; 1 << 22], 0);
    loop {
        let n = file.read(&mut some).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        hash.update(&some[..n]);
        had += n as u64;
        if !go_on(had as f32 / COMES as f32) {
            return Err("it was stopped".into());
        }
    }
}

fn bring(from: &str, to: &Path, size: u64, go_on: &(dyn Fn(f32) -> bool + Sync)) -> Result<(), String> {
    let why = |e: std::io::Error| format!("it cannot be kept: {e}");
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(to).map_err(why)?;
    let mut had = file.seek(SeekFrom::End(0)).map_err(why)?;
    if had > size {
        file.set_len(0).map_err(why)?;
        had = 0;
    }
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(20)).read_timeout(Duration::from_secs(60)).user_agent("prodigee").build().map_err(|e| e.to_string())?;
        // the net fails now and then: from where it was
        let mut fails = 0;
        while had < size {
            let before = had;
            let said = async {
                let mut answer = client.get(from).header("Range", format!("bytes={had}-")).send().await.map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string())?;
                if had > 0 && answer.status().as_u16() != 206 {
                    file.set_len(0).map_err(why)?;
                    had = 0;
                }
                while let Some(some) = answer.chunk().await.map_err(|e| e.to_string())? {
                    file.write_all(&some).map_err(why)?;
                    had += some.len() as u64;
                    if !go_on(had as f32 / size as f32) {
                        return Ok(false);
                    }
                }
                Ok::<bool, String>(true)
            }.await;
            match said {
                Ok(true) => {}
                Ok(false) => return Err("it was stopped".to_string()),
                Err(e) if fails >= 4 => return Err(format!("it did not come: {e}")),
                Err(_) => tokio::time::sleep(Duration::from_secs(2 << fails)).await,
            }
            fails = if had > before { 0 } else { fails + 1 };
            if fails > 5 {
                return Err("it did not come whole: try again".into());
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// Somebody that gives a file in pieces, and leaves in the middle of the first.
    #[test]
    fn it_goes_on_from_where_it_was() {
        let data: Vec<u8> = (0..100_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let from = format!("http://{}/x", listener.local_addr().unwrap());
        let given = data.clone();
        std::thread::spawn(move || {
            for (turn, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                let mut asked = vec![0; 4096];
                let n = stream.read(&mut asked).unwrap();
                let asked = String::from_utf8_lossy(&asked[..n]).to_lowercase();
                let at: usize = asked.split("bytes=").nth(1).unwrap().split('-').next().unwrap().parse().unwrap();
                write!(stream, "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", given.len() - at).unwrap();
                let to = if turn == 0 { 30_000 } else { given.len() };
                stream.write_all(&given[at..to]).unwrap();
            }
        });
        let to = std::env::temp_dir().join(format!("prodigee-fetch-{}", std::process::id()));
        bring(&from, &to, data.len() as u64, &|_| true).unwrap();
        assert!(std::fs::read(&to).unwrap() == data);
        std::fs::remove_file(&to).unwrap();
        assert!(bring(&from, &to, data.len() as u64, &|_| false).is_err());
        std::fs::remove_file(&to).unwrap();
    }
}

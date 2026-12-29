//! Sings the songs that come with the program, so that they are heard as they are in
//! a computer without the voices:
//! `PRODIGEE_VOICES=folder SONG=light cargo test --release -p prodigee-voice --test demos -- --ignored --nocapture`

use prodigee_core::songs::SONGS;
use prodigee_core::{flac, sung};
use prodigee_voice::fetch;
use prodigee_voice::sing::Singers;
use std::path::Path;
use std::time::Instant;

#[test]
#[ignore = "it needs the network, and writes in the library"]
fn the_songs_are_sung() {
    let singers = Singers::open(&fetch::place().unwrap()).unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library/sung");
    std::fs::create_dir_all(&folder).unwrap();
    let wanted = std::env::var("SONG").unwrap_or_default().to_lowercase();
    for song in SONGS.iter().filter(|s| s.name.to_lowercase().contains(&wanted)) {
        let all = sung::all(&(song.make)().0);
        println!("{}: {} phrases, {:.0} s", song.name, all.len(), all.iter().map(|p| p.len).sum::<f64>());
        // `PART=2/3`: several of these at once, each with its share
        let part = std::env::var("PART").ok().and_then(|p| p.split_once('/').and_then(|(k, n)| Some((k.parse::<usize>().ok()?, n.parse::<usize>().ok()?)))).unwrap_or((1, 1));
        for phrase in all.into_iter().enumerate().filter(|(i, _)| i % part.1 == part.0 - 1).map(|(_, p)| p) {
            let file = folder.join(format!("{:016x}.flac", phrase.key));
            if file.exists() {
                continue;
            }
            let t = Instant::now();
            let take = singers.sing(&phrase, &|_| true).unwrap().unwrap();
            println!("{:.1} s in {:.1?}: {}", phrase.len, t.elapsed(), phrase.notes.iter().map(|n| n.sounds.concat().replace("es_", "").replace("en_", "")).collect::<Vec<_>>().join(" "));
            std::fs::write(file, flac::write(48000, &take.left, &take.right, false)).unwrap();
        }
    }
}

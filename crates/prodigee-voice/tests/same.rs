//! That the network does here what it does where it was made. It needs the big files:
//! `VOICE=folder cargo test --release -p prodigee-voice --test same -- --ignored --nocapture`

use prodigee_voice::model::{Example, MEL, Model, Score};
use prodigee_voice::net::Rows;
use prodigee_voice::weights::{Store, shrink};
use std::path::PathBuf;
use std::time::Instant;

#[test]
#[ignore = "it needs the network"]
fn it_sings_the_same() {
    let folder = PathBuf::from(std::env::var("VOICE").expect("VOICE=folder"));
    let small = folder.join("singer.voices");
    if !small.exists() {
        let t = Instant::now();
        shrink(&folder.join("model-mf.pt"), &small, &|_| true).unwrap();
        println!("made small in {:.1?}", t.elapsed());
    }
    let t = Instant::now();
    let model = Model::new(&mut Store::open(&small).unwrap()).unwrap();
    println!("read in {:.1?}", t.elapsed());
    let get = |name: &str| -> Vec<f32> { std::fs::read(folder.join("ref").join(name)).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect() };
    let score = |k: &str| Score { sounds: get(&format!("{k}_sounds")).iter().map(|x| *x as u16).collect(), notes: get(&format!("{k}_notes")).iter().map(|x| *x as u8).collect(), kinds: get(&format!("{k}_kinds")).iter().map(|x| *x as u8).collect(), places: get(&format!("{k}_places")).iter().map(|x| *x as u32).collect(), hertz: Vec::new() };
    let far = |a: &[f32], b: &[f32]| (a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>() / b.iter().map(|b| b * b).sum::<f32>()).sqrt();
    let mel = model.listen(&get("wav"));
    println!("listen {:.4}", far(&mel.x, &get("mel")));
    let example = Example { score: score("p"), mel: Rows { wide: MEL, x: get("mel") } };
    let song = score("g");
    println!("read {:.4}", far(&model.read(&example.score, &song, 0).x, &get("cond")));
    let t = Instant::now();
    let out = model.sing(&example, &song, 0, Rows { wide: MEL, x: get("noise") }, 4, &|_| true).unwrap();
    println!("sing {:.4} in {:.1?} for {:.1} s", far(&out.x, &get("out")), t.elapsed(), out.len() as f32 / 50.0);
    let t = Instant::now();
    let sound = model.sound(&Rows { wide: MEL, x: get("out") });
    println!("sound {:.4} in {:.1?}", far(&sound, &get("sound")), t.elapsed());
    let sound = model.sound(&out);
    std::fs::write(folder.join("ref/rust.f32"), sound.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>()).unwrap();
}

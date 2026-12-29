//! The file of the network: where each part of it is, and those parts. It is made in
//! this computer from the one that is published, which is four times as big.

use crate::net::{Linear, Norm, Rows, Weights};
use rayon::prelude::*;
use std::collections::HashMap;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

const MAGIC: &[u8; 8] = b"PRODSNG1";
/// What is smaller than this stays whole.
const BIG: usize = 500_000;

/// The parts of the published file, in its order: name and size.
const PARTS: &str = include_str!("parts.txt");

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Whole,
    /// Of 8 bits, and of 16.
    Small,
    Fine,
}

impl Kind {
    fn letter(self) -> &'static str {
        match self {
            Kind::Whole => "f",
            Kind::Small => "b",
            Kind::Fine => "h",
        }
    }

    /// The bytes of its numbers, and of the scales of its rows.
    fn bytes(self, shape: &[usize]) -> usize {
        let all = shape.iter().product::<usize>();
        match self {
            Kind::Whole => all * 4,
            Kind::Small => all + shape[0] * 4,
            Kind::Fine => all * 2 + shape[0] * 4,
        }
    }
}

struct Part {
    shape: Vec<usize>,
    kind: Kind,
    at: u64,
}

pub struct Store {
    file: std::fs::File,
    parts: HashMap<String, Part>,
    from: u64,
}

fn floats(data: &[u8]) -> Vec<f32> {
    data.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

fn parts() -> impl Iterator<Item = (&'static str, &'static str, Vec<usize>)> {
    PARTS.lines().filter_map(|l| {
        let mut l = l.split(' ');
        Some((l.next()?, l.next()?, l.map(|n| n.parse().unwrap_or(0)).collect()))
    })
}

/// How each part is kept. Of the ones that are only looked up, a row at a time, nothing can be lost.
fn kind(name: &str, shape: &[usize]) -> Kind {
    if shape.len() != 2 || shape.iter().product::<usize>() < BIG || name.contains("encoder") {
        Kind::Whole
    } else if name.starts_with("vocoder") {
        Kind::Fine
    } else {
        Kind::Small
    }
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        let why = |e: std::io::Error| format!("the voices cannot be read: {e}");
        let mut file = std::fs::File::open(path).map_err(why)?;
        let mut head = [0; 16];
        file.read_exact(&mut head).map_err(why)?;
        let long = u64::from_le_bytes(head[8..].try_into().expect("8 bytes"));
        if &head[..8] != MAGIC || long > 1 << 20 {
            return Err("the file of the voices is not one".into());
        }
        let mut list = vec![0; long as usize];
        file.read_exact(&mut list).map_err(why)?;
        let mut parts = HashMap::new();
        for line in String::from_utf8_lossy(&list).lines() {
            let mut l = line.split(' ');
            let (Some(name), Some(kind), Some(at)) = (l.next(), l.next(), l.next().and_then(|x| x.parse().ok())) else { return Err("the file of the voices is broken".into()) };
            parts.insert(name.to_string(), Part { shape: l.filter_map(|x| x.parse().ok()).collect(), kind: match kind { "b" => Kind::Small, "h" => Kind::Fine, _ => Kind::Whole }, at });
        }
        Ok(Store { file, parts, from: 16 + long })
    }

    fn bytes(&mut self, name: &str) -> Result<(Vec<usize>, Kind, Vec<u8>), String> {
        let part = self.parts.get(name).ok_or_else(|| format!("the voices lack {name}"))?;
        let mut data = vec![0; part.kind.bytes(&part.shape)];
        self.file.seek(SeekFrom::Start(self.from + part.at)).and_then(|_| self.file.read_exact(&mut data)).map_err(|e| format!("the voices cannot be read: {e}"))?;
        Ok((part.shape.clone(), part.kind, data))
    }

    pub fn whole(&mut self, name: &str) -> Result<Vec<f32>, String> {
        let (_, kind, data) = self.bytes(name)?;
        if kind != Kind::Whole { Err(format!("{name} was expected whole")) } else { Ok(floats(&data)) }
    }

    pub fn rows(&mut self, name: &str) -> Result<Rows, String> {
        let wide = self.parts.get(name).and_then(|p| p.shape.last().copied()).unwrap_or(1);
        Ok(Rows { wide, x: self.whole(name)? })
    }

    pub fn norm(&mut self, name: &str) -> Result<Norm, String> {
        Ok(Norm { gain: self.whole(&format!("{name}.weight"))?, bias: self.whole(&format!("{name}.bias"))? })
    }

    pub fn linear(&mut self, name: &str) -> Result<Linear, String> {
        // the bands of the spectrum are written without more
        let weight = if self.parts.contains_key(name) { name.to_string() } else { format!("{name}.weight") };
        let bias = format!("{name}.bias");
        let bias = if self.parts.contains_key(&bias) { self.whole(&bias)? } else { Vec::new() };
        Ok(Linear { bias, ..self.plain(&weight)? })
    }

    /// Only a matrix, by its whole name.
    pub fn plain(&mut self, name: &str) -> Result<Linear, String> {
        let (shape, kind, data) = self.bytes(name)?;
        let (out, into) = (shape[0], shape[1]);
        let weights = match kind {
            Kind::Whole => Weights::Whole(floats(&data)),
            Kind::Small => {
                let (w, scales) = data.split_at(out * into);
                Weights::Small(w.iter().map(|x| *x as i8).collect(), floats(scales))
            }
            Kind::Fine => {
                let (w, scales) = data.split_at(out * into * 2);
                Weights::Fine(w.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect(), floats(scales))
            }
        };
        Ok(Linear { into, out, weights, bias: Vec::new() })
    }
}

/// Makes the file of this computer from the published one.
pub fn shrink(from: &Path, to: &Path, done: &dyn Fn(f32) -> bool) -> Result<(), String> {
    let why = |e: std::io::Error| format!("the voices cannot be kept: {e}");
    let mut zip = zip::ZipArchive::new(std::fs::File::open(from).map_err(why)?).map_err(|e| format!("what came is not what it should be: {e}"))?;
    let root = zip.file_names().find_map(|n| n.ok()?.strip_suffix("/data.pkl").map(String::from)).ok_or("what came is not what it should be")?;
    let (mut list, mut at) = (String::new(), 0);
    for (name, _, shape) in parts() {
        let kind = kind(name, &shape);
        list += &format!("{name} {} {at}{}\n", kind.letter(), shape.iter().map(|n| format!(" {n}")).collect::<String>());
        at += kind.bytes(&shape);
    }
    let new = to.with_extension("new");
    let mut out = BufWriter::new(std::fs::File::create(&new).map_err(why)?);
    out.write_all(MAGIC).and_then(|_| out.write_all(&(list.len() as u64).to_le_bytes())).and_then(|_| out.write_all(list.as_bytes())).map_err(why)?;
    let many = parts().count();
    for (i, (name, place, shape)) in parts().enumerate() {
        if !done(i as f32 / many as f32) {
            drop(out);
            let _ = std::fs::remove_file(&new);
            return Err("it was stopped".into());
        }
        let mut data = Vec::new();
        zip.by_name(&format!("{root}/data/{place}")).map_err(|e| e.to_string())?.read_to_end(&mut data).map_err(why)?;
        if data.len() != shape.iter().product::<usize>() * 4 {
            return Err(format!("{name} is not as big as it should be"));
        }
        let kind = kind(name, &shape);
        if kind != Kind::Whole {
            let into = shape[1];
            let rows: Vec<(Vec<u8>, f32)> = data.par_chunks_exact(into * 4).map(|r| {
                let row = floats(r);
                match if kind == Kind::Small { Linear::small(into, 1, &row, Vec::new()) } else { Linear::fine(into, 1, &row, Vec::new()) }.weights {
                    Weights::Small(w, scale) => (w.into_iter().map(|x| x as u8).collect(), scale[0]),
                    Weights::Fine(w, scale) => (w.into_iter().flat_map(i16::to_le_bytes).collect(), scale[0]),
                    Weights::Whole(_) => unreachable!("it was just made small"),
                }
            }).collect();
            for (w, _) in &rows {
                out.write_all(w).map_err(why)?;
            }
            for (_, s) in &rows {
                out.write_all(&s.to_le_bytes()).map_err(why)?;
            }
        } else {
            out.write_all(&data).map_err(why)?;
        }
    }
    out.flush().map_err(why)?;
    drop(out);
    std::fs::rename(&new, to).map_err(why)
}

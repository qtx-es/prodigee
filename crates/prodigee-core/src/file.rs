//! A song in a single file: a zip with the project in JSON and the takes in WAV.

use crate::project::Project;
use crate::take::{Takes, used};
use crate::wav;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub fn save(project: &Project, takes: &Takes) -> Result<Vec<u8>, String> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true);
    let mut add = |name: String, data: &[u8]| -> Result<(), String> {
        zip.start_file(name, options).map_err(|e| e.to_string())?;
        zip.write_all(data).map_err(|e| e.to_string())
    };
    add("project.json".into(), project.to_json().as_bytes())?;
    for (name, take) in used(project, takes) {
        let mut data = Vec::new();
        wav::write(&mut data, take.sr as u32, &take.left, &take.right, wav::Format::Float).map_err(|e| e.to_string())?;
        add(format!("takes/{name}.wav"), &data)?;
    }
    // and what was sung for it, that another computer may not be able to sing
    for phrase in crate::sung::all(project) {
        if let Some(take) = crate::sung::get(phrase.key) {
            add(format!("sung/{:016x}.flac", phrase.key), &crate::flac::write(take.sr as u32, &take.left, &take.right, true))?;
        }
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

pub fn load(data: &[u8]) -> Result<(Project, Takes), String> {
    if !data.starts_with(b"PK") {
        let text = std::str::from_utf8(data).map_err(|_| "this is not a prodigee song")?;
        let (project, mut takes) = (Project::from_json(text)?, Takes::new());
        crate::library::fill(&project, &mut takes);
        return Ok((project, takes));
    }
    let mut zip = ZipArchive::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    let mut takes = Takes::new();
    let mut project = None;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = file.name().map_err(|e| e.to_string())?.to_string();
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(|e| format!("{name}: {e}"))?;
        if name == "project.json" {
            project = Some(Project::from_json(std::str::from_utf8(&data).map_err(|e| e.to_string())?)?);
        } else if let Some(take) = name.strip_prefix("takes/").and_then(|n| n.strip_suffix(".wav")) {
            takes.insert(take.into(), Arc::new(wav::read(&data).map_err(|e| format!("{name}: {e}"))?));
        } else if let Some(key) = name.strip_prefix("sung/").and_then(|n| u64::from_str_radix(n.strip_suffix(".flac")?, 16).ok()) {
            // one that is broken is sung again
            if let Ok(take) = crate::sounds::read(&data) {
                // the one that is here already is the same, before it was made small: it may be sounding
                if crate::sung::get(key).is_none() {
                    crate::sung::put(key, Arc::new(take));
                }
            }
        }
    }
    let project = project.ok_or("there is no project inside")?;
    crate::library::fill(&project, &mut takes);
    Ok((project, takes))
}

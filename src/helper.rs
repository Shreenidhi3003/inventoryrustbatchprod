use std::collections::{HashMap};

use std::fs::{File};
use std::io::Read;
use std::path::{Path};

use  crate::config::CANDIDATES; 



pub fn bytes_to_latin1_string(bytes: &[u8]) -> String {
    // Preserve 1:1 mapping byte -> char (Latin1 style).
    // This is useful to produce a "readable" view where control bytes
    // become control-chars in the Rust string.
    bytes.iter().map(|&b| b as char).collect()
}


pub fn detect_seg_term_before_unh(
    path: &Path,
    read_bytes: usize,
) -> std::io::Result<(Option<char>, usize, HashMap<char, usize>)> {
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; read_bytes];
    let n = f.read(&mut buf)?;
    buf.truncate(n);

    let mut positions: Vec<usize> = Vec::new();

    // find all byte offsets of b"UNH"
    let needle = b"UNH";
    let limit = if buf.len() >= needle.len() { buf.len() - needle.len() + 1 } else { 0 };
    let mut i = 0usize;
    while i < limit {
        if &buf[i..i + needle.len()] == needle {
            positions.push(i);
            i += needle.len(); // skip past match
        } else {
            i += 1;
        }
    }

    let mut preceders: HashMap<char, usize> = HashMap::new();
let mut _empty_preceders = 0usize;

    for &pos in &positions {
        if pos == 0 {
            _empty_preceders += 1;
        } else {
            let byte_before = buf[pos - 1];
            let ch = byte_before as char;
            *preceders.entry(ch).or_insert(0) += 1;
        }
    }

    let seg_term = if !preceders.is_empty() {
        preceders
            .iter()
            .max_by_key(|(_, count)| *count)
            .map(|(ch, _)| *ch)
    } else {
        None
    };

    Ok((seg_term, positions.len(), preceders))
}


pub fn detect_data_and_comp(
    path: &Path,
    read_bytes: usize,
) -> std::io::Result<(Option<char>, Option<char>, HashMap<char, usize>)> {
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; read_bytes];
    let n = f.read(&mut buf)?;
    buf.truncate(n);

    let mut counts: HashMap<char, usize> = HashMap::new();
    for &c in CANDIDATES.iter() {
        let b = c as u8;
        let mut cnt = 0usize;
        for &bb in buf.iter() {
            if bb == b {
                cnt += 1;
            }
        }
        counts.insert(c, cnt);
    }

    let mut sorted: Vec<(char, usize)> = counts.iter().map(|(k, v)| (*k, *v)).collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1)); // descending

    let top: Vec<char> = sorted.into_iter().filter(|(_, v)| *v > 0).map(|(k, _)| k).collect();

    let data_sep = top.get(0).copied();
    let comp_sep = top.get(1).copied();

    Ok((data_sep, comp_sep, counts))
}



pub fn make_readable_text(
    seg_text: &str,
    seg_term: Option<char>,
    data_sep: Option<char>,
    comp_sep: Option<char>,
) -> String {
    let mut out = seg_text.to_string();

    if let Some(ds) = data_sep {
        out = out.replace(ds, "+");
    }
    if let Some(cs) = comp_sep {
        out = out.replace(cs, ":");
    }

    if let Some(st) = seg_term {
        out = out.replace(st, "'\n");
    } else {
        let mut tmp = out;
        for c in CANDIDATES.iter() {
            tmp = tmp.replace(*c, "'\n");
        }
        out = tmp;
    }

    out
}
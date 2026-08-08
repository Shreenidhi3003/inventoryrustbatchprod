
use anyhow::{Result};
use chrono::{NaiveDate, NaiveDateTime};
use serde::Serialize;
use std::collections::{ HashSet};
use std::fs::{ File};
use std::io::{BufReader, Read};
use std::path::{Path};



use crate::config::CONFIG;


#[derive(Debug, Serialize)]
pub(crate) struct FlightRecord {
    snapshot: String,
    flight_no: String,
    flight_date: String,
    route: String,
    leg: String,
    dep_date: String,
    dep_time: String,
    arr_date: String,
    arr_time: String,
    aircraft: String,
    airline: String,
    cabin: String,
    capacity: String,
    capacity_type: String,
    trip: String,
    blockhours: String,
    status_indicator: String,
    availability: String,
}
fn extract_formatted_date(filename: &str) -> String {
    filename
        .split('.')
        .find(|part| part.starts_with('D'))
        .and_then(|d| {
            let raw = d.trim_start_matches('D');

            if raw.len() == 6 {
                Some(format!(
                    "20{}-{}-{}",
                    &raw[0..2], // year
                    &raw[2..4], // month
                    &raw[4..6], // day
                ))
            } else {
                None
            }
        })
        .unwrap_or_default()
}

fn extract_folder_date(filename: &str) -> Option<(String, String)> {
    filename
        .split('.')
        .find(|part| part.starts_with('D') && part.len() == 7)
        .map(|part| {
            let d = &part[1..]; // Example: 260430

            let year = format!("20{}", &d[0..2]);
            let month = &d[2..4];
            let day = &d[4..6];

            let year_month = format!("{}{}", year, month);          // 202604
            let year_month_day = format!("{}{}{}", year, month, day); // 20260430

            (year_month, year_month_day)
        })
}

async fn flush_rows_to_s3(
    out_rows: &mut Vec<FlightRecord>,
    seen: &mut HashSet<String>,
    base_name: &str,
    part_index: &mut usize,
) -> Result<usize> {
    if out_rows.is_empty() {
        return Ok(0);
    }

    let row_count = out_rows.len();

    let object_name = format!("{}.part{:03}.csv", base_name, *part_index);

    let (year_month, year_month_day) = extract_folder_date(&object_name)
        .unwrap_or_else(|| ("unknown".to_string(), "unknown".to_string()));

    let key = format!(
        "{}/{}/{}/{}",
        CONFIG.s3_prefix_writter,
        year_month,
        year_month_day,
        object_name
    );

    let mut wtr = csv::Writer::from_writer(Vec::new());

    for row in out_rows.iter() {
        wtr.serialize(row)?;
    }

    let buffer = wtr.into_inner()?;

    crate::aws::upload_bytes_to_s3(
        CONFIG.s3_bucket_writer,
        &key,
        buffer,
    )
    .await?;

    out_rows.clear();
    seen.clear();

    *part_index += 1;

    Ok(row_count)
}

pub fn parse_readable_data_and_append(
    data: &str,
    filename_for_context: &str,
    seen: &mut HashSet<String>,
    out_rows: &mut Vec<FlightRecord>,
    skipped_duplicates: &mut usize,
) -> Result<()> {
    let raw_segments: Vec<String> = data
        .split('\'')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let snapshotdate = extract_formatted_date(filename_for_context);
    // let snapshotdate = extract_formatted_date(filename_for_context).unwrap_or("".to_string()); // or "invalid-date".to_string()
    // println!("date ----  Extracted SnapshotDate: {:?}", snapshotdate);
    
    let start_marker = CONFIG.start_point;
    let end_marker = CONFIG.end_point;

    let mut records: Vec<Vec<String>> = Vec::new();
    let mut current = Vec::new();
    let mut inside = false;

    for seg in raw_segments {
        if seg.starts_with(start_marker) {
            inside = true;
            current = vec![seg];
            continue;
        }
        if seg.starts_with(end_marker) && inside {
            current.push(seg);
            records.push(current.clone());
            current.clear();
            inside = false;
            continue;
        }
        if inside {
            current.push(seg);
        }
    }

    for rec in records {
        let mut flightnumber: Option<String> = None;
        let mut flightdate: Option<String> = None;
        let route: Option<String> = None;
        let mut leg: Option<String> = None;
        let mut aircraft_val: Option<String> = None;
        let mut airline_val: Option<String> = None;
        let mut dep_dt: Option<NaiveDateTime> = None;
        let mut arr_dt: Option<NaiveDateTime> = None;

        for s in &rec {
            let seg = s.as_str();
            if seg.starts_with("FDR") {
                let parts: Vec<&str> = seg.split('+').collect();
                if parts.len() >= 4 {
                    let fight = parts[1];
                    let number_padded = format!("{:0>4}", parts[2]);
                    flightnumber = Some(format!("{}{}", fight, number_padded));

                    if let Ok(d) = NaiveDate::parse_from_str(parts[3], "%d%m%y") {
                        flightdate = Some(d.format("%Y-%m-%d").to_string());
                    } else {
                        flightdate = Some(parts[3].to_string());
                    }
                }
            }

            if seg.starts_with("APD") {
                let parts: Vec<&str> = seg.split(':').collect();
                if parts.len() >= 2 {
                    let dep = parts[parts.len() - 2];
                    let arr = parts[parts.len() - 1];
                    leg = Some(format!("{}{}", dep, arr));
                }
            }

            // if seg.starts_with("EQP") {
            //     let parts: Vec<&str> = seg.split('+').collect();
            //     if parts.len() >= 3 {
            //         let ac = parts[2].split(':').next().unwrap_or("");
            //         let ac_t = parts[3].split(':').next().unwrap_or("");
            //         aircraft_val = Some(ac.to_string());
            //         airline_val = Some(ac_t.to_string());
            //     } else if parts.len() >= 2 {
            //         aircraft_val = Some(parts[1].to_string());
            //         // airline_val = Some(ac_t.to_string());
            //     }
            // }

            if seg.starts_with("EQP") {
                let parts: Vec<&str> = seg.split('+').collect();

                if parts.len() >= 4 {
                    let ac = parts[2].split(':').next().unwrap_or("");
                    let ac_t = parts[3].split(':').next().unwrap_or("");

                    aircraft_val = Some(ac.to_string());
                    airline_val = Some(ac_t.to_string());

                } else if parts.len() >= 3 {
                    let ac = parts[2].split(':').next().unwrap_or("");
                    aircraft_val = Some(ac.to_string());

                } else if parts.len() >= 2 {
                    aircraft_val = Some(parts[1].to_string());
                }
            }

            // if seg.starts_with("DAT") {
            //     let tail: Vec<&str> = seg.split('+').skip(1).collect();
            //     if tail.len() >= 2 {
            //         let d1: Vec<&str> = tail[0].split(':').collect();
            //         let d2: Vec<&str> = tail[1].split(':').collect();

            //         if d1.len() >= 3 {
            //             let raw = format!("{}{}", d1[1], d1[2]);
            //             if let Ok(dt) = NaiveDateTime::parse_from_str(&raw, "%d%m%y%H%M") {
            //                 dep_dt = Some(dt);
            //             }
            //         }
            //         if d2.len() >= 3 {
            //             let raw = format!("{}{}", d2[1], d2[2]);
            //             if let Ok(dt) = NaiveDateTime::parse_from_str(&raw, "%d%m%y%H%M") {
            //                 arr_dt = Some(dt);
            //             }
            //         }
            //     }
            // }
            if seg.starts_with("DAT") {
                let tail: Vec<&str> = seg.split('+').skip(1).collect();

                // -------- Departure --------
                if tail.len() >= 1 {
                    let d1: Vec<&str> = tail[0].split(':').collect();

                    if d1.len() >= 3 && d1[0] == "708" {   // ✅ ONLY dep
                        let mut time = d1[2];
                        let mut add_next_day = false;

                        // Handle 2400
                        if time == "2400" {
                            time = "0000";
                            add_next_day = true;
                        }

                        let raw = format!("{}{}", d1[1], time);

                        if let Ok(mut dt) = NaiveDateTime::parse_from_str(&raw, "%d%m%y%H%M") {
                            if add_next_day {
                                dt += chrono::Duration::days(1);
                            }
                            dep_dt = Some(dt);
                        }
                    }
                }

                // -------- Arrival --------
                if tail.len() >= 2 {
                    let d2: Vec<&str> = tail[1].split(':').collect();

                    if d2.len() >= 3 && d2[0] == "707" {   // ✅ ONLY arr
                        let mut time = d2[2];
                        let mut add_next_day = false;

                        // Handle 2400
                        if time == "2400" {
                            time = "0000";
                            add_next_day = true;
                        }

                        let raw = format!("{}{}", d2[1], time);

                        if let Ok(mut dt) = NaiveDateTime::parse_from_str(&raw, "%d%m%y%H%M") {
                            if add_next_day {
                                dt += chrono::Duration::days(1);
                            }
                            arr_dt = Some(dt);
                        }
                    }
                }
            }

            if seg.starts_with("EQI") {
                let parts: Vec<&str> = seg.split('+').collect();
                if parts.len() >= 2 {
                    // EQI may contain multiple inventory parts; iterate them
                    // parts[0] is "EQI"
                    for i in 1..parts.len() {
                        let part_vec: Vec<&str> = parts[i].split(':').collect();
                        let cabin = part_vec.get(0).map(|v| v.to_string()).unwrap_or_default();
                        let capacity = part_vec.get(1).map(|v| v.to_string()).unwrap_or_default();
                        let capacity_type = part_vec.get(2).map(|v| v.to_string()).unwrap_or_default();
                        
                        //  skip empty inventory rows 

                        if cabin.is_empty() && capacity.is_empty() && capacity_type.is_empty() {
                            continue;
                        }

                        let snapshot = snapshotdate.clone();
                        let flight_no_val = flightnumber.clone().unwrap_or_default();
                        let flight_date_val = flightdate.clone().unwrap_or_default();
                        let route_val = route.clone().unwrap_or_default();
                        let leg_val = leg.clone().unwrap_or_default();

                        let dep_date = dep_dt.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default();
                        let dep_time = dep_dt.map(|d| d.format("%H:%M").to_string()).unwrap_or_default();
                        let arr_date = arr_dt.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default();
                        let arr_time = arr_dt.map(|d| d.format("%H:%M").to_string()).unwrap_or_default();

                        let aircraft_field = aircraft_val.clone().unwrap_or_default();
                        let airline_field = airline_val.clone().unwrap_or_default();
                        let cabin_field = cabin.clone();
                        let capacity_field = capacity.clone();
                        let capacity_type_field = capacity_type.clone();

                        let key = format!(
                            "{}|{}|{}|{}|{}|{}|{}|{}",
                            flight_no_val, dep_date, dep_time, arr_date, arr_time, cabin_field, capacity_field, capacity_type_field
                        );

                        if seen.contains(&key) {
                            *skipped_duplicates += 1;
                            continue;
                        }
                        seen.insert(key.clone());

                        

                        out_rows.push(FlightRecord {
                            snapshot,
                            flight_no: flight_no_val,
                            flight_date: flight_date_val,
                            route: route_val,
                            leg: leg_val,
                            dep_date,
                            dep_time,
                            arr_date,
                            arr_time,
                            aircraft: aircraft_field,
                            airline: airline_field,
                            cabin: cabin_field,
                            capacity: capacity_field,
                            capacity_type: capacity_type_field,
                            trip: "".to_string(),
                            blockhours: "".to_string(),
                            status_indicator: "".to_string(),
                            availability: "".to_string(),
                        });
                    }
                }
            }
        }
    }

    Ok(())
}



pub async fn process_input_and_emit_csv(
    input_path: &Path,
    seg_term: Option<char>,
    data_sep: Option<char>,
    comp_sep: Option<char>,
) -> Result<(usize, usize)> {

    const FLUSH_ROWS: usize = 100_000;

    let mut part_index = 1usize;
    let mut total_rows = 0usize;
    let file_name = input_path.file_name().unwrap().to_string_lossy().to_string();

    let base_name = if file_name.ends_with(".readable.edi") {
        file_name.trim_end_matches(".readable.edi").to_string()
    } else if file_name.ends_with(".DATA") {
        file_name.trim_end_matches(".DATA").to_string()
    } else {
        file_name.clone()
    };

    let file = File::open(input_path)?;
    let mut reader = BufReader::new(file);

    let mut chunk = vec![0u8; 4 * 1024 * 1024]; // 4MB
    let mut leftover = String::new();

    let mut current_message: Option<Vec<String>> = None;

    let mut out_rows: Vec<FlightRecord> = Vec::new();
    
    let mut seen: HashSet<String> = HashSet::new();
    let mut skipped_duplicates: usize = 0;

    loop {
        let n = reader.read(&mut chunk)?;
        if n == 0 {
            if !leftover.is_empty() {
                let parts: Vec<String> = if let Some(st) = seg_term {
                    leftover
                        .split(st)
                        .filter(|p| !p.is_empty())
                        .map(|p| {
                            let mut s = p.to_string();
                            s.push(st);
                            s
                        })
                        .collect()
                } else {
                    vec![leftover.clone()]
                };

                for seg in parts {
                    let s_strip = seg.trim_start();
                    if s_strip.starts_with("UNH") {
                        current_message = Some(vec![seg]);
                    } else if s_strip.starts_with("UNT") {
                        if let Some(mut msg) = current_message.take() {
                            msg.push(seg);
                            let mut readable_concat = String::new();
                            for seg_txt in msg.iter() {
                                let r = crate::helper::make_readable_text(seg_txt, seg_term, data_sep, comp_sep);
                                readable_concat.push_str(&r);
                            }
                            parse_readable_data_and_append(
                                &readable_concat,
                                &file_name,
                                &mut seen,
                                &mut out_rows,
                                &mut skipped_duplicates,
                            )?;
                            if out_rows.len() >= FLUSH_ROWS {
                                    total_rows += flush_rows_to_s3(
                                        &mut out_rows,
                                        &mut seen,
                                        &base_name,
                                        &mut part_index,
                                    ).await?;
                                }
                        }
                    } else {
                        if let Some(msg) = current_message.as_mut() {
                            msg.push(seg);
                        } else {
                            // stray segment before UNH - ignore
                            continue;
                        }
                    }
                }
            }
            break;
        }

        // let part = bytes_to_latin1_string(&chunk[..n]);
        let part = crate::helper::bytes_to_latin1_string(&chunk[..n]);
        let mut data: String = leftover.clone();
        data.push_str(&part);

        // maintain leftover to avoid chopping a segment mid-stream
        if let Some(st) = seg_term {
            if data.contains(st) && !data.ends_with(st) {
                if let Some(i) = data.rfind(st) {
                    let cut = i + st.len_utf8();
                    let tail = data[cut..].to_string();
                    leftover = tail;
                    data.truncate(cut);
                } else {
                    leftover.clear();
                }
            } else {
                if data.len() > 65_536 {
                    let bytes = data.as_bytes();
                    let start = bytes.len().saturating_sub(65_536);
                    let mut cut = start;
                    while cut < bytes.len() && !data.is_char_boundary(cut) {
                        cut += 1;
                    }
                    leftover = String::from_utf8_lossy(&bytes[cut..]).to_string();
                    data = String::from_utf8_lossy(&bytes[..cut]).to_string();
                } else {
                    leftover.clear();
                }
            }
        } else {
            if data.len() > 65_536 {
                let bytes = data.as_bytes();
                let start = bytes.len().saturating_sub(65_536);
                let mut cut = start;
                while cut < bytes.len() && !data.is_char_boundary(cut) {
                    cut += 1;
                }
                leftover = String::from_utf8_lossy(&bytes[cut..]).to_string();
                data = String::from_utf8_lossy(&bytes[..cut]).to_string();
            } else {
                leftover.clear();
            }
        }

        // split into segments
        let parts: Vec<String> = if let Some(st) = seg_term {
            data.split(st)
                .filter(|p| !p.is_empty())
                .map(|p| {
                    let mut s = p.to_string();
                    s.push(st);
                    s
                })
                .collect()
        } else {
            let mut found: Option<char> = None;
            for c in CONFIG.candidates.iter() {
                if data.contains(*c) {
                    found = Some(*c);
                    break;
                }
            }
            if let Some(fc) = found {
                data.split(fc)
                    .filter(|p| !p.is_empty())
                    .map(|p| {
                        let mut s = p.to_string();
                        s.push(fc);
                        s
                    })
                    .collect()
            } else {
                vec![data.clone()]
            }
        };

        for seg in parts.into_iter() {
            let s_strip = seg.trim_start();
            if s_strip.starts_with("UNH") {
                current_message = Some(vec![seg]);
            } else if s_strip.starts_with("UNT") {
                if let Some(mut msg) = current_message.take() {
                    msg.push(seg);
                    // full message: convert each segment to readable and parse
                    let mut readable_concat = String::new();
                    for seg_txt in msg.iter() {
                        let r = crate::helper::make_readable_text(seg_txt, seg_term, data_sep, comp_sep);
                        readable_concat.push_str(&r);
                    }
                    parse_readable_data_and_append(
                        &readable_concat,
                        &file_name,
                        &mut seen,
                        &mut out_rows,
                        &mut skipped_duplicates,
                    )?;
                    if out_rows.len() >= FLUSH_ROWS {
                        total_rows += flush_rows_to_s3(
                                &mut out_rows,
                                &mut seen,
                                &base_name,
                                &mut part_index,
                            ).await?;
                    }
                } else {
                    // UNT without prior UNH; ignore
                    continue;
                }
            } else {
                if let Some(msg) = current_message.as_mut() {
                    msg.push(seg);
                } else {
                    // stray segment before UNH -> ignore
                    continue;
                }
            }
        }
    }
    total_rows += flush_rows_to_s3(
    &mut out_rows,
    &mut seen,
    &base_name,
    &mut part_index,
    ).await?;
    if total_rows == 0 {
    println!("No rows parsed for {}, nothing to upload.", file_name);
    return Ok((0, skipped_duplicates));
    }

    Ok((total_rows, skipped_duplicates))


   
    }


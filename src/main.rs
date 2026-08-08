mod helper;
mod aws;
mod parse;
mod config;
mod logs;

use anyhow::Result;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use flate2::read::GzDecoder;
use aws_sdk_lambda::Client as LambdaClient;

#[tokio::main]
async fn main() -> Result<()> {
    let lambda_client: LambdaClient = crate::aws::make_lambda_client().await;
    let execution_id = std::env::var("AWS_BATCH_JOB_ID").unwrap_or_else(|_| "UNKNOWN".to_string());
    match run_job(&lambda_client, execution_id.clone()).await {
        Ok(loaded) => {
            let _success = crate::logs::call_logger_lambda(&lambda_client,execution_id,"success".to_string(),"Inventory Processing Completed".to_string(),false).await;
            println!("Inventory Processing Completed Successfully{:?}",loaded);
        }
        Err(e) => {
            let _failure = crate::logs::call_logger_lambda(&lambda_client,execution_id,"failed".to_string(),"Inventory Processing Failed".to_string(),true).await;
            println!("Inventory Processing Failed: {:?}", e);
        }
    }
    Ok(())
}

async fn run_job(lambda_client:&LambdaClient,execution_id: String) -> Result<()> {
    println!("JOB STARTED");
    let _initiated = crate::logs::call_logger_lambda(&lambda_client,execution_id,"initiated".to_string(),"Inventory Processing Started".to_string(),false).await;
    println!(
        "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI = {:?}",
        std::env::var("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI")
    );

    println!(
        "AWS_CONTAINER_CREDENTIALS_FULL_URI = {:?}",
        std::env::var("AWS_CONTAINER_CREDENTIALS_FULL_URI")
    );

    println!(
        "AWS_EXECUTION_ENV = {:?}",
        std::env::var("AWS_EXECUTION_ENV")
    );

    println!("AWS_REGION = {:?}", std::env::var("AWS_REGION"));
    println!("AWS_ACCESS_KEY_ID = {:?}", std::env::var("AWS_ACCESS_KEY_ID"));
    println!("AWS_ROLE_ARN = {:?}", std::env::var("AWS_ROLE_ARN"));

    let start_point = crate::config::CONFIG.start_point;
    let end_point = crate::config::CONFIG.end_point;
    let max_rows = crate::config::CONFIG.max_rows_per_excel_file;
    let bucket_reader = crate::config::CONFIG.s3_bucket_reader;
    let bucket_writer = crate::config::CONFIG.s3_bucket_writer;
    let prefix_writer = crate::config::CONFIG.s3_prefix_writter;
    let prefix_reader = crate::config::CONFIG.s3_prefix_reader;

    println!("Start Point: {}", start_point);
    println!("End Point: {}", end_point);
    println!("Max Rows: {}", max_rows);
    println!("Bucket Reader: {}", bucket_reader);
    println!("Bucket Writer: {}", bucket_writer);
    println!("Prefix Writer: {}", prefix_writer);
    println!("Prefix Reader: {}", prefix_reader);

    let keys = crate::aws::list_files_from_s3().await?;
    // let mut keys: Vec<String> = Vec::new();
    // names.push("202608".to_string());
    // names.push("202609".to_string());
    // names.push("202610".to_string());

    println!("{:?}", names);

    for key in &keys {
        println!("Processing file: {}", key);

        let file_bytes = crate::aws::read_object_from_s3(key).await?;

        let filename = Path::new(key)
            .file_name()
            .unwrap();

        let tmp_path = PathBuf::from("/tmp").join(filename);

        if key.ends_with(".gz") {
            let mut decoder = GzDecoder::new(std::io::Cursor::new(&file_bytes));

            let mut output = std::fs::File::create(&tmp_path)?;

            std::io::copy(&mut decoder, &mut output)?;
            output.flush()?;
        } else {
            fs::write(&tmp_path, &file_bytes)?;
        }

        // Free downloaded bytes immediately
        drop(file_bytes);

        let (seg_term, _pos, _counts_preceders) =
            crate::helper::detect_seg_term_before_unh(&tmp_path, 16_384)?;

        let (data_sep, comp_sep, _counts) =
            crate::helper::detect_data_and_comp(&tmp_path, 16_384)?;

        let (rows, dups) = crate::parse::process_input_and_emit_csv(
            &tmp_path,
            seg_term,
            data_sep,
            comp_sep,
        )
        .await?;

        println!(
            "✔️ Completed '{}' -> rows={} duplicates={}",
            key,
            rows,
            dups
        );

        // Remove temp file after processing
        if tmp_path.exists() {
            fs::remove_file(&tmp_path)?;
        }
    }

    println!("🎉 All files processed successfully.");
    Ok(())
}
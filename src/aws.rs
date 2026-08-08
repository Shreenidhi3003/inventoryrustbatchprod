use aws_config::BehaviorVersion;
use aws_sdk_s3::{Client, primitives::ByteStream};
use aws_config::meta::region::RegionProviderChain;
use anyhow::{Result};
use bytes::Bytes;

// pub async fn make_s3_client() -> Client {
//     let config = aws_config::load_defaults(BehaviorVersion::latest()).await;
//     Client::new(&config)
// }

pub async fn make_s3_client() -> Client {
    let config = aws_config::defaults(BehaviorVersion::latest())
        .region("ap-southeast-1")
        .load()
        .await;

    Client::new(&config)
}

// pub async fn make_s3_client() -> Client {
//     let region_provider =
//         RegionProviderChain::default_provider().or_else("ap-southeast-1");

//     let config = aws_config::defaults(BehaviorVersion::latest())
//         .region(region_provider)
//         .load()
//         .await;

//     Client::new(&config)
// }

pub async fn list_files_from_s3() -> Result<Vec<String>> {
    let client: Client = make_s3_client().await;
    let _prefix: &str = crate::config::CONFIG.s3_prefix_reader;
    let bucket: &str = crate::config::CONFIG.s3_bucket_reader; 

    let list_of_objects = client
        .list_objects_v2()
        .bucket(bucket)
        .prefix(_prefix)
        .send()
        .await?;

    // contents() already gives you a slice: &[Object]
    let objects = list_of_objects.contents();

    let keys_in_vec: Vec<String> = objects
        .iter()
        .filter(|obj| obj.size().unwrap_or(0) > 0) // skip empty
        .filter_map(|obj| obj.key().map(|s| s.to_string()))
        .collect();

    Ok(keys_in_vec)
}

 
 
#[allow(dead_code)]
pub async fn get_object_body(client: &Client, key: &str, bucket: &str) -> Result<ByteStream> {
    let resp = client.get_object().bucket(bucket).key(key).send().await?;
    Ok(resp.body)
}
 
#[allow(dead_code)]
pub async fn upload_s3_bytes(client: &Client, key: &str, bucket: &str, data: Vec<u8>) -> Result<()> {
    client
        .put_object()
        .bucket(bucket)
        .key(key)
        .body(ByteStream::from(data))
        .send()
        .await?;
 
    Ok(())
}
pub async fn read_object_from_s3(

    key: &str,
) -> Result<Bytes> {

    let client: Client = make_s3_client().await;
    let _prefix: &str = crate::config::CONFIG.s3_prefix_reader;
    let bucket: &str = crate::config::CONFIG.s3_bucket_reader; 

    let resp = client
        .get_object()
        .bucket(bucket)
        .key(key)
        .send()
        .await?;

    let data = resp.body.collect().await?.into_bytes();
    Ok(data)
}


pub async fn upload_bytes_to_s3_async(
    bucket: &str,
    key: &str,
    bytes: Vec<u8>,
) -> anyhow::Result<()> {
    
    let region_provider = RegionProviderChain::default_provider().or_else("ap-southeast-1");

    let config = aws_config::defaults(BehaviorVersion::latest())
        .region(region_provider)
        .load()
        .await;

    let client = Client::new(&config);


    let body = ByteStream::from(bytes);

    client
        .put_object()
        .bucket(bucket)
        .key(key)
        .body(body)
        .send()
        .await?;

    Ok(())
}


// pub fn upload_bytes_to_s3(bucket: &str, key: &str, bytes: Vec<u8>) -> anyhow::Result<()> {
//     let rt = Runtime::new().context("create tokio runtime")?;
//     println!("{} -- {}",bucket, key);
//     rt.block_on(upload_bytes_to_s3_async(bucket, key, bytes))?;
//     Ok(())
// }

pub async fn upload_bytes_to_s3(
    bucket: &str,
    key: &str,
    bytes: Vec<u8>,
) -> anyhow::Result<()> {
    upload_bytes_to_s3_async(bucket, key, bytes).await?;
    Ok(())
}
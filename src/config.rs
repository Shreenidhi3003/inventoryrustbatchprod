pub const CANDIDATES: [char; 4] = ['\u{1c}', '\u{1d}', '\u{1e}', '\u{1f}']; 

pub struct Config{
    pub candidates: [char; 4],
    pub start_point : &'static str,
    pub end_point : &'static str,
    pub max_rows_per_excel_file:  usize ,

    pub s3_bucket_reader : &'static str,               
    pub s3_bucket_writer : &'static str,               

    pub s3_prefix_writter :&'static str,
    pub s3_prefix_reader :&'static str
}

// s3://anxi-temp-testfiles/DATA_files/Temp/
// s3://anxi-temp-testfiles/EDI-files/ReaderFiles/
// s3://anxi-temp-testfiles/DATA_files/Reader_Files/Inventory/

impl Config{
    pub const  fn new() -> Self{
        Self {
            candidates: ['\u{1c}', '\u{1d}', '\u{1e}', '\u{1f}'],
            start_point :  "UNH",
            end_point   :  "UNT",
            max_rows_per_excel_file : 999_999,
 
            s3_bucket_reader   :  "mh-saas-arms-prod",              
       
            s3_bucket_writer   :  "mh-saas-arms-prod",              
       
            s3_prefix_writter   : "RawData/anxilla-1a-rawdata/InventryCsvRawData",
            s3_prefix_reader    : "RawData/anxilla-1a-rawdata/InventrygzRawData/"
    }
}
}
// s3://anxi-temp-testfiles/DATA_files/Writer_Files/prosessed_inventory/
// s3://anxi-saas-uat-test/rustrawdata/tblrawinventorydata/
pub const CONFIG: Config = Config::new();
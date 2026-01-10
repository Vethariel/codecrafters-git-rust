use std::env;
use std::fs;
use std::io::prelude::*;
use flate2::read::ZlibDecoder;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use sha1::{Sha1, Digest};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args[1] == "init" {
        fs::create_dir(".git").unwrap();
        fs::create_dir(".git/objects").unwrap();
        fs::create_dir(".git/refs").unwrap();
        fs::write(".git/HEAD", "ref: refs/heads/main\n").unwrap();
        println!("Initialized git directory")
    } else if args[1] == "cat-file" {
        if args[2] == "-p"{
            let directory = &args[3][..2];
            let object = &args[3][2..];
            let file = fs::File::open(format!(".git/objects/{}/{}",directory,object)).unwrap();
            let mut decoder = ZlibDecoder::new(file);
            let mut content = String::new();
            decoder.read_to_string(&mut content).unwrap();
            let null_ind = content.find('\0').unwrap();
            let blob_content = &content[null_ind+1..];
            print!("{}",blob_content);
        }
    } else if args[1] == "hash-object"{
        let file: &str = &args[args.len()-1];
        let is_writed: bool = args[2]=="-w";

        let content = fs::read_to_string(file).unwrap();
        let size = fs::metadata(file).unwrap().len();
        let blob_content = format!("blob {}{}{}",size,'\0',&content);

        let mut hasher = Sha1::new();
        hasher.update(&blob_content);
        let result = hasher.finalize();
        let hex_string = format!("{:x}", result);

        if is_writed{
            let dir = format!(".git/objects/{}",&hex_string[..2]);
            fs::create_dir(&dir).unwrap();
            let mut encoder = ZlibEncoder::new(Vec::new(),Compression::default());
            encoder.write_all(&blob_content.as_bytes()).unwrap();
            let compressed_bytes = encoder.finish().unwrap();
            fs::write(format!("{}/{}",&dir,&hex_string[2..]), compressed_bytes).unwrap();
        }

        println!("{}",hex_string);
    } else {
        println!("unknown command: {}", args[1])
    }
}

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use sha1::{Digest, Sha1};
use std::env;
use std::fs;
use std::io::prelude::*;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args[1] == "init" {
        fs::create_dir(".git").unwrap();
        fs::create_dir(".git/objects").unwrap();
        fs::create_dir(".git/refs").unwrap();
        fs::write(".git/HEAD", "ref: refs/heads/main\n").unwrap();
        println!("Initialized git directory")
    } else if args[1] == "cat-file" {
        if args[2] == "-p" {
            let blob_content = read_decoded_file(&args[3]);
            let content = String::from_utf8(blob_content).unwrap();
            let null_ind = content.find('\0').unwrap();
            print!("{}", content[null_ind + 1..].to_string());
        }
    } else if args[1] == "hash-object" {
        let file: &str = &args[args.len() - 1];
        let is_writed: bool = args[2] == "-w";

        let content = fs::read_to_string(file).unwrap();
        let size = fs::metadata(file).unwrap().len();
        let blob_content = format!("blob {}{}{}", size, '\0', &content);

        let mut hasher = Sha1::new();
        hasher.update(&blob_content);
        let result = hasher.finalize();
        let hex_string = format!("{:x}", result);

        if is_writed {
            let dir = format!(".git/objects/{}", &hex_string[..2]);
            fs::create_dir(&dir).unwrap();
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(&blob_content.as_bytes()).unwrap();
            let compressed_bytes = encoder.finish().unwrap();
            fs::write(format!("{}/{}", &dir, &hex_string[2..]), compressed_bytes).unwrap();
        }

        println!("{}", hex_string);
    } else if args[1] == "ls-tree" {
        let tree_sha = &args[args.len() - 1];
        let is_name_only = args[2] == "--name-only";
        let tree_content = read_decoded_file(tree_sha);
        let content_parts = tree_content
            .iter()
            .position(|b| *b == b'\0')
            .map(|index| &tree_content[index + 1..])
            .unwrap();
        let mut name_bytes: Vec<u8> = Vec::new();
        let mut bytes_counter = 0;
        if is_name_only {
            for part in content_parts {
                if *part == b'\0' && bytes_counter == 0 {
                    let text = String::from_utf8(name_bytes.clone()).unwrap();
                    println!("{}", text.split_whitespace().nth(1).unwrap());
                    name_bytes.clear();
                    bytes_counter+=1;
                } else if bytes_counter == 0 {
                    name_bytes.push(*part);
                } else if bytes_counter == 21 {
                    bytes_counter = 0;
                } else {
                    bytes_counter += 1;
                }
            }
        }
    } else {
        println!("unknown command: {}", args[1])
    }
}

fn read_decoded_file(hash: &str) -> Vec<u8> {
    let directory = &hash[..2];
    let object = &hash[2..];
    let file = fs::File::open(format!(".git/objects/{}/{}", directory, object)).unwrap();
    let mut decoder = ZlibDecoder::new(file);
    let mut content = Vec::new();
    decoder.read_to_end(&mut content).unwrap();
    content
}

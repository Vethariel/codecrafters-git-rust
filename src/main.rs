use std::env;
use std::fs;
use std::io::prelude::*;
use flate2::read::ZlibDecoder;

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
    } else {
        println!("unknown command: {}", args[1])
    }
}

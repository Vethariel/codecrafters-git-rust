use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use is_executable::IsExecutable;
use sha1::{Digest, Sha1};
use std::env;
use std::fs;
use std::io::prelude::*;

struct TreeStruct {
    name: String,
    mode: Vec<u8>,
    hash: Vec<u8>,
}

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

        let content = fs::read(file).unwrap();
        let hex_string = create_hash_object(String::from("blob"), content, is_writed);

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
                    bytes_counter += 1;
                } else if bytes_counter == 0 {
                    name_bytes.push(*part);
                } else if bytes_counter == 21 {
                    bytes_counter = 0;
                } else {
                    bytes_counter += 1;
                }
            }
        }
    } else if args[1] == "write-tree" {
        let mut tree_object = Vec::new();
        create_tree_struct(&mut tree_object, ".");

        let tree_hash = create_hash_object(String::from("tree"), tree_object, true);
        println!("{}", tree_hash);
    } else if args[1] == "commit-tree" {
        let mut commit_object = Vec::new();
        let mut parents = String::new();
        if args[3] == "-p" {
            parents = format!("parent {}\n",args[4]);
        }
        commit_object.extend(format!("tree {}\n{}author John Doe <john@example.com> 1234567890 +0000\ncommitter John Doe <john@example.com> 1234567890 +0000\n\n{}\n",args[2],parents,args[&args.len()-1]).as_bytes());
        let commit_hash = create_hash_object(String::from("commit"), commit_object, true);
        println!("{}", commit_hash);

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

fn create_hash_object(content_type: String, content: Vec<u8>, is_writed: bool) -> String {
    let size = content.len();
    let header = format!("{} {}{}", content_type, size, '\0');
    let mut blob_content = header.into_bytes();
    blob_content.extend(&content);

    let mut hasher = Sha1::new();
    hasher.update(&blob_content);
    let result = hasher.finalize();
    let hex_string = format!("{:x}", result);

    if is_writed {
        let dir = format!(".git/objects/{}", &hex_string[..2]);
        fs::create_dir_all(&dir).unwrap();
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&blob_content).unwrap();
        let compressed_bytes = encoder.finish().unwrap();
        fs::write(format!("{}/{}", &dir, &hex_string[2..]), compressed_bytes).unwrap();
    }
    hex_string
}

fn create_tree_struct(tree_object: &mut Vec<u8>, path: &str) {
    let mut tree_struct: Vec<TreeStruct> = Vec::new();
    for entry in fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();
        let entry_path = entry.path();
        let mode: &str;
        let hash: String;
        if entry_path.is_dir() {
            if entry.file_name() == ".git"{
                continue;
            }
            let mut tree_object_recurs = Vec::new();
            create_tree_struct(&mut tree_object_recurs, entry_path.to_str().unwrap());
            hash = create_hash_object(String::from("tree"), tree_object_recurs, true);
            mode = "40000";
        } else {
            if entry_path.is_executable() {
                mode = "100755";
            } else {
                mode = "100644";
            }
            let content = fs::read(&entry_path).unwrap();
            hash = create_hash_object(String::from("blob"), content, true);
        }

        tree_struct.push(TreeStruct {
            name: entry_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            mode: mode.as_bytes().to_vec(),
            hash: decode_hex(&hash).unwrap(),
        });
    }
    tree_struct.sort_by(|a,b| a.name.cmp(&b.name));
    for tree_element in tree_struct{
        tree_object.extend(tree_element.mode);
        tree_object.push(b' ');
        tree_object.extend(tree_element.name.as_bytes());
        tree_object.push(b'\0');
        tree_object.extend(tree_element.hash);
    }
}

fn decode_hex(s: &str) -> Result<Vec<u8>, std::num::ParseIntError> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
        .collect()
}

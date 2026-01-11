use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use is_executable::IsExecutable;
use reqwest::blocking::Client;
use reqwest::header;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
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
            parents = format!("parent {}\n", args[4]);
        }
        commit_object.extend(format!("tree {}\n{}author John Doe <john@example.com> 1234567890 +0000\ncommitter John Doe <john@example.com> 1234567890 +0000\n\n{}\n",args[2],parents,args[&args.len()-1]).as_bytes());
        let commit_hash = create_hash_object(String::from("commit"), commit_object, true);
        println!("{}", commit_hash);
    } else if args[1] == "clone" {
        let mut object_map: HashMap<String, (u8, Vec<u8>)> = HashMap::new();
        let base_url = &args[2];
        let target_dir = &args[3];
        fs::create_dir_all(target_dir).unwrap();
        env::set_current_dir(target_dir).unwrap();
        fs::create_dir(".git").unwrap();
        fs::create_dir(".git/objects").unwrap();
        fs::create_dir(".git/refs").unwrap();
        fs::write(".git/HEAD", "ref: refs/heads/main\n").unwrap();
        let full = format!(
            "{}/info/refs?service=git-upload-pack",
            base_url.trim_end_matches('/')
        );
        let client = Client::new();
        let resp = client.get(full).send().unwrap();
        let resp_bytes = resp.bytes().unwrap().to_vec();
        let hex_jump = std::str::from_utf8(&resp_bytes[..4]).unwrap();
        let jump = u32::from_str_radix(hex_jump, 16).unwrap() as usize;
        let hash = std::str::from_utf8(&resp_bytes[jump + 8..jump + 48]).unwrap();

        let full = format!("{}/git-upload-pack", base_url.trim_end_matches('/'));

        let caps = "side-band-64k thin-pack ofs-delta";
        let want_line = format!("want {} {}\n", hash, caps);

        let mut body = String::new();
        let len = &want_line.len() + 4;

        body.push_str(&format!("{:04x}{}", len, want_line));
        body.push_str("0000"); // flush
        body.push_str("0009done\n"); // end of negotiation
        let body = body.into_bytes();

        let resp = client
            .post(full)
            .header(
                header::CONTENT_TYPE,
                "application/x-git-upload-pack-request",
            )
            .header(header::ACCEPT, "application/x-git-upload-pack-result")
            .body(body)
            .send()
            .unwrap();

        let mut out = Vec::new();
        let mut bytes: Vec<u8> = resp.bytes().unwrap().to_vec();
        while bytes.len() >= 4 {
            let len = u16::from_str_radix(std::str::from_utf8(&bytes[..4]).unwrap(), 16).unwrap()
                as usize;
            bytes = bytes[4..].to_vec();
            if len == 0 {
                break;
            }
            let payload_len = len - 4;
            out.push(bytes[..payload_len].to_vec());
            bytes = bytes[payload_len..].to_vec();
        }
        let mut pack = Vec::new();

        for payload in out {
            if payload == b"NAK\n" {
                continue;
            }
            let channel = payload[0];
            match channel {
                1 => pack.extend_from_slice(&payload[1..]), // pack data
                2 => {}                                     // progress
                3 => {}                                     // error
                _ => {}
            }
        }
        // pack must already be filled with raw packfile bytes (starts with "PACK")
        if pack.len() < 12 || &pack[0..4] != b"PACK" {
            panic!("invalid pack");
        }
        let version = u32::from_be_bytes([pack[4], pack[5], pack[6], pack[7]]);
        let count = u32::from_be_bytes([pack[8], pack[9], pack[10], pack[11]]);
        // cursor starts after header
        let mut idx = 12usize;

        // simple counters for debug
        let mut seen = 0u32;
        for _ in 0..count {
            // read first header byte
            let mut b = pack[idx];
            idx += 1;

            let obj_type = (b >> 4) & 0x7;
            let mut size = (b & 0x0f) as usize;
            let mut shift = 4;

            // continuation bytes for size
            while (b & 0x80) != 0 {
                b = pack[idx];
                idx += 1;
                size |= ((b & 0x7f) as usize) << shift;
                shift += 7;
            }

            if obj_type == 6 {
                // ofs-delta: skip base offset (varint)
                let mut b = pack[idx];
                idx += 1;
                while (b & 0x80) != 0 {
                    b = pack[idx];
                    idx += 1;
                }
            } else if obj_type == 7 {
                // ref-delta: read 20-byte base object id
                let base_oid = &pack[idx..idx + 20];
                let base_hex = base_oid
                    .iter()
                    .map(|b| format!("{:02x}", b))
                    .collect::<String>();
                idx += 20;

                // inflate delta instructions from pack[idx..]
                let mut z = flate2::read::ZlibDecoder::new(&pack[idx..]);
                let mut data = Vec::new();
                z.read_to_end(&mut data).unwrap();
                let consumed = z.total_in() as usize;
                idx += consumed;

                let (base_type, base_data) = object_map.get(&base_hex).unwrap().clone();

                // delta format: first varint = base size, second varint = result size, then instructions
                let mut di = 0usize;
                let mut base_size = 0usize;
                let mut shift = 0;
                loop {
                    let b = data[di];
                    di += 1;
                    base_size |= ((b & 0x7f) as usize) << shift;
                    if (b & 0x80) == 0 {
                        break;
                    }
                    shift += 7;
                }

                let mut result_size = 0usize;
                let mut shift = 0;
                loop {
                    let b = data[di];
                    di += 1;
                    result_size |= ((b & 0x7f) as usize) << shift;
                    if (b & 0x80) == 0 {
                        break;
                    }
                    shift += 7;
                }

                let mut out = Vec::with_capacity(result_size);
                while di < data.len() {
                    let cmd = data[di];
                    di += 1;
                    if (cmd & 0x80) != 0 {
                        let mut off = 0usize;
                        let mut size = 0usize;
                        if cmd & 0x01 != 0 {
                            off |= data[di] as usize;
                            di += 1;
                        }
                        if cmd & 0x02 != 0 {
                            off |= (data[di] as usize) << 8;
                            di += 1;
                        }
                        if cmd & 0x04 != 0 {
                            off |= (data[di] as usize) << 16;
                            di += 1;
                        }
                        if cmd & 0x08 != 0 {
                            off |= (data[di] as usize) << 24;
                            di += 1;
                        }
                        if cmd & 0x10 != 0 {
                            size |= data[di] as usize;
                            di += 1;
                        }
                        if cmd & 0x20 != 0 {
                            size |= (data[di] as usize) << 8;
                            di += 1;
                        }
                        if cmd & 0x40 != 0 {
                            size |= (data[di] as usize) << 16;
                            di += 1;
                        }
                        if size == 0 {
                            size = 0x10000;
                        }
                        out.extend_from_slice(&base_data[off..off + size]);
                    } else if cmd != 0 {
                        out.extend_from_slice(&data[di..di + cmd as usize]);
                        di += cmd as usize;
                    }
                }

                let header = match base_type {
                    1 => "commit",
                    2 => "tree",
                    3 => "blob",
                    4 => "tag",
                    _ => "blob",
                };
                let sha = create_hash_object(header.to_string(), out.clone(), true);
                object_map.insert(sha, (base_type, out));
                seen += 1;
                continue;
            }

            // inflate object data from pack[idx..]
            let mut z = flate2::read::ZlibDecoder::new(&pack[idx..]);
            let mut data = Vec::new();
            z.read_to_end(&mut data).unwrap();
            let consumed = z.total_in() as usize;
            idx += consumed;
            let header = match obj_type {
                1 => "commit",
                2 => "tree",
                3 => "blob",
                4 => "tag",
                _ => "",
            };
            if !header.is_empty() {
                let sha = create_hash_object(header.to_string(), data.clone(), true);
                object_map.insert(sha, (obj_type, data));
            }
            seen += 1;
        }

        fs::create_dir_all(".git/refs/heads").unwrap();
        fs::write(".git/HEAD", "ref: refs/heads/master\n").unwrap();
        fs::write(".git/refs/heads/master", format!("{}\n", hash)).unwrap();

        let commit_obj = read_decoded_file(hash);
        let null_idx = commit_obj.iter().position(|b| *b == 0).unwrap();
        let commit_txt = String::from_utf8(commit_obj[null_idx + 1..].to_vec()).unwrap();
        let tree_line = commit_txt.lines().find(|l| l.starts_with("tree ")).unwrap();
        let root_tree = tree_line[5..].to_string();

        let mut stack = vec![(".".to_string(), root_tree)];
        while let Some((dir, tree_sha)) = stack.pop() {
            let tree_obj = read_decoded_file(&tree_sha);
            let null_idx = tree_obj.iter().position(|b| *b == 0).unwrap();
            let mut i = null_idx + 1;

            while i < tree_obj.len() {
                let mode_start = i;
                while tree_obj[i] != b' ' {
                    i += 1;
                }
                let mode = &tree_obj[mode_start..i];
                i += 1;

                let name_start = i;
                while tree_obj[i] != b'\0' {
                    i += 1;
                }
                let name = String::from_utf8(tree_obj[name_start..i].to_vec()).unwrap();
                i += 1;

                let sha_bytes = &tree_obj[i..i + 20];
                let sha = sha_bytes
                    .iter()
                    .map(|b| format!("{:02x}", b))
                    .collect::<String>();
                i += 20;

                let path = if dir == "." {
                    name.clone()
                } else {
                    format!("{}/{}", dir, name)
                };

                if mode[0] == b'4' {
                    fs::create_dir_all(&path).unwrap();
                    stack.push((path, sha));
                } else {
                    let blob = read_decoded_file(&sha);
                    let null_idx = blob.iter().position(|b| *b == 0).unwrap();
                    fs::write(&path, &blob[null_idx + 1..]).unwrap();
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
            if entry.file_name() == ".git" {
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
    tree_struct.sort_by(|a, b| a.name.cmp(&b.name));
    for tree_element in tree_struct {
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

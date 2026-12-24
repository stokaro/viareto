// What Windows shows about a program: its icon, name, version and publisher.
// The build scripts of the two programs include this file. They write the
// resource file themselves, because no resource compiler is there on a system
// that only checks the code for Windows.
//
// The format: <https://learn.microsoft.com/en-us/windows/win32/menurc/resource-file-formats>

use std::path::{Path, PathBuf};
use std::{env, fs};

const ICON: u16 = 3;
const GROUP_ICON: u16 = 14;
const VERSION: u16 = 16;
/// Windows and WinUI look for the icon of the program under this number.
const APPLICATION: u16 = 32512;
/// English (United States), in UTF-16.
const LANGUAGE: u16 = 0x0409;
const TEXTS: &str = "040904B0";

/// Links the resources into the program, when it is built for Windows.
fn describe(program: &str, description: &str, icon: Option<&str>) {
    println!("cargo::rerun-if-changed=../../release/windows/resource.rs");
    if let Some(icon) = icon {
        println!("cargo::rerun-if-changed={icon}");
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    // A resource file begins with an empty resource.
    let mut file = Vec::new();
    add(&mut file, 0, 0, 0, &[]);
    if let Some(icon) = icon {
        icons(&mut file, Path::new(icon));
    }
    add(&mut file, VERSION, 1, 0x30, &version(program, description));
    let path = PathBuf::from(env::var_os("OUT_DIR").expect("a build script has a folder"));
    let path = path.join("program.res");
    fs::write(&path, file).expect("the folder takes a file");
    println!("cargo::rustc-link-arg-bins={}", path.display());
}

fn words(file: &mut Vec<u8>, words: &[u16]) {
    file.extend(words.iter().flat_map(|word| word.to_le_bytes()));
}

fn double(file: &mut Vec<u8>, number: u32) {
    file.extend(number.to_le_bytes());
}

fn align(file: &mut Vec<u8>) {
    file.resize(file.len().next_multiple_of(4), 0);
}

fn length(data: &[u8]) -> u32 {
    u32::try_from(data.len()).expect("a resource is small")
}

fn add(file: &mut Vec<u8>, kind: u16, number: u16, flags: u16, data: &[u8]) {
    double(file, length(data));
    double(file, 32);
    words(file, &[0xFFFF, kind, 0xFFFF, number]);
    double(file, 0);
    words(file, &[flags, if kind == 0 { 0 } else { LANGUAGE }]);
    double(file, 0);
    double(file, 0);
    file.extend(data);
    align(file);
}

/// An `.ico` file has a list and the pictures. In a program each picture is a
/// resource, and the list names them by number instead of place.
fn icons(file: &mut Vec<u8>, path: &Path) {
    let ico = fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut list = ico[..6].to_vec();
    for number in 0..count {
        let entry = &ico[6 + 16 * usize::from(number)..][..16];
        let place = |at: usize| {
            let bytes = entry[at..at + 4].try_into().expect("four bytes");
            u32::from_le_bytes(bytes) as usize
        };
        add(
            file,
            ICON,
            number + 1,
            0x1010,
            &ico[place(12)..][..place(8)],
        );
        list.extend(&entry[..12]);
        words(&mut list, &[number + 1]);
    }
    add(file, GROUP_ICON, APPLICATION, 0x1030, &list);
}

/// <https://learn.microsoft.com/en-us/windows/win32/menurc/vs-versioninfo>
fn version(program: &str, description: &str) -> Vec<u8> {
    let version = env::var("CARGO_PKG_VERSION").expect("Cargo says the version");
    let number = |name: &str| {
        let part = env::var(format!("CARGO_PKG_VERSION_{name}"));
        part.ok().and_then(|part| part.parse::<u32>().ok())
    };
    let [major, minor, patch] =
        ["MAJOR", "MINOR", "PATCH"].map(|name| number(name).expect("Cargo says the version"));
    let is_early = !env::var("CARGO_PKG_VERSION_PRE")
        .unwrap_or_default()
        .is_empty();
    let (high, low) = (major << 16 | minor, patch << 16);
    let mut fixed = Vec::new();
    for field in [
        0xFEEF_04BD, // the mark of this structure, and its version
        0x0001_0000,
        high, // of the file
        low,
        high, // of the product
        low,
        0x3F, // the flags that count, and those that are set
        if is_early { 2 } else { 0 },
        0x0004_0004, // Windows NT
        1,           // a program
        0,
        0,
        0,
    ] {
        double(&mut fixed, field);
    }
    let texts = [
        ("CompanyName", "Stokaro"),
        ("FileDescription", description),
        ("FileVersion", &version),
        ("InternalName", program),
        ("LegalCopyright", "Copyright (c) 2026 Stokaro"),
        ("OriginalFilename", &format!("{program}.exe")),
        ("ProductName", "Viareto"),
        ("ProductVersion", &version),
    ];
    let mut translation = Vec::new();
    words(&mut translation, &[LANGUAGE, 1200]);

    let mut block = Vec::new();
    node(
        &mut block,
        "VS_VERSION_INFO",
        Value::Bytes(&fixed),
        |block| {
            node(block, "StringFileInfo", Value::None, |block| {
                node(block, TEXTS, Value::None, |block| {
                    for (name, text) in texts {
                        node(block, name, Value::Text(text), |_| {});
                    }
                });
            });
            node(block, "VarFileInfo", Value::None, |block| {
                node(block, "Translation", Value::Bytes(&translation), |_| {});
            });
        },
    );
    block
}

enum Value<'a> {
    None,
    Text(&'a str),
    Bytes(&'a [u8]),
}

/// A node has its length, the length and kind of its value, its name, the
/// value and more nodes.
fn node(block: &mut Vec<u8>, name: &str, value: Value<'_>, more: impl FnOnce(&mut Vec<u8>)) {
    let utf16 = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let short = |length: usize| u16::try_from(length).expect("a text is short");
    align(block);
    let start = block.len();
    let (length, is_text) = match &value {
        Value::None => (0, 1),
        Value::Text(text) => (utf16(text).len(), 1),
        Value::Bytes(bytes) => (bytes.len(), 0),
    };
    words(block, &[0, short(length), is_text]);
    words(block, &utf16(name));
    match value {
        Value::None => {}
        Value::Text(text) => {
            align(block);
            words(block, &utf16(text));
        }
        Value::Bytes(bytes) => {
            align(block);
            block.extend(bytes);
        }
    }
    more(block);
    let length = short(block.len() - start).to_le_bytes();
    block[start..start + 2].copy_from_slice(&length);
}

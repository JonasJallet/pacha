use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;

use serde_json::{Value, json};

const CALL: u8 = 1;
const RETURN: u8 = 2;
const ERROR: u8 = 3;
const HEADER: &str = "yyyyuua(yv)";
const FIELDS_AT: usize = 12;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Place<'a> {
    pub(crate) name: &'a str,
    pub(crate) path: &'a str,
    pub(crate) interface: &'a str,
}

const DAEMON: Place = Place {
    name: "org.freedesktop.DBus",
    path: "/org/freedesktop/DBus",
    interface: "org.freedesktop.DBus",
};

pub(crate) struct Bus {
    stream: UnixStream,
    serial: u32,
}

impl Bus {
    pub(crate) fn open() -> Bus {
        let address = env::var("DBUS_SESSION_BUS_ADDRESS").expect("a session bus");
        let path = address
            .split([':', ','])
            .find_map(|part| part.strip_prefix("path="))
            .expect("a bus that has a path");
        let mut stream = UnixStream::connect(path).expect("the session bus");
        let user = fs::metadata("/proc/self").unwrap().uid().to_string();
        let user = user
            .bytes()
            .fold(String::new(), |user, digit| format!("{user}{digit:02x}"));
        let hello = format!("\0AUTH EXTERNAL {user}\r\nBEGIN\r\n");
        stream.write_all(hello.as_bytes()).unwrap();
        let mut answer = [0];
        while answer != *b"\n" {
            stream.read_exact(&mut answer).expect("the bus lets us in");
        }
        let mut bus = Bus { stream, serial: 0 };
        bus.call(DAEMON, "Hello", "", &json!([])).unwrap();
        bus
    }

    pub(crate) fn call(
        &mut self,
        place: Place,
        member: &str,
        kinds: &str,
        values: &Value,
    ) -> Result<Value, String> {
        self.serial += 1;
        let mut body = Vec::new();
        write(&mut body, &format!("({kinds})"), values);
        let fields = json!([
            [1, ["o", place.path]],
            [2, ["s", place.interface]],
            [3, ["s", member]],
            [6, ["s", place.name]],
            [8, ["g", kinds]],
        ]);
        let mut message = Vec::new();
        let header = json!([b'l', CALL, 0, 1, body.len(), self.serial, fields]);
        write(&mut message, &format!("({HEADER})"), &header);
        pad(&mut message, 8);
        message.extend(body);
        self.stream.write_all(&message).unwrap();
        loop {
            let (kind, fields, body) = self.next_message();
            let field = |code: u8| {
                let mut fields = fields.as_array().unwrap().iter();
                fields.find(|field| field[0] == code).map(|field| &field[1])
            };
            if field(5) != Some(&json!(self.serial)) {
                continue;
            }
            let kinds = field(8).and_then(Value::as_str).unwrap_or_default();
            let values = Reader::new(&body).read(&format!("({kinds})"));
            match kind {
                RETURN => return Ok(values),
                ERROR => return Err(format!("{member}: {values}")),
                _ => {}
            }
        }
    }

    fn next_message(&mut self) -> (u8, Value, Vec<u8>) {
        let mut header = vec![0; FIELDS_AT + 4];
        self.stream.read_exact(&mut header).expect("the bus");
        let size = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap()) as usize;
        let body = size(4);
        let whole = (header.len() + size(FIELDS_AT)).next_multiple_of(8);
        let start = header.len();
        header.resize(whole, 0);
        self.stream.read_exact(&mut header[start..]).unwrap();
        let mut content = vec![0; body];
        self.stream.read_exact(&mut content).unwrap();
        let mut fields = Reader::new(&header);
        fields.at = FIELDS_AT;
        (header[1], fields.read("a(yv)"), content)
    }
}

fn whole(kinds: &str) -> usize {
    match kinds.as_bytes()[0] {
        b'a' => 1 + whole(&kinds[1..]),
        b'(' | b'{' => {
            let mut depth = 0;
            let end = kinds.bytes().position(|kind| {
                depth += match kind {
                    b'(' | b'{' => 1,
                    b')' | b'}' => -1,
                    _ => 0,
                };
                depth == 0
            });
            end.expect("a closed group") + 1
        }
        _ => 1,
    }
}

fn members(group: &str) -> impl Iterator<Item = &str> {
    let mut left = &group[1..group.len() - 1];
    std::iter::from_fn(move || {
        if left.is_empty() {
            return None;
        }
        let (first, rest) = left.split_at(whole(left));
        left = rest;
        Some(first)
    })
}

fn alignment(kind: &str) -> usize {
    match kind.as_bytes()[0] {
        b'y' | b'g' | b'v' => 1,
        b'n' | b'q' => 2,
        b'x' | b't' | b'd' | b'(' | b'{' => 8,
        _ => 4,
    }
}

fn pad(out: &mut Vec<u8>, step: usize) {
    out.resize(out.len().next_multiple_of(step), 0);
}

fn write(out: &mut Vec<u8>, kind: &str, value: &Value) {
    pad(out, alignment(kind));
    match kind.as_bytes()[0] {
        b'y' => out.push(value.as_u64().unwrap() as u8),
        b'b' => out.extend(u32::from(value.as_bool().unwrap()).to_le_bytes()),
        b'i' => out.extend((value.as_i64().unwrap() as i32).to_le_bytes()),
        b'u' => out.extend((value.as_u64().unwrap() as u32).to_le_bytes()),
        b'd' => out.extend(value.as_f64().unwrap().to_le_bytes()),
        b's' | b'o' => {
            let text = value.as_str().unwrap();
            out.extend((text.len() as u32).to_le_bytes());
            out.extend(text.bytes().chain([0]));
        }
        b'g' => {
            let text = value.as_str().unwrap();
            out.push(text.len() as u8);
            out.extend(text.bytes().chain([0]));
        }
        b'v' => {
            write(out, "g", &value[0]);
            write(out, value[0].as_str().unwrap(), &value[1]);
        }
        b'a' => {
            let size_at = out.len();
            out.extend([0; 4]);
            pad(out, alignment(&kind[1..]));
            let start = out.len();
            for item in value.as_array().unwrap() {
                write(out, &kind[1..], item);
            }
            let size = (out.len() - start) as u32;
            out[size_at..size_at + 4].copy_from_slice(&size.to_le_bytes());
        }
        b'(' | b'{' => {
            for (kind, value) in members(kind).zip(value.as_array().unwrap()) {
                write(out, kind, value);
            }
        }
        _ => panic!("cannot send a {kind}"),
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Reader<'a> {
        Reader { bytes, at: 0 }
    }

    fn take<const SIZE: usize>(&mut self) -> [u8; SIZE] {
        self.at += SIZE;
        self.bytes[self.at - SIZE..self.at].try_into().unwrap()
    }

    fn text(&mut self, size: usize) -> Value {
        self.at += size + 1;
        String::from_utf8_lossy(&self.bytes[self.at - size - 1..self.at - 1]).into()
    }

    fn read(&mut self, kind: &str) -> Value {
        self.at = self.at.next_multiple_of(alignment(kind));
        match kind.as_bytes()[0] {
            b'y' => u8::from_le_bytes(self.take()).into(),
            b'b' => (u32::from_le_bytes(self.take()) != 0).into(),
            b'n' => i16::from_le_bytes(self.take()).into(),
            b'q' => u16::from_le_bytes(self.take()).into(),
            b'i' => i32::from_le_bytes(self.take()).into(),
            b'u' | b'h' => u32::from_le_bytes(self.take()).into(),
            b'x' => i64::from_le_bytes(self.take()).into(),
            b't' => u64::from_le_bytes(self.take()).into(),
            b'd' => f64::from_le_bytes(self.take()).into(),
            b's' | b'o' => {
                let size = u32::from_le_bytes(self.take());
                self.text(size as usize)
            }
            b'g' => {
                let size = u8::from_le_bytes(self.take());
                self.text(usize::from(size))
            }
            b'v' => {
                let kind = self.read("g");
                self.read(kind.as_str().unwrap())
            }
            b'a' => {
                let size = u32::from_le_bytes(self.take()) as usize;
                self.at = self.at.next_multiple_of(alignment(&kind[1..]));
                let end = self.at + size;
                let mut items = Vec::new();
                while self.at < end {
                    items.push(self.read(&kind[1..]));
                }
                items.into()
            }
            b'(' | b'{' => members(kind).map(|kind| self.read(kind)).collect(),
            _ => panic!("cannot read a {kind}"),
        }
    }
}

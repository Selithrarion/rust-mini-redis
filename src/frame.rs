use bytes::{Buf, Bytes};
use std::io::Cursor;
use std::string::FromUtf8Error;
use std::str::Utf8Error;

#[derive(Clone, Debug)]
pub enum Frame {
    Simple(String),    // +OK\r\n
    Error(String),     // -Error message\r\n
    Integer(u64),      // :1000\r\n
    Bulk(Bytes),       // $6\r\nfoobar\r\n
    Null,              // $-1\r\n
    Array(Vec<Frame>), // *2\r\n...\r\n
}

#[derive(Debug)]
pub enum Error {
    Incomplete,
    Other(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Incomplete => write!(f, "stream ended early"),
            Error::Other(s) => write!(f, "{}", s),
        }
    }
}

impl From<String> for Error {
    fn from(s: String) -> Self {
        Error::Other(s)
    }
}

impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Error::Other(s.to_string())
    }
}

impl From<FromUtf8Error> for Error {
    fn from(_: FromUtf8Error) -> Self {
        Error::Other("Invalid UTF-8".into())
    }
}

impl From<Utf8Error> for Error {
    fn from(_: Utf8Error) -> Self {
        Error::Other("Invalid UTF-8".into())
    }
}

impl Frame {
    pub fn parse(src: &mut Cursor<&[u8]>) -> Result<Frame, Error> {
        if !src.has_remaining() {
            return Err(Error::Incomplete);
        }

        match src.chunk()[0] {
            b'+' => {
                src.advance(1);
                let line = get_line(src)?.to_vec();
                let string = String::from_utf8(line)?;
                Ok(Frame::Simple(string))
            }
            b'-' => {
                src.advance(1);
                let line = get_line(src)?.to_vec();
                let string = String::from_utf8(line)?;
                Ok(Frame::Error(string))
            }
            b':' => {
                src.advance(1);
                let len = get_decimal(src)?;
                Ok(Frame::Integer(len))
            }
            b'$' => {
                src.advance(1);
                let len = get_decimal(src)? as usize;

                if src.remaining() < len + 2 {
                    return Err(Error::Incomplete);
                }

                let data = Bytes::copy_from_slice(&src.chunk()[..len]);

                src.advance(len + 2);

                Ok(Frame::Bulk(data))
            }
            b'*' => {
                src.advance(1);
                let len = get_decimal(src)? as usize;
                let mut out = Vec::with_capacity(len);
                for _ in 0..len {
                    let frame = Frame::parse(src)?;
                    out.push(frame);
                }
                Ok(Frame::Array(out))
            }
            _ => Err("protocol error; invalid frame type byte".into()),
        }
    }
}

fn get_line<'a>(src: &mut Cursor<&'a [u8]>) -> Result<&'a [u8], Error> {
    let start = src.position() as usize;
    let end = src.get_ref().len();

    for i in start..end - 1 {
        if src.get_ref()[i] == b'\r' && src.get_ref()[i + 1] == b'\n' {
            src.set_position((i + 2) as u64);
            return Ok(&src.get_ref()[start..i]);
        }
    }
    Err(Error::Incomplete)
}

fn get_decimal(src: &mut Cursor<&[u8]>) -> Result<u64, Error> {
    let line = get_line(src)?;
    let s = std::str::from_utf8(line)?;
    match s.parse::<u64>() {
        Ok(n) => Ok(n),
        Err(_) => Err("Invalid integer format".into()),
    }
}
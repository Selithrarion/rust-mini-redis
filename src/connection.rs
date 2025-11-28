use tokio::net::TcpStream;
use tokio::io::{BufWriter, AsyncReadExt, AsyncWriteExt};
use bytes::{BytesMut, Buf};
use std::io::Cursor;
use crate::frame;

const MAX_BUFFER_SIZE: usize = 1024 * 1024;

pub struct Connection {
    stream: BufWriter<TcpStream>,
    buffer: BytesMut,
}

impl Connection {
    pub fn new(stream: TcpStream) -> Connection {
        Connection {
            stream: BufWriter::new(stream),
            buffer: BytesMut::with_capacity(4096),
        }
    }

    pub async fn read_frame(&mut self) -> Option<frame::Frame> {
        loop {
            if let Some(frame) = self.parse_frame() {
                return Some(frame);
            }

            if self.buffer.len() > MAX_BUFFER_SIZE {
                return None;
            }

            if 0 == self.stream.read_buf(&mut self.buffer).await.ok()? {
                return None;
            }
        }
    }

    fn parse_frame(&mut self) -> Option<frame::Frame> {
        let mut cursor = Cursor::new(&self.buffer[..]);

        match frame::Frame::parse(&mut cursor) {
            Ok(frame) => {
                let len = cursor.position() as usize;
                self.buffer.advance(len);
                Some(frame)
            }
            Err(frame::Error::Incomplete) => None,
            Err(e) => {
                println!("Protocol Error: {:?}", e);
                None
            }
        }
    }

    pub async fn write_frame(&mut self, frame: &frame::Frame) -> std::io::Result<()> {
        match frame {
            frame::Frame::Simple(val) => { // +OK\r\n
                self.stream.write_u8(b'+').await?;
                self.stream.write_all(val.as_bytes()).await?;
                self.stream.write_all(b"\r\n").await?;
            }
            frame::Frame::Error(val) => { // -Error message\r\n
                self.stream.write_u8(b'-').await?;
                self.stream.write_all(val.as_bytes()).await?;
                self.stream.write_all(b"\r\n").await?;
            }
            frame::Frame::Integer(val) => { // :1000\r\n
                self.stream.write_u8(b':').await?;
                self.stream.write_all(val.to_string().as_bytes()).await?;
                self.stream.write_all(b"\r\n").await?;
            }
            frame::Frame::Bulk(val) => { // $6\r\nfoobar\r\n
                self.stream.write_u8(b'$').await?;
                self.stream.write_all(val.len().to_string().as_bytes()).await?;
                self.stream.write_all(b"\r\n").await?;
                self.stream.write_all(val).await?;
                self.stream.write_all(b"\r\n").await?;
            }
            frame::Frame::Null => { // $-1\r\n
                self.stream.write_all(b"$-1\r\n").await?;
            }
            frame::Frame::Array(_) => unimplemented!(),
        }
        self.stream.flush().await?;
        Ok(())
    }
}
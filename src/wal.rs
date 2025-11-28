use bytes::Bytes;
use std::fs::{File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Write};
use byteorder::{BigEndian, ReadBytesExt};
use std::path::Path;
use crate::db::{Db, WalCommand};

pub struct Wal {
    writer: BufWriter<File>,
}

impl Wal {
    pub fn new(path: impl AsRef<Path>) -> io::Result<Self> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;

        Ok(Self {
            writer: BufWriter::new(file),
        })
    }

    pub fn log_set_batch(&mut self, batch: &[WalCommand]) -> io::Result<()> {
        for cmd in batch.iter() {
            let WalCommand::Set { key, val, .. } = cmd;
            self.writer.write_all(&(key.len() as u32).to_be_bytes())?;
            self.writer.write_all(key.as_bytes())?;

            self.writer.write_all(&(val.len() as u32).to_be_bytes())?;
            self.writer.write_all(val)?;
        }

        self.writer.flush()
    }

    pub fn restore_from_wal(path: impl AsRef<Path>, db: &Db) -> io::Result<()> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(ref e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };

        let mut reader = BufReader::new(file);

        loop {
            let key_len = match reader.read_u32::<BigEndian>() {
                Ok(len) => len as usize,
                Err(ref e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(e),
            };

            let mut key_buf = vec![0; key_len];
            reader.read_exact(&mut key_buf)?;
            let key = String::from_utf8(key_buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

            let val_len = reader.read_u32::<BigEndian>()? as usize;
            let mut val_buf = vec![0; val_len];
            reader.read_exact(&mut val_buf)?;

            db.map.insert(key, Bytes::from(val_buf));
        }

        Ok(())
    }
}
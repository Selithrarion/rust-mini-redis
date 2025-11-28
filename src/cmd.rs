use crate::frame::{Frame, Error};
use crate::db::{Db, SharedMap};
use crate::db::WalCommand;
use bytes::Bytes;

#[derive(Debug)]
pub enum Command {
    Get(Get),
    Set(Set),
    Unknown(Unknown),
}

impl Command {
    pub fn from_frame(frame: Frame) -> Result<Command, Error> {
        let mut parse = Parse::new(frame)?;

        let command_name = parse.next_string()?.to_lowercase();

        let command = match command_name.as_str() {
            "get" => Command::Get(Get::parse_frames(&mut parse)?),
            "set" => Command::Set(Set::parse_frames(&mut parse)?),
            _ => Command::Unknown(Unknown::new(command_name)),
        };

         parse.finish()?;

        Ok(command)
    }

    pub async fn apply(self, db: &crate::db::Db, dst: &mut crate::connection::Connection) -> crate::Result<()> {
        use Command::*;
        match self {
            Get(cmd) => cmd.apply(&db.map, dst).await,
            Set(cmd) => cmd.apply(db, dst).await,
            Unknown(cmd) => cmd.apply(dst).await,
        }
    }
}

struct Parse {
    parts: std::vec::IntoIter<Frame>,
}

impl Parse {
    fn new(frame: Frame) -> Result<Parse, Error> {
        let array = match frame {
            Frame::Array(array) => array,
            _ => return Err(format!("protocol error; expected array, got {:?}", frame).into()),
        };
        Ok(Parse { parts: array.into_iter() })
    }

    fn next_string(&mut self) -> Result<String, Error> {
        match self.parts.next() {
            Some(Frame::Simple(s)) => Ok(s),
            Some(Frame::Bulk(data)) => std::str::from_utf8(&data[..])
                .map(|s| s.to_string())
                .map_err(|_| "protocol error; invalid string".into()),
            None => Err("protocol error; unexpected end of frame".into()),
            _ => Err("protocol error; expected simple frame or bulk frame".into()),
        }
    }

    fn next_bytes(&mut self) -> Result<Bytes, Error> {
        match self.parts.next() {
            Some(Frame::Simple(s)) => Ok(Bytes::from(s)),
            Some(Frame::Bulk(data)) => Ok(data),
            None => Err("protocol error; unexpected end of frame".into()),
            _ => Err("protocol error; expected simple frame or bulk frame".into()),
        }
    }

    fn finish(&mut self) -> Result<(), Error> {
        if self.parts.next().is_none() {
            Ok(())
        } else {
            Err("protocol error; expected end of frame".into())
        }
    }
}

#[derive(Debug)]
pub struct Get {
    key: String,
}

impl Get {
    fn parse_frames(parse: &mut Parse) -> Result<Get, Error> {
        let key = parse.next_string()?;
        Ok(Get { key })
    }

    async fn apply(self, db_map: &SharedMap, dst: &mut crate::connection::Connection) -> crate::Result<()> {
        let response = match db_map.get(&self.key) {
            Some(value) => Frame::Bulk(value.clone()),
            None => Frame::Null,
        };
        dst.write_frame(&response).await?;
        Ok(())
    }
}

#[derive(Debug)]
pub struct Set {
    key: String,
    value: Bytes,
}

impl Set {
    fn parse_frames(parse: &mut Parse) -> Result<Set, Error> {
        let key = parse.next_string()?;
        let value = parse.next_bytes()?;
        Ok(Set { key, value })
    }

    async fn apply(self, db: &Db, dst: &mut crate::connection::Connection) -> crate::Result<()> {
        let (resp_tx, resp_rx) = tokio::sync::oneshot::channel();

        let cmd = WalCommand::Set {
            key: self.key.clone(),
            val: self.value.clone(),
            resp: resp_tx,
        };

        db.wal_sender.send(cmd).await?;
        resp_rx.await??;

        db.map.insert(self.key, self.value);

        let response = Frame::Simple("OK".to_string());
        dst.write_frame(&response).await?;
        Ok(())
    }
}

#[derive(Debug)]
pub struct Unknown {
    command_name: String,
}

impl Unknown {
    fn new(key: impl Into<String>) -> Unknown {
        Unknown { command_name: key.into() }
    }

    async fn apply(self, dst: &mut crate::connection::Connection) -> crate::Result<()> {
        let msg = format!("unknown command '{}'", self.command_name);
        let response = Frame::Error(msg);
        dst.write_frame(&response).await?;
        Ok(())
    }
}
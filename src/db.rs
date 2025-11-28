use std::sync::Arc;
use bytes::Bytes;
use dashmap::DashMap;
use tokio::sync::{mpsc, oneshot};
use crate::wal::Wal;

pub type SharedMap = Arc<DashMap<String, Bytes>>;

#[derive(Debug)]
pub enum WalCommand {
    Set {
        key: String,
        val: Bytes,
        resp: oneshot::Sender<crate::Result<()>>,
    },
}

#[derive(Clone)]
pub struct Db {
    pub map: SharedMap,
    pub wal_sender: mpsc::Sender<WalCommand>,
}

pub fn new() -> Db {
    let (tx, mut rx) = mpsc::channel(32);

    tokio::task::spawn_blocking(move || {
        let mut wal = Wal::new("mini-redis.wal").expect("Failed to open WAL file");

        let mut batch = Vec::with_capacity(32);

        loop {
            match rx.blocking_recv() {
                Some(cmd) => batch.push(cmd),
                None => break,
            }

            while batch.len() < 32 {
                match rx.try_recv() {
                    Ok(cmd) => batch.push(cmd),
                    Err(_) => break,
                }
            }

            let res = wal.log_set_batch(&batch);

            for cmd in batch.drain(..) {
                let WalCommand::Set { resp, .. } = cmd;
                match &res {
                    Ok(_) => {
                        let _ = resp.send(Ok(()));
                    }
                    Err(e) => {
                        let _ = resp.send(Err(e.to_string().into()));
                    }
                }
            }
        }
    });

    Db {
        map: Arc::new(DashMap::new()),
        wal_sender: tx,
    }
}
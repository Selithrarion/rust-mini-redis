use tokio::net::{TcpListener, TcpStream};
use crate::connection::Connection;
use crate::frame::Frame;
use crate::cmd::Command;

use tracing::instrument;

mod connection;
mod frame;
mod db;
mod cmd;
mod wal;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[tokio::main]
async fn main() {
    console_subscriber::init();

    let db = db::new();

    println!("-> Restoring database from WAL...");
    wal::Wal::restore_from_wal("mini-redis.wal", &db).expect("Failed to restore from WAL");

    let listener = TcpListener::bind("127.0.0.1:6379").await.unwrap();

    println!("🚀 Mini-Redis server running on 127.0.0.1:6379");
    println!("📡 Tokio-console server listening on 127.0.0.1:6669");

    loop {
        let (socket, addr) = listener.accept().await.unwrap();

        let db = db.clone();

        tokio::spawn(async move {
            if let Err(e) = process(socket, db, addr).await {
                eprintln!("[ERROR] Connection closed with error: {:?}", e);
            }
        });
    }
}

#[instrument(skip(socket, db), fields(client = ?addr))]
async fn process(socket: TcpStream, db: crate::db::Db, addr: std::net::SocketAddr) -> crate::Result<()> {
    let mut conn = Connection::new(socket);

    while let Some(frame) = conn.read_frame().await {
        let cmd = match Command::from_frame(frame) {
            Ok(cmd) => cmd,
            Err(e) => {
                let err_frame = Frame::Error(e.to_string());
                conn.write_frame(&err_frame).await?;
                continue;
            }
        };

        cmd.apply(&db, &mut conn).await?;
    }

    Ok(())
}
use tokio::net::TcpStream;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use std::time::Instant;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::time::{self, Duration};
use tokio::sync::Barrier;

const CLIENTS: usize = 50;
const REQUESTS_PER_CLIENT: usize = 10000;

#[tokio::main]
async fn main() {
    let total_requests = CLIENTS * REQUESTS_PER_CLIENT;
    println!("🚀 Starting benchmark: {} clients, {} total reqs", CLIENTS, total_requests);

    let barrier = Arc::new(Barrier::new(CLIENTS + 1));
    let counter = Arc::new(AtomicU64::new(0));
    let mut handles = vec![];

    let start = Instant::now();

    let reporter_counter = counter.clone();
    let reporter_start = start.clone();
    let reporter_handle = tokio::spawn(async move {
        let mut interval = time::interval(Duration::from_secs(5));
        loop {
            interval.tick().await;
            let elapsed = reporter_start.elapsed();
            let count = reporter_counter.load(Ordering::Relaxed);
            let rps = count as f64 / elapsed.as_secs_f64();
            println!(
                "  -> Intermediate: {:.2?} elapsed, {} reqs, {:.0} RPS",
                elapsed, count, rps
            );
        }
    });

    for i in 0..CLIENTS {
        let c_barrier = barrier.clone();
        let c_counter = counter.clone();

        handles.push(tokio::spawn(async move {
            let mut stream = TcpStream::connect("127.0.0.1:6379").await.unwrap();

            c_barrier.wait().await;

            let mut buf = [0u8; 1024];

            for j in 0..REQUESTS_PER_CLIENT {
                let key = format!("key-{}-{}", i, j);
                let val = format!("val-{}", j);
                let cmd = format!("*3\r\n$3\r\nSET\r\n${}\r\n{}\r\n${}\r\n{}\r\n", key.len(), key, val.len(), val);

                stream.write_all(cmd.as_bytes()).await.unwrap();
                stream.read(&mut buf).await.unwrap();
                c_counter.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }

    barrier.wait().await;

    for h in handles {
        h.await.unwrap();
    }

    reporter_handle.abort();

    let duration = start.elapsed();
    let rps = total_requests as f64 / duration.as_secs_f64();

    println!("✅ Done in {:.2?}", duration);
    println!("🔥 RPS: {:.0} requests/sec", rps);
}
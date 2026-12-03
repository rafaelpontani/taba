use std::sync::atomic::AtomicBool;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use super::*;

/// A protocol of text lines, only for the tests: it greets, echoes each line and says `bye` when the node closes it.
struct Lines;

impl Protocol for Lines {
    fn name(&self) -> &'static str {
        "lines"
    }

    fn serve(
        self: Arc<Self>,
        io: Box<dyn Io>,
        _peer: SocketAddr,
        mut closing: watch::Receiver<bool>,
    ) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            let (read, mut write) = tokio::io::split(io);
            let mut lines = BufReader::new(read).lines();
            let _ = write.write_all(b"hello\n").await;
            loop {
                tokio::select! {
                    () = closed(&mut closing) => {
                        let _ = write.write_all(b"bye\n").await;
                        return;
                    }
                    line = lines.next_line() => match line {
                        Ok(Some(line)) => { let _ = write.write_all(format!("{line}\n").as_bytes()).await; }
                        _ => return,
                    },
                }
            }
        })
    }

    fn refuse(
        self: Arc<Self>,
        mut io: Box<dyn Io>,
        reason: &'static str,
    ) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            let _ = io.write_all(format!("refused {reason}\n").as_bytes()).await;
        })
    }
}

async fn first_line(stream: &mut BufReader<TcpStream>) -> String {
    let mut line = String::new();
    stream.read_line(&mut line).await.unwrap();
    line.trim().to_owned()
}

/// UC: UC-GTW-034
#[tokio::test]
async fn above_the_limit_a_connection_is_refused_and_the_drain_says_goodbye_to_the_others() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let draining = Arc::new(AtomicBool::new(false));
    let flag = draining.clone();
    let server = tokio::spawn(serve(
        listener,
        Arc::new(Lines),
        Limits {
            max_connections: 1,
            accept_rate: 0,
            drain_timeout: Duration::from_secs(5),
            node: "test".into(),
        },
        None,
        Arc::new(move || flag.load(Ordering::SeqCst)),
        CancellationToken::new(),
    ));
    let mut first = BufReader::new(TcpStream::connect(addr).await.unwrap());
    assert_eq!(first_line(&mut first).await, "hello");
    first.get_mut().write_all(b"ping\n").await.unwrap();
    assert_eq!(first_line(&mut first).await, "ping");

    let mut second = BufReader::new(TcpStream::connect(addr).await.unwrap());
    assert_eq!(first_line(&mut second).await, "refused max-connections");

    draining.store(true, Ordering::SeqCst);
    assert_eq!(first_line(&mut first).await, "bye");
    server.await.unwrap();
    assert!(TcpStream::connect(addr).await.is_err(), "the port closed");
}

/// UC: UC-GTW-034
#[tokio::test]
async fn the_accept_rate_refuses_a_burst() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let cancel = CancellationToken::new();
    let server = tokio::spawn(serve(
        listener,
        Arc::new(Lines),
        Limits {
            max_connections: 100,
            accept_rate: 2,
            drain_timeout: Duration::from_secs(5),
            node: "test".into(),
        },
        None,
        Arc::new(|| false),
        cancel.clone(),
    ));
    let mut answers = Vec::new();
    let mut open = Vec::new();
    for _ in 0..3 {
        let mut c = BufReader::new(TcpStream::connect(addr).await.unwrap());
        answers.push(first_line(&mut c).await);
        open.push(c);
    }
    assert_eq!(answers, ["hello", "hello", "refused accept-rate"]);
    cancel.cancel();
    server.await.unwrap();
}

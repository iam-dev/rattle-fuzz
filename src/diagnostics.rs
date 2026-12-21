//! Keep a slow stderr consumer off the supervision thread. All runner
//! diagnostics use the same queue, including errors printed after a timeout.
use std::{
    fs::File,
    io::{Write, stderr},
    os::fd::AsFd,
    sync::{
        OnceLock,
        mpsc::{self, SyncSender},
    },
    time::Duration,
};

const CHUNK: usize = 8192;
enum Message {
    Bytes(Box<[u8]>),
    Flush(mpsc::Sender<()>),
}
static WRITER: OnceLock<SyncSender<Message>> = OnceLock::new();

fn start() -> SyncSender<Message> {
    let (tx, rx) = mpsc::sync_channel(128);
    // A separate descriptor avoids holding Rust's global stderr lock on exit.
    if let Ok(fd) = stderr().as_fd().try_clone_to_owned() {
        let _worker = std::thread::Builder::new()
            .name("rf-stderr".into())
            .spawn(move || {
                let mut sink = File::from(fd);
                for msg in rx {
                    match msg {
                        Message::Bytes(bytes) => {
                            if sink.write_all(&bytes).is_err() {
                                break;
                            }
                        }
                        Message::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            });
    }
    tx
}

pub fn forward(bytes: &[u8]) {
    let tx = WRITER.get_or_init(start);
    for chunk in bytes.chunks(CHUNK) {
        if tx.try_send(Message::Bytes(chunk.into())).is_err() {
            break;
        }
    }
}

pub fn finish() {
    if let Some(tx) = WRITER.get() {
        let (done, rx) = mpsc::channel();
        if tx.try_send(Message::Flush(done)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_millis(100));
        }
    }
}

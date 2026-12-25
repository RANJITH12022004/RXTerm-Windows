//! Reader / writer threads and output fan-out (spec §3.4–§3.5).

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use portable_pty::{Child, MasterPty};

use crate::error::PtyError;
use crate::exit::SessionExit;

const READ_BUF: usize = 64 * 1024;
/// Soft cap on queued input bytes (spec example: 1 MiB).
pub const WRITER_QUEUE_BUDGET: usize = 1024 * 1024;

/// Timestamped output chunk.
#[derive(Debug, Clone)]
pub struct OutputChunk {
    pub bytes: Vec<u8>,
    pub timestamp: Instant,
    pub stream_offset: u64,
}

/// Events delivered in order on the UI output channel.
#[derive(Debug, Clone)]
pub enum OutputEvent {
    Data(OutputChunk),
    Exit(SessionExit),
}

/// Tap that receives raw output (M2/M3). Slow taps must not block the reader.
pub trait OutputTap: Send {
    fn on_output(&mut self, chunk: &OutputChunk);
}

/// Fan-out from the reader thread to the UI channel and optional taps.
pub struct OutputFanout {
    ui_tx: Sender<OutputEvent>,
    taps: Mutex<Vec<Box<dyn OutputTap>>>,
    offset: AtomicU64,
}

impl OutputFanout {
    pub fn new(ui_tx: Sender<OutputEvent>) -> Self {
        Self {
            ui_tx,
            taps: Mutex::new(Vec::new()),
            offset: AtomicU64::new(0),
        }
    }

    pub fn add_tap(&self, tap: Box<dyn OutputTap>) {
        self.taps.lock().expect("taps lock").push(tap);
    }

    pub fn emit_data(&self, bytes: Vec<u8>) {
        let len = bytes.len() as u64;
        let stream_offset = self.offset.fetch_add(len, Ordering::Relaxed);
        let chunk = OutputChunk {
            bytes,
            timestamp: Instant::now(),
            stream_offset,
        };
        {
            let mut taps = self.taps.lock().expect("taps lock");
            for tap in taps.iter_mut() {
                tap.on_output(&chunk);
            }
        }
        let _ = self.ui_tx.send(OutputEvent::Data(chunk));
    }

    pub fn emit_exit(&self, exit: SessionExit) {
        let _ = self.ui_tx.send(OutputEvent::Exit(exit));
    }
}

enum WriteMsg {
    Bytes(Vec<u8>),
    Shutdown,
}

/// Bounded writer queue; `enqueue` waits when the budget is full.
#[derive(Clone)]
pub struct WriterQueue {
    tx: SyncSender<WriteMsg>,
    queued: Arc<Mutex<usize>>,
    budget: usize,
}

impl WriterQueue {
    fn pair(budget: usize) -> (Self, Receiver<WriteMsg>) {
        let (tx, rx) = mpsc::sync_channel(64);
        (
            Self {
                tx,
                queued: Arc::new(Mutex::new(0)),
                budget,
            },
            rx,
        )
    }

    pub fn enqueue(&self, bytes: Vec<u8>) -> Result<(), PtyError> {
        loop {
            {
                let mut q = self.queued.lock().expect("queued lock");
                if *q + bytes.len() <= self.budget || *q == 0 {
                    *q += bytes.len();
                    break;
                }
            }
            thread::sleep(Duration::from_millis(1));
        }
        self.tx
            .send(WriteMsg::Bytes(bytes))
            .map_err(|_| PtyError::NotRunning)
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(WriteMsg::Shutdown);
    }
}

/// Join handles and channels for a live session's I/O threads.
pub struct IoHandles {
    pub writer_queue: WriterQueue,
    pub output_rx: Receiver<OutputEvent>,
    pub fanout: Arc<OutputFanout>,
    reader_join: Mutex<Option<JoinHandle<()>>>,
    writer_join: Mutex<Option<JoinHandle<()>>>,
    coord_join: Mutex<Option<JoinHandle<()>>>,
    closer_join: Mutex<Option<JoinHandle<()>>>,
    stop: Arc<AtomicBool>,
    child_exited: Arc<AtomicBool>,
    master_holder: Arc<Mutex<Option<Box<dyn MasterPty + Send>>>>,
}

impl IoHandles {
    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.writer_queue.shutdown();
    }

    /// True once `Child::wait` has returned.
    pub fn child_exited(&self) -> bool {
        self.child_exited.load(Ordering::SeqCst)
    }

    /// Drop the master on a dedicated closer thread (ConPTY deadlock avoidance).
    ///
    /// Idempotent: a second call is a no-op when the closer is already running
    /// or the master has already been taken.
    pub fn close_master_off_reader_thread(&self) {
        let mut slot = self.closer_join.lock().expect("closer");
        if slot.is_some() {
            return;
        }
        if self.master_holder.lock().expect("master").is_none() {
            return;
        }
        let holder = Arc::clone(&self.master_holder);
        let handle = thread::Builder::new()
            .name("rx-pty-closer".into())
            .spawn(move || {
                let master = holder.lock().expect("master").take();
                drop(master);
            })
            .expect("spawn closer");
        *slot = Some(handle);
    }

    /// Wait for the closer so the reader can observe EOF after ConPTY close.
    pub fn join_closer(&self) {
        if let Some(h) = self.closer_join.lock().expect("closer").take() {
            let _ = h.join();
        }
    }

    pub fn join_all(&self) {
        // Closer before reader: on Windows the ConPTY read stays blocked until
        // the pseudoconsole is closed.
        for slot in [
            &self.writer_join,
            &self.closer_join,
            &self.reader_join,
            &self.coord_join,
        ] {
            if let Some(h) = slot.lock().expect("join").take() {
                let _ = h.join();
            }
        }
    }
}

/// Start reader, writer and waiter threads.
///
/// `OutputEvent::Exit` is emitted **after** the reader reaches EOF so trailing
/// output is never lost (spec §3.6).
pub fn start_io_threads(
    mut reader: Box<dyn Read + Send>,
    mut writer: Box<dyn Write + Send>,
    mut child: Box<dyn Child + Send + Sync>,
    master_holder: Arc<Mutex<Option<Box<dyn MasterPty + Send>>>>,
) -> IoHandles {
    let (ui_tx, output_rx) = mpsc::channel();
    let fanout = Arc::new(OutputFanout::new(ui_tx));
    let (writer_queue, write_rx) = WriterQueue::pair(WRITER_QUEUE_BUDGET);
    let queued_account = Arc::clone(&writer_queue.queued);
    let stop = Arc::new(AtomicBool::new(false));
    let child_exited = Arc::new(AtomicBool::new(false));

    let (exit_tx, exit_rx) = mpsc::channel::<SessionExit>();
    let (reader_done_tx, reader_done_rx) = mpsc::channel::<()>();

    let fanout_r = Arc::clone(&fanout);
    let reader_join = thread::Builder::new()
        .name("rx-pty-reader".into())
        .spawn(move || {
            let mut buf = vec![0u8; READ_BUF];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => fanout_r.emit_data(buf[..n].to_vec()),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            let _ = reader_done_tx.send(());
        })
        .expect("spawn reader");

    let stop_w = Arc::clone(&stop);
    let writer_join = thread::Builder::new()
        .name("rx-pty-writer".into())
        .spawn(move || {
            while let Ok(msg) = write_rx.recv() {
                match msg {
                    WriteMsg::Shutdown => break,
                    WriteMsg::Bytes(bytes) => {
                        if stop_w.load(Ordering::Relaxed) {
                            break;
                        }
                        let n = bytes.len();
                        if writer.write_all(&bytes).is_err() {
                            break;
                        }
                        let _ = writer.flush();
                        let mut q = queued_account.lock().expect("queued");
                        *q = q.saturating_sub(n);
                    }
                }
            }
            drop(writer);
        })
        .expect("spawn writer");

    let child_exited_w = Arc::clone(&child_exited);
    let waiter = thread::Builder::new()
        .name("rx-pty-waiter".into())
        .spawn(move || {
            let exit = match child.wait() {
                Ok(status) => SessionExit::from_portable(&status),
                Err(_) => SessionExit::code(1),
            };
            child_exited_w.store(true, Ordering::SeqCst);
            let _ = exit_tx.send(exit);
        })
        .expect("spawn waiter");

    // Coordinator owns copies so it can close the ConPTY after the child exits.
    // On Windows the reader never sees EOF while the pseudoconsole stays open,
    // so Exit would never be delivered without this close (spec §3.6).
    let fanout_c = Arc::clone(&fanout);
    let master_c = Arc::clone(&master_holder);
    let coord_join = thread::Builder::new()
        .name("rx-pty-exit-coord".into())
        .spawn(move || {
            let exit = exit_rx.recv().unwrap_or_else(|_| SessionExit::code(1));
            let _ = waiter.join();
            let closer = thread::Builder::new()
                .name("rx-pty-exit-closer".into())
                .spawn({
                    let master_c = Arc::clone(&master_c);
                    move || {
                        let master = master_c.lock().expect("master").take();
                        drop(master);
                    }
                })
                .expect("spawn exit closer");
            let _ = closer.join();
            let _ = reader_done_rx.recv();
            fanout_c.emit_exit(exit);
        })
        .expect("spawn exit coordinator");

    IoHandles {
        writer_queue,
        output_rx,
        fanout,
        reader_join: Mutex::new(Some(reader_join)),
        writer_join: Mutex::new(Some(writer_join)),
        coord_join: Mutex::new(Some(coord_join)),
        closer_join: Mutex::new(None),
        stop,
        child_exited,
        master_holder,
    }
}

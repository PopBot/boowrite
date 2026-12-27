//! Downloads the AI models. This is the only part of the app that goes online.
//!
//! The system's own `curl` does the talking. Its output comes through this app, so if the app
//! goes away, curl stops too, and two downloads can never write to the same file.

use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use sha2::{Digest, Sha256};

/// One file of a model. Every address names an exact version, because files behind a "latest" or
/// release address can be swapped by their publisher at any time.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    /// Where it goes in the models folder.
    pub file: &'static str,
    pub from: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Model {
    /// What it is called in the models folder: a file, or a folder of files.
    pub name: &'static str,
    pub pieces: &'static [Piece],
}

/// Speech to text: NVIDIA Parakeet Unified EN 0.6B, converted by the sherpa-onnx project.
pub const SPEECH: Model = Model {
    name: "parakeet-unified-en-0.6b-int8",
    pieces: &[
        Piece {
            file: "parakeet-unified-en-0.6b-int8/tokens.txt",
            from: "https://huggingface.co/csukuangfj2/sherpa-onnx-nemo-parakeet-unified-en-0.6b-int8-non-streaming/resolve/8c3a10fb13408c7a7054f6898958bf1c64a8d6c7/tokens.txt",
            sha256: "dc0b4584ab2e4ddbf888425c076c61b736e7356a015250db7d307e6f1a8188ff",
            bytes: 8_952,
        },
        Piece {
            file: "parakeet-unified-en-0.6b-int8/joiner.int8.onnx",
            from: "https://huggingface.co/csukuangfj2/sherpa-onnx-nemo-parakeet-unified-en-0.6b-int8-non-streaming/resolve/8c3a10fb13408c7a7054f6898958bf1c64a8d6c7/joiner.int8.onnx",
            sha256: "869f43f7d24595c55581ad3bf249a935fb8a71389fbdaa7504b9f46f93140f8a",
            bytes: 1_735_860,
        },
        Piece {
            file: "parakeet-unified-en-0.6b-int8/decoder.int8.onnx",
            from: "https://huggingface.co/csukuangfj2/sherpa-onnx-nemo-parakeet-unified-en-0.6b-int8-non-streaming/resolve/8c3a10fb13408c7a7054f6898958bf1c64a8d6c7/decoder.int8.onnx",
            sha256: "a5e223392c90e75f8144cdb5eb95af7625db389e39edef2bd1a9c872b3298fe6",
            bytes: 7_257_753,
        },
        Piece {
            file: "parakeet-unified-en-0.6b-int8/encoder.int8.onnx",
            from: "https://huggingface.co/csukuangfj2/sherpa-onnx-nemo-parakeet-unified-en-0.6b-int8-non-streaming/resolve/8c3a10fb13408c7a7054f6898958bf1c64a8d6c7/encoder.int8.onnx",
            sha256: "6716910b7a0833997fec7a410494c995d70124001a0e9b66d6370d6aced577e0",
            bytes: 654_040_552,
        },
    ],
};
/// Cleanup for Light: Dictation Cleanup 4B.
pub const LIGHT: Model = Model {
    name: "dictation-cleanup-4b.gguf",
    pieces: &[Piece {
        file: "dictation-cleanup-4b.gguf",
        from: "https://huggingface.co/hasanchadaram/dictation-cleanup-qwen3.5-4b-gguf/resolve/d2fd182289b51652bad5c0b9f1e1118343f152bf/Qwen3.5-4B.Q4_K_M.gguf",
        sha256: "d909820f5e6e42b5f3623763f70babdc93ee33aa8f6677ad3ea182f05f3f40dd",
        bytes: 2_783_446_880,
    }],
};
/// Cleanup for Medium and High: Qwen3.5 4B.
pub const GENERAL: Model = Model {
    name: "qwen3.5-4b.gguf",
    pieces: &[Piece {
        file: "qwen3.5-4b.gguf",
        from: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf",
        sha256: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
        bytes: 2_740_937_888,
    }],
};

impl Model {
    /// Is it downloaded and ready to load?
    pub fn here(&self, models: &Path) -> bool {
        self.pieces.iter().all(|piece| models.join(piece.file).exists())
    }

    pub fn bytes(&self) -> u64 {
        self.pieces.iter().map(|piece| piece.bytes).sum()
    }

    /// The disk space still needed to finish it.
    pub fn room_needed(&self, models: &Path) -> u64 {
        let missing = self.pieces.iter().filter(|piece| !models.join(piece.file).exists());
        missing.map(|piece| piece.bytes.saturating_sub(size(&piece.part(models)))).sum()
    }
}

impl Piece {
    /// Where an unfinished download waits.
    fn part(&self, models: &Path) -> PathBuf {
        models.join(format!("{}.part", self.file))
    }
}

/// What a download is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// This many bytes of the model are here, counting earlier tries.
    Fetching(u64),
    Checking,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    /// Stopped on purpose.
    Stopped,
    Offline,
    Refused,
    Damaged,
    Disk(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped => f.write_str("Stopped. What you have so far is kept."),
            Self::Offline => f.write_str("The connection was lost. What you have so far is kept."),
            Self::Refused => f.write_str("The download site did not give the file. Try later."),
            Self::Damaged => f.write_str("The download was damaged, so it was removed."),
            Self::Disk(why) => write!(f, "It could not be saved: {why}."),
        }
    }
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::Disk(error.to_string())
    }
}

/// Give up after this many tries in a row that bring nothing new.
const TRIES: u32 = 5;

/// One run of downloads, which can be stopped from another thread.
#[derive(Default)]
pub struct Download {
    stopped: AtomicBool,
    curl: Mutex<Option<Child>>,
}

impl Download {
    /// Stop for good. The unfinished file stays, so a later run continues it.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.end();
    }

    fn end(&self) {
        if let Some(curl) = &mut *self.curl.lock().unwrap() {
            let _ = curl.kill();
        }
    }

    /// Get a model, unless it is here already. A file only gets its real name once its contents
    /// are right, so a half or damaged model is never loaded.
    pub fn fetch(
        &self,
        models: &Path,
        model: &Model,
        mut tell: impl FnMut(Step),
    ) -> Result<(), Problem> {
        let mut before = 0;
        for piece in model.pieces {
            let place = models.join(piece.file);
            if !place.exists() {
                fs::create_dir_all(place.parent().unwrap_or(models))?;
                let part = piece.part(models);
                self.fill(&part, piece, &mut |have| tell(Step::Fetching(before + have)))?;
                tell(Step::Checking);
                if self.checksum(&part)? != piece.sha256 {
                    fs::remove_file(&part)?;
                    return Err(Problem::Damaged);
                }
                fs::rename(part, place)?;
            }
            before += piece.bytes;
        }
        Ok(())
    }

    /// Download until the file has its full size, continuing after every interruption.
    fn fill(&self, part: &Path, piece: &Piece, tell: &mut impl FnMut(u64)) -> Result<(), Problem> {
        let mut file = OpenOptions::new().create(true).append(true).open(part)?;
        let mut have = file.metadata()?.len();
        if have > piece.bytes {
            file.set_len(0)?;
            have = 0;
        }
        let mut tries = 0;
        while have < piece.bytes {
            tell(have);
            let before = have;
            let ended = self.pour(&mut file, &mut have, piece, tell);
            if self.stopped.load(Ordering::SeqCst) {
                return Err(Problem::Stopped);
            }
            tries = if have > before { 0 } else { tries + 1 };
            match ended {
                Ok(()) | Err(Problem::Offline) if tries < TRIES => {}
                Ok(()) => return Err(Problem::Offline),
                Err(problem) => return Err(problem),
            }
        }
        Ok(file.sync_all()?)
    }

    /// Run curl once and add what it brings to the file.
    fn pour(
        &self,
        file: &mut File,
        have: &mut u64,
        piece: &Piece,
        tell: &mut impl FnMut(u64),
    ) -> Result<(), Problem> {
        let mut curl = Command::new("/usr/bin/curl");
        curl.args([
            "--disable",
            "--fail",
            "--silent",
            "--no-buffer",
            "--location",
            "--proto-redir",
            "=https",
        ])
        .args(["--connect-timeout", "20", "--speed-limit", "1", "--speed-time", "30"])
        .args(["--continue-at", &have.to_string(), "--", piece.from]);
        let mut output = self.start(&mut curl)?;
        let mut buffer = vec![0; 256 * 1024];
        let read = loop {
            match output.read(&mut buffer) {
                Ok(0) => break Ok(()),
                Ok(count) => {
                    // Never more than expected, whatever the server sends.
                    let count = count.min((piece.bytes - *have) as usize);
                    if let Err(error) = file.write_all(&buffer[..count]) {
                        break Err(error);
                    }
                    *have += count as u64;
                    tell(*have);
                    if *have == piece.bytes {
                        break Ok(());
                    }
                }
                Err(error) => break Err(error),
            }
        };
        drop(output);
        if read.is_err() || *have == piece.bytes {
            // Nothing more is wanted, so do not wait for curl to notice.
            self.end();
        }
        let code = self.finish()?;
        read?;
        match code {
            _ if *have == piece.bytes => Ok(()),
            // The server said no, or cannot continue a file.
            Some(22 | 33) => Err(Problem::Refused),
            Some(0) => Ok(()),
            _ => Err(Problem::Offline),
        }
    }

    /// Start a program that `stop` can end.
    fn start(&self, command: &mut Command) -> Result<impl Read + use<>, Problem> {
        let mut running = self.curl.lock().unwrap();
        // Checked while holding the lock, so a stop can never slip in between.
        if self.stopped.load(Ordering::SeqCst) {
            return Err(Problem::Stopped);
        }
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = command.spawn()?;
        let output = child.stdout.take().expect("the output was asked for");
        *running = Some(child);
        Ok(output)
    }

    /// Wait for the program to end, and give its exit code.
    fn finish(&self) -> Result<Option<i32>, Problem> {
        let mut running = self.curl.lock().unwrap();
        let Some(mut child) = running.take() else { return Ok(None) };
        Ok(child.wait()?.code())
    }

    fn checksum(&self, path: &Path) -> Result<String, Problem> {
        let mut file = File::open(path)?;
        let mut sum = Sha256::new();
        let mut buffer = vec![0; 1024 * 1024];
        loop {
            if self.stopped.load(Ordering::SeqCst) {
                return Err(Problem::Stopped);
            }
            match file.read(&mut buffer)? {
                0 => break,
                count => sum.update(&buffer[..count]),
            }
        }
        Ok(sum.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |data| data.len())
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        sync::{Arc, mpsc},
        thread,
        time::Duration,
    };

    use super::*;

    /// How the pretend download site behaves for one visit.
    #[derive(Clone, Copy)]
    enum Visit {
        /// Send everything that was asked for.
        All,
        /// Hang up after this many bytes.
        Cut(usize),
        /// Send this many bytes, then go silent.
        Stall(usize),
        Missing,
    }

    /// Serve `body`, one visit after another. Gives the address and where each visit started.
    fn site(body: Vec<u8>, visits: Vec<Visit>) -> (String, mpsc::Receiver<usize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/model", listener.local_addr().unwrap());
        let (starts, seen) = mpsc::channel();
        thread::spawn(move || {
            for visit in visits {
                let (mut line, _) = listener.accept().unwrap();
                let mut from = 0;
                for header in BufReader::new(line.try_clone().unwrap()).lines() {
                    let header = header.unwrap().to_lowercase();
                    if let Some(range) = header.strip_prefix("range: bytes=") {
                        from = range.trim_end_matches('-').parse().unwrap();
                    }
                    if header.is_empty() {
                        break;
                    }
                }
                let _ = starts.send(from);
                if let Visit::Missing = visit {
                    let _ = line.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                    continue;
                }
                let (rest, all) = (&body[from..], body.len());
                let status = if from > 0 { "206 Partial Content" } else { "200 OK" };
                let _ = write!(
                    line,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{all}\r\n\r\n",
                    rest.len(),
                    all - 1,
                );
                let count = match visit {
                    Visit::Cut(count) | Visit::Stall(count) => count,
                    _ => rest.len(),
                };
                let _ = line.write_all(&rest[..count]);
                if let Visit::Stall(_) = visit {
                    thread::sleep(Duration::from_secs(60));
                }
            }
        });
        (address, seen)
    }

    fn leak(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    fn model(from: String, body: &[u8]) -> Model {
        let sha256 = Sha256::digest(body).iter().map(|byte| format!("{byte:02x}")).collect();
        let bytes = body.len() as u64;
        let piece = Piece { file: "model", from: leak(from), sha256: leak(sha256), bytes };
        Model { name: "model", pieces: Box::leak(Box::new([piece])) }
    }

    fn body() -> Vec<u8> {
        (0..500_000u32).map(|i| (i * 7 % 251) as u8).collect()
    }

    /// A folder of its own for each test, removed afterwards.
    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("boowrite-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
        fn files(&self) -> Vec<String> {
            let name = |entry: io::Result<fs::DirEntry>| entry.unwrap().file_name();
            let mut all: Vec<_> = fs::read_dir(&self.0).unwrap().map(name).collect();
            all.sort();
            all.into_iter().map(|name| name.into_string().unwrap()).collect()
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn fetches_and_names_the_file() {
        let folder = Folder::new("fetch");
        let (address, _seen) = site(body(), vec![Visit::All]);
        let model = model(address, &body());
        let mut steps = vec![];
        Download::default().fetch(&folder.0, &model, |step| steps.push(step)).unwrap();
        assert_eq!(folder.files(), ["model"]);
        assert_eq!(fs::read(folder.0.join("model")).unwrap(), body());
        assert_eq!(steps.first(), Some(&Step::Fetching(0)));
        assert!(steps.ends_with(&[Step::Fetching(500_000), Step::Checking]));
        // A second time there is nothing to do, so the site is not visited.
        Download::default().fetch(&folder.0, &model, |_| panic!("nothing to do")).unwrap();
    }

    #[test]
    fn continues_where_it_stopped() {
        let folder = Folder::new("continue");
        fs::write(folder.0.join("model.part"), &body()[..1000]).unwrap();
        let (address, seen) = site(body(), vec![Visit::Cut(200_000), Visit::All]);
        Download::default().fetch(&folder.0, &model(address, &body()), |_| {}).unwrap();
        assert_eq!(seen.iter().take(2).collect::<Vec<_>>(), [1000, 201_000]);
        assert_eq!(fs::read(folder.0.join("model")).unwrap(), body());
    }

    #[test]
    fn a_damaged_file_never_gets_its_real_name() {
        let folder = Folder::new("damaged");
        let mut wrong = body();
        wrong[1234] ^= 1;
        let (address, _seen) = site(wrong, vec![Visit::All]);
        let result = Download::default().fetch(&folder.0, &model(address, &body()), |_| {});
        assert_eq!(result, Err(Problem::Damaged));
        assert_eq!(folder.files(), [""; 0]);
    }

    #[test]
    fn a_missing_file_is_reported() {
        let folder = Folder::new("missing");
        let (address, _seen) = site(body(), vec![Visit::Missing]);
        let result = Download::default().fetch(&folder.0, &model(address, &body()), |_| {});
        assert_eq!(result, Err(Problem::Refused));
    }

    #[test]
    fn gives_up_when_nothing_answers() {
        let folder = Folder::new("offline");
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let model = model(format!("http://{free}/model"), &body());
        let result = Download::default().fetch(&folder.0, &model, |_| {});
        assert_eq!(result, Err(Problem::Offline));
    }

    #[test]
    fn stopping_keeps_the_part() {
        let folder = Folder::new("stop");
        let (address, _seen) = site(body(), vec![Visit::Stall(300_000)]);
        let download = Arc::new(Download::default());
        let (model, stopper) = (model(address, &body()), download.clone());
        let result = download.fetch(&folder.0, &model, |step| {
            if step == Step::Fetching(300_000) {
                let stopper = stopper.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(100));
                    stopper.stop();
                });
            }
        });
        assert_eq!(result, Err(Problem::Stopped));
        assert_eq!(size(&folder.0.join("model.part")), 300_000);
        assert_eq!(model.room_needed(&folder.0), 200_000);
    }

    #[test]
    fn a_folder_is_only_ready_with_every_piece() {
        let folder = Folder::new("pieces");
        let (first, seen) = site(body(), vec![Visit::All]);
        let (second, _seen) = site(body(), vec![Visit::Missing, Visit::All]);
        let piece = |file, from| Piece { file, ..model(from, &body()).pieces[0] };
        let pieces = Box::leak(Box::new([piece("both/a", first), piece("both/b", second)]));
        let both = Model { name: "both", pieces };
        assert_eq!(both.room_needed(&folder.0), 1_000_000);
        assert_eq!(Download::default().fetch(&folder.0, &both, |_| {}), Err(Problem::Refused));
        assert!(!both.here(&folder.0));
        assert_eq!(both.room_needed(&folder.0), 500_000);
        // The second try keeps the first piece, and counts it.
        let mut steps = vec![];
        Download::default().fetch(&folder.0, &both, |step| steps.push(step)).unwrap();
        assert_eq!(steps.first(), Some(&Step::Fetching(500_000)));
        assert!(steps.contains(&Step::Fetching(1_000_000)));
        assert!(both.here(&folder.0));
        assert_eq!(seen.iter().count(), 1);
    }

    #[test]
    fn every_address_names_an_exact_version() {
        for piece in [SPEECH, LIGHT, GENERAL].iter().flat_map(|model| model.pieces) {
            let version = piece.from.split("/resolve/").nth(1).and_then(|rest| rest.get(..40));
            let exact = version.is_some_and(|v| v.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(exact, "{}", piece.from);
        }
    }

    #[test]
    fn the_script_and_the_app_agree() {
        let script = include_str!("../../../scripts/get-models.sh");
        for model in [SPEECH, LIGHT, GENERAL] {
            for piece in model.pieces {
                assert!(script.contains(model.name));
                let (start, file) = piece.from.rsplit_once('/').unwrap();
                for text in [start, file, piece.sha256] {
                    assert!(script.contains(text), "{text}");
                }
            }
        }
    }
}

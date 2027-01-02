//! Opens the real interface in a headless window, on a real `Core` with
//! temporary folders (`Backend::core(cx)`).

use std::collections::VecDeque;
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use codearena_core::ai::secrets::MemoryStore;
use codearena_core::ai::settings::{AiConfig, Provider};
use codearena_core::config::{load_or_create, save, Config};
use codearena_core::Paths;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{px, size, AnyWindowHandle, App, AppContext as _, TestAppContext, Window};

use crate::root::Root;

pub struct TestApp {
    window: AnyWindowHandle,
    folders: tempfile::TempDir,
}

/// The configured tools do not exist, so what is installed on this machine
/// never changes what a test sees (and no login shell is asked).
pub fn open_app(cx: &mut TestAppContext) -> TestApp {
    open_app_with(cx, |_| {})
}

/// `prepare` receives the home folder before the app starts: it can write
/// exercises in `Documents/CodeArena`, the history in `data`, or stand-ins for
/// the environment scripts in `scripts`: the real ones are never there, so no
/// test can install anything.
pub fn open_app_with(cx: &mut TestAppContext, prepare: impl FnOnce(&Path)) -> TestApp {
    // `Core` works on Tokio threads the test scheduler does not know about.
    cx.executor().allow_parking();
    let folders = tempfile::tempdir().unwrap();
    let config = Config {
        exercises_folder: folders.path().join("Documents/CodeArena"),
        java_home: Some(folders.path().join("jdk")),
        node_path: Some(folders.path().join("node")),
        ..Config::default()
    };
    save(&folders.path().join("config"), &config).unwrap();
    prepare(folders.path());
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri");
    let paths = Paths {
        home: folders.path().to_path_buf(),
        documents: None,
        config_dir: folders.path().join("config"),
        data_dir: folders.path().join("data"),
        samples: bundled.join("samples"),
        scripts: folders.path().join("scripts"),
    };
    cx.update(|cx| crate::setup(paths, Arc::new(MemoryStore::default()), cx));
    let window = cx.open_window(size(px(1280.), px(800.)), |window, cx| {
        let root = cx.new(|cx| Root::new(window, cx));
        gpui_kit::base::Root::new(root, window, cx)
    });
    let app = TestApp {
        window: window.into(),
        folders,
    };
    app.update(cx, |_, _| {});
    app
}

impl TestApp {
    pub fn home(&self) -> &Path {
        self.folders.path()
    }

    /// Repeats `ready` until it is true. `Core` answers in real time, which
    /// the test clock does not see.
    pub fn wait_for(
        &self,
        cx: &mut TestAppContext,
        mut ready: impl FnMut(&mut Window, &mut App) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !self.update(cx, &mut ready) {
            assert!(Instant::now() < deadline, "the interface never got there");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Draws the window, runs `steps` on it and lets what they started finish.
    pub fn update<R>(
        &self,
        cx: &mut TestAppContext,
        steps: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        let result = cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                steps(window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        result
    }
}

/// The Node of this machine, if it runs TypeScript.
pub fn node() -> Option<PathBuf> {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH")?;
    let node = std::env::split_paths(&path)
        .map(|folder| folder.join(name))
        .find(|node| node.is_file())?;
    codearena_core::execution::tools::check_node(&node).ok()?;
    Some(node)
}

pub enum Answer {
    /// The whole answer, streamed.
    Text(String),
    /// The start of an answer that never ends.
    Hold(&'static str),
    Fail,
}

/// A local server that talks like an OpenAI-compatible provider. It gives one
/// answer to each request, in order.
pub struct FakeAi {
    url: String,
    requests: Arc<AtomicUsize>,
    hang_ups: mpsc::Receiver<()>,
}

impl FakeAi {
    pub fn start(answers: Vec<Answer>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let requests = Arc::new(AtomicUsize::new(0));
        let (hung_up, hang_ups) = mpsc::channel();
        let count = requests.clone();
        std::thread::spawn(move || {
            let mut answers = VecDeque::from(answers);
            while let Some(answer) = answers.pop_front() {
                let (socket, _) = listener.accept().unwrap();
                count.fetch_add(1, Ordering::SeqCst);
                if reply(socket, answer) {
                    _ = hung_up.send(());
                }
            }
        });
        Self {
            url,
            requests,
            hang_ups,
        }
    }

    /// Makes it the provider of the app that starts in `home`.
    pub fn configure(&self, home: &Path) {
        let folder = home.join("config");
        let mut config = load_or_create(&folder, home.into()).unwrap();
        config.ai = AiConfig {
            provider: Provider::Openai,
            model: "local".into(),
            base_url: self.url.clone(),
            temperature: None,
        };
        save(&folder, &config).unwrap();
    }

    pub fn requests(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }

    /// Waits until the app closes a connection whose answer had not ended.
    pub fn wait_for_hang_up(&self) {
        self.hang_ups
            .recv_timeout(Duration::from_secs(10))
            .expect("the generation was cancelled");
    }
}

/// True if the app closed the connection before the end.
fn reply(mut socket: TcpStream, answer: Answer) -> bool {
    let mut request = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let n = socket.read(&mut buffer).unwrap();
        request.extend_from_slice(&buffer[..n]);
        let text = String::from_utf8_lossy(&request).to_lowercase();
        let Some((head, _)) = text.split_once("\r\n\r\n") else {
            continue;
        };
        let length = head
            .lines()
            .find_map(|line| line.strip_prefix("content-length:"))
            .map_or(0, |length| length.trim().parse().unwrap());
        if n == 0 || request.len() >= head.len() + 4 + length {
            break;
        }
    }
    let (text, ends) = match answer {
        Answer::Fail => {
            let response = "HTTP/1.1 500 Error\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            _ = socket.write_all(response.as_bytes());
            return false;
        }
        Answer::Text(text) => (text, true),
        Answer::Hold(text) => (text.to_string(), false),
    };
    let delta = serde_json::json!({ "choices": [{ "index": 0, "delta": { "content": text } }] });
    let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
    _ = socket.write_all(format!("{head}data: {delta}\n\n").as_bytes());
    if ends {
        _ = socket.write_all(b"data: [DONE]\n\n");
        return false;
    }
    // Ends when the other side closes, with or without an error.
    !matches!(socket.read(&mut buffer), Ok(1..))
}

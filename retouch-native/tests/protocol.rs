//! Golden protocol tests: start the sidecar, send JSON lines, compare replies.

use std::fs;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use image::{ImageBuffer, Rgb};
use negs_retouch_native::METHODS;
use serde_json::{Value, json};

struct Server {
    child: Child,
    input: BufWriter<ChildStdin>,
    output: BufReader<ChildStdout>,
}

impl Server {
    fn start() -> Server {
        Server::spawn(|_| {})
    }

    fn start_with_env(name: &str, value: &Path) -> Server {
        Server::spawn(|command| {
            command.env(name, value);
        })
    }

    fn spawn(configure: impl FnOnce(&mut Command)) -> Server {
        let mut command = Command::new(env!("CARGO_BIN_EXE_negs-retouch-native"));
        command
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        configure(&mut command);
        let mut child = command.spawn().expect("start native retouch sidecar");
        let input = BufWriter::new(child.stdin.take().expect("stdin"));
        let output = BufReader::new(child.stdout.take().expect("stdout"));
        let mut server = Server {
            child,
            input,
            output,
        };
        assert_eq!(server.read()["event"], json!("ready"));
        server
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "tests build each request as a JSON value literal"
    )]
    fn request(&mut self, request: Value) -> Value {
        writeln!(self.input, "{request}").expect("write request");
        self.input.flush().expect("flush request");
        self.read()
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).expect("read reply");
        serde_json::from_str(&line).expect("valid JSON reply")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn normalize(mut value: Value) -> Value {
    if let Some(result) = value.get_mut("result").and_then(Value::as_object_mut)
        && result.contains_key("device")
    {
        result.insert("device".into(), json!("<device>"));
        result.insert("cuda".into(), json!("<bool>"));
    }
    value
}

#[test]
fn golden_protocol_matches() {
    let fixture: Value =
        serde_json::from_str(include_str!("golden/protocol.json")).expect("golden fixture");
    let mut server = Server::start();
    for item in fixture.as_array().expect("fixture array") {
        let request = item["request"].clone();
        let expected = normalize(item["response"].clone());
        let actual = normalize(server.request(request));
        assert_eq!(actual, expected);
    }
}

#[test]
fn malformed_json_gets_id_null() {
    let mut server = Server::start();
    writeln!(server.input, "{{").expect("write malformed request");
    server.input.flush().expect("flush malformed request");
    let reply = server.read();
    assert_eq!(reply["id"], Value::Null);
    assert!(reply["error"]["message"].is_string());
}

#[test]
fn missing_method_matches_python_error() {
    let mut server = Server::start();
    let reply = server.request(json!({"id": 7}));
    assert_eq!(reply, json!({"id": 7, "error": {"message": "'method'"}}));
}

#[test]
fn open_missing_file_errors() {
    let mut server = Server::start();
    let reply =
        server.request(json!({"id": 8, "method": "open", "params": {"path": "/no/such.jpg"}}));
    assert!(reply["error"]["message"].is_string());
}

fn sample_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/assets/samples/Window Portrait.jpg")
}

#[test]
fn open_and_render_jpeg() {
    let mut server = Server::start();
    let path = sample_path();
    let reply = server.request(json!({
        "id": 10,
        "method": "open",
        "params": {"path": path}
    }));
    assert_eq!(reply["result"]["width"], json!(832));
    assert_eq!(reply["result"]["height"], json!(1248));
    assert_eq!(reply["result"]["bit_depth"], json!(8));
    assert_eq!(reply["result"]["removals"], json!(0));
    assert_eq!(reply["result"]["removal_kinds"], json!({}));
    assert_eq!(reply["result"]["mask_edits"], json!(0));
    assert_eq!(
        reply["result"]["region_edits"],
        json!({"face": 0, "neck": 0, "body": 0, "clothes": 0, "dodge_burn": 0})
    );
    assert!(reply["result"]["preview"].as_str().unwrap().len() > 1000);
    let rendered = server.request(json!({"id": 11, "method": "render", "params": {}}));
    assert_eq!(rendered["result"]["preview"], reply["result"]["preview"]);
    assert_eq!(rendered["result"]["faces"], Value::Null);
}

#[test]
fn open_and_render_tiff() {
    let mut server = Server::start();
    let path = std::env::temp_dir().join(format!("negs-retouch-{}.tiff", std::process::id()));
    let image: ImageBuffer<Rgb<u16>, Vec<u16>> =
        ImageBuffer::from_fn(4, 3, |x, y| {
            Rgb([
                u16::try_from(x).expect("fixture x fits u16") * 1000,
                u16::try_from(y).expect("fixture y fits u16") * 2000,
                3000,
            ])
        });
    image.save(&path).expect("write TIFF fixture");
    let reply = server.request(json!({
        "id": 12,
        "method": "open",
        "params": {"path": path}
    }));
    assert_eq!(reply["result"]["width"], json!(4));
    assert_eq!(reply["result"]["height"], json!(3));
    assert_eq!(reply["result"]["bit_depth"], json!(16));
    assert!(reply["result"]["preview"].as_str().unwrap().len() > 20);
    let _ = fs::remove_file(&path);
}

#[test]
fn render_rejects_active_settings() {
    let mut server = Server::start();
    let path = sample_path();
    let _ = server.request(json!({"id": 13, "method": "open", "params": {"path": path}}));
    let reply = server.request(json!({
        "id": 14,
        "method": "render",
        "params": {"tone": {"ev": 0.5}}
    }));
    assert_eq!(
        reply["error"]["message"],
        json!("native retouch setting 'tone' is not implemented yet")
    );
}

#[test]
fn render_rejects_unknown_settings() {
    let mut server = Server::start();
    let path = sample_path();
    let _ = server.request(json!({"id": 15, "method": "open", "params": {"path": path}}));
    let reply = server.request(json!({
        "id": 16,
        "method": "render",
        "params": {"bogus": 1}
    }));
    assert_eq!(reply["error"]["message"], json!("unknown settings: bogus"));
}

#[test]
fn all_python_methods_are_recognized() {
    let mut server = Server::start();
    for (index, method) in METHODS.iter().enumerate() {
        let reply = server.request(json!({"id": index, "method": method, "params": {}}));
        let message = reply["error"]["message"].as_str().unwrap_or("");
        assert!(
            !message.starts_with("unknown method"),
            "{method} is missing from METHODS"
        );
    }
}

#[test]
fn preset_store_round_trips() {
    let root = std::env::temp_dir().join(format!("negs-retouch-presets-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("preset temp dir");
    let mut server = Server::start_with_env("XDG_CONFIG_HOME", &root);
    let saved = server.request(json!({
        "id": 1,
        "method": "save_preset",
        "params": {"name": "Test Look", "settings": {"skin": 2}}
    }));
    assert_eq!(
        saved["result"],
        json!([{"name": "Test Look", "settings": {"skin": 2}}])
    );
    let listed = server.request(json!({"id": 2, "method": "presets", "params": {}}));
    assert_eq!(
        listed["result"],
        json!([{"name": "Test Look", "settings": {"skin": 2}}])
    );
    let deleted = server.request(json!({
        "id": 3,
        "method": "delete_preset",
        "params": {"name": "Test Look"}
    }));
    assert_eq!(deleted["result"], json!([]));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn acceptance_file_is_written() {
    let root = std::env::temp_dir().join(format!("negs-retouch-data-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("data temp dir");
    let mut server = Server::start_with_env("XDG_DATA_HOME", &root);
    let reply = server.request(json!({
        "id": 1,
        "method": "accept_licence",
        "params": {"model_id": "lama"}
    }));
    assert_eq!(reply["result"], json!({"accepted": "lama"}));
    let accepted = fs::read_to_string(root.join("rapidretouch/accepted_licences.json"))
        .expect("acceptance file");
    assert_eq!(accepted, "[\"lama\"]");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ping_reports_cpu() {
    let mut server = Server::start();
    let reply = server.request(json!({"id": 9, "method": "ping", "params": {}}));
    assert_eq!(reply["id"], json!(9));
    assert_eq!(reply["result"]["device"], json!("CPU"));
    assert_eq!(reply["result"]["cuda"], json!(false));
}

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

// Valid 1x1 red RGBA PNG (69 bytes).
pub const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
    0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

// Minimal valid PDF bytes.
pub const TINY_PDF: &[u8] = b"%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n";

pub fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_open-notes-desktop")
}

pub struct TestEnv {
    pub tmp: TempDir,
    pub xdg_config_home: PathBuf,
    pub xdg_data_home: PathBuf,
}

impl TestEnv {
    pub fn new() -> Self {
        let tmp = TempDir::new().expect("create tempdir");
        let xdg_config_home = tmp.path().join("xdg-config");
        let xdg_data_home = tmp.path().join("xdg-data");
        fs::create_dir_all(&xdg_config_home).expect("create xdg config");
        fs::create_dir_all(&xdg_data_home).expect("create xdg data");
        Self {
            tmp,
            xdg_config_home,
            xdg_data_home,
        }
    }

    pub fn path(&self) -> &Path {
        self.tmp.path()
    }

    pub fn run_headless(
        &self,
        label: &str,
        script: &Value,
        frames: u32,
        tree_at: Option<&str>,
        snap_out: Option<&Path>,
    ) -> (Output, PathBuf) {
        let script_path = self.tmp.path().join(format!("{label}-script.json"));
        let tree_path = self.tmp.path().join(format!("{label}-tree.json"));
        fs::write(
            &script_path,
            serde_json::to_string_pretty(script).expect("serialize script"),
        )
        .expect("write script");

        let mut cmd = Command::new(bin_path());
        cmd.env("XDG_CONFIG_HOME", &self.xdg_config_home)
            .env("XDG_DATA_HOME", &self.xdg_data_home)
            .env("LIBGL_ALWAYS_SOFTWARE", "1")
            .env("GALLIUM_DRIVER", "llvmpipe")
            .args([
                "--script",
                script_path.to_str().expect("utf8 script path"),
                "--frames",
                &frames.to_string(),
                "--tree",
                tree_path.to_str().expect("utf8 tree path"),
            ]);

        if let Some(at) = tree_at {
            cmd.args(["--tree-at", at]);
        }
        if let Some(snap) = snap_out {
            cmd.args(["--snap", snap.to_str().expect("utf8 snap path")]);
        }

        let output = cmd.output().expect("spawn open-notes-desktop headless");
        assert!(
            output.status.success(),
            "headless run '{label}' failed:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output, tree_path)
    }

    pub fn tree_at_file(&self, tree_path: &Path, index: usize) -> PathBuf {
        let stem = tree_path
            .file_stem()
            .expect("tree file stem")
            .to_string_lossy();
        tree_path.with_file_name(format!("{stem}.{index}.json"))
    }
}

pub fn load_tree(path: &Path) -> Value {
    let raw = fs::read_to_string(path).unwrap_or_else(|e| {
        panic!("failed to read tree JSON {}: {e}", path.display());
    });
    serde_json::from_str(&raw).expect("parse tree JSON")
}

fn is_live(el: &Value) -> bool {
    !el.get("exiting").and_then(Value::as_bool).unwrap_or(false)
        && !el.get("inert").and_then(Value::as_bool).unwrap_or(false)
}

pub fn find_by_key<'a>(tree: &'a Value, key: &str) -> Option<&'a Value> {
    tree.get("elements")?
        .as_array()?
        .iter()
        .find(|el| is_live(el) && el.get("key").and_then(Value::as_str) == Some(key))
}

pub fn has_key(tree: &Value, key: &str) -> bool {
    find_by_key(tree, key).is_some()
}

pub fn has_text(tree: &Value, needle: &str) -> bool {
    let Some(elements) = tree.get("elements").and_then(Value::as_array) else {
        return false;
    };
    elements.iter().filter(|el| is_live(el)).any(|el| {
        let text_match = el
            .get("text")
            .and_then(Value::as_str)
            .is_some_and(|t| t.contains(needle));
        let label_match = el
            .get("label")
            .and_then(Value::as_str)
            .is_some_and(|l| l.contains(needle));
        text_match || label_match
    })
}

pub fn write_tiny_png(path: &Path) {
    fs::write(path, TINY_PNG).expect("write tiny png");
}

pub fn write_tiny_pdf(path: &Path) {
    fs::write(path, TINY_PDF).expect("write tiny pdf");
}

pub fn snap_target(env: &TestEnv, name: &str) -> PathBuf {
    if let Ok(dir) = std::env::var("OPEN_NOTES_SNAP_DIR") {
        let p = PathBuf::from(dir);
        let _ = fs::create_dir_all(&p);
        p.join(name)
    } else {
        env.path().join(name)
    }
}

pub fn assert_valid_png(path: &Path) {
    let bytes = fs::read(path).expect("read png");
    assert!(
        bytes.len() > 1000 && &bytes[..8] == b"\x89PNG\r\n\x1a\n",
        "expected valid non-empty PNG at {}, got {} bytes",
        path.display(),
        bytes.len()
    );
}

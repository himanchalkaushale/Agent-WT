use std::{fs, path::Path};

const PLACEHOLDER: &str = r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>agentwt</title>
    <style>
      body { font-family: system-ui, sans-serif; margin: 3rem; line-height: 1.5; }
      code { background: #eee; padding: 0.15rem 0.35rem; border-radius: 4px; }
    </style>
  </head>
  <body>
    <h1>agentwt web UI</h1>
    <p>The frontend has not been built yet.</p>
    <p>Run <code>cd web &amp;&amp; npm install &amp;&amp; npm run build</code>, then rebuild <code>agentwt</code>.</p>
  </body>
</html>
"#;

fn main() {
    let dist = Path::new("web/dist");
    if !dist.exists() {
        fs::create_dir_all(dist).expect("create web/dist");
    }
    let index = dist.join("index.html");
    if !index.exists() {
        fs::write(&index, PLACEHOLDER).expect("write placeholder index.html");
    }
    println!("cargo:rerun-if-changed=web/dist");
}

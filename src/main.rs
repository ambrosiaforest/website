use glob::glob;
use pulldown_cmark::{Options, Parser, html};
use std::env;
use std::fs;
use std::io::Error;
use std::path::{Path, PathBuf};
use axum::Router;
use tower_http::services::{ServeDir, ServeFile};

fn split_post(stem: &str) -> Option<((u32, u32, u32), &str)> {
    let mut parts = stem.splitn(4, '-');
    let y = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok()?;
    let d = parts.next()?.parse().ok()?;
    let title = parts.next()?;
    Some(((y, m, d), title))
}

fn insert_blog(input: &str, output: &str) -> Result<(), Error> {
    let input_dir = PathBuf::from(input);
    let index_path = PathBuf::from(output).join("index.xhtml");

    let mut posts = Vec::new();
    for entry in fs::read_dir(&input_dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }

        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if let Some((date, title)) = split_post(stem) {
            posts.push((date, stem.to_string(), title.replace('-', " ")));
        }
    }

    posts.sort_by(|a, b| b.0.cmp(&a.0));

    let mut list = String::new();
    for ((y, m, d), stem, title) in &posts {
        list.push_str(&format!(
            "<li>{y}-{m:02}-{d:02} <a href=\"{stem}.xhtml\">{title}</a></li>\n"
        ));
    }

    let index = fs::read_to_string(&index_path)?;
    fs::write(&index_path, index.replace("<!--blogs-->", &list))?;

    Ok(())
}

fn create_md(filename: &str, input: &str, output: &str) -> Result<(), Error> {
    let input_dir = PathBuf::from(input);
    let output_dir = PathBuf::from(output);

    std::fs::create_dir_all(&output_dir)?;

    let header = fs::read_to_string(input_dir.join("_header.xhtml"))?;
    let footer = fs::read_to_string(input_dir.join("_footer.xhtml"))?;
    let markdown = fs::read_to_string(input_dir.join(format!("{filename}.md")))?;

    let options = Options::empty();

    let parser = Parser::new_ext(&markdown, options);

    let mut body = String::new();
    html::push_html(&mut body, parser);

    let output_path = output_dir.join(format!("{filename}.xhtml"));
    fs::write(&output_path, format!("{header}{body}{footer}"))?;

    Ok(())
}

fn create_file(filename: &str, extension: &str, input: &str, output: &str) -> Result<(), Error> {
    let input_dir = PathBuf::from(input);
    let output_dir = PathBuf::from(output);

    std::fs::create_dir_all(&output_dir)?;

    let input_path = input_dir.join(format!("{filename}.{extension}"));
    let output_path = output_dir.join(format!("{filename}.{extension}"));

    fs::copy(input_path, output_path)?;

    Ok(())
}

fn create_xhtml(filename: &str, input: &str, output: &str) -> Result<(), Error> {
    let input_dir = PathBuf::from(input);
    let output_dir = PathBuf::from(output);

    std::fs::create_dir_all(&output_dir)?;

    let header = fs::read_to_string(input_dir.join("_header.xhtml"))?;
    let footer = fs::read_to_string(input_dir.join("_footer.xhtml"))?;
    let body = fs::read_to_string(input_dir.join(format!("{filename}.xhtml")))?;

    let output_path = output_dir.join(format!("{filename}.xhtml"));

    fs::write(&output_path, format!("{header}{body}{footer}"))?;

    Ok(())
}

fn sort_file(filename: &str, extension: &str, input: &str, output: &str) -> Result<(), Error> {
    match extension {
        "xhtml" => create_xhtml(filename, input, output),
        "md" => create_md(filename, input, output),
        _ => create_file(filename, extension, input, output),
    }
}

fn split_file(path: &Path) -> Option<(&str, &str)> {
    let filename = path.file_stem()?.to_str()?;
    let extension = path.extension()?.to_str()?;

    Some((filename, extension))
}

fn build_site(input: &str, output: &str) {
    for entry in glob(format!("{input}/*").as_str()).expect("failed to read glob pattern") {
        match entry {
            Ok(path) => {
                if let Some((filename, extension)) = split_file(&path) {
                    if let Err(e) = sort_file(filename, extension, input, output) {
                        eprintln!("failed to process {filename}.{extension}: {e}");
                    };
                }
            }
            Err(e) => println!("{:?}", e),
        }
    }

    if let Err(e) = insert_blog(input, output) {
        eprintln!("insert_blog failed: {e}");
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();

    let input = args.get(1).map(String::as_str).unwrap_or("www");
    let output = args.get(2).map(String::as_str).unwrap_or("dst");

    build_site(input, output);

    let addr = std::env::var("BIND").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let app = Router::new()
        .route_service("/", ServeFile::new("dst/index.xhtml"))
        .fallback_service(ServeDir::new("dst"));
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("serving dst/ on http://{}", listener.local_addr()?);
    axum::serve(listener, app).await?;

    Ok(())
}

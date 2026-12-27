use axum::Router;
use pulldown_cmark::{html, Options, Parser};
use std::env;
use std::fs;
use std::io::Error;
use std::path::{Path, PathBuf};
use tower_http::services::{ServeDir, ServeFile};

fn split_post(stem: &str) -> Option<((u32, u32, u32), &str)> {
    let mut parts = stem.splitn(4, '-');
    let y = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok()?;
    let d = parts.next()?.parse().ok()?;
    let title = parts.next()?;
    Some(((y, m, d), title))
}

fn collect_posts(
    dir: &Path,
    prefix: &str,
    posts: &mut Vec<((u32, u32, u32), String, String)>,
) -> Result<(), Error> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();

        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                collect_posts(&path, &format!("{prefix}{name}/"), posts)?;
            }
        } else if let Some((stem, "md")) = split_file(&path) {
            if let Some((date, title)) = split_post(stem) {
                posts.push((date, format!("{prefix}{stem}"), title.replace('-', " ")));
            }
        }
    }

    Ok(())
}

fn insert_blog(input: &str, output: &str) -> Result<(), Error> {
    let input_dir = PathBuf::from(input);
    let index_path = PathBuf::from(output).join("index.xhtml");
    let tab = "                    ";

    let mut posts = Vec::new();
    collect_posts(&input_dir, "", &mut posts)?;

    posts.sort_by(|a, b| b.0.cmp(&a.0));

    let mut list = String::new();
    for ((y, m, d), stem, title) in &posts {
        list.push_str(&format!(
            "\n{tab}<li>{y}-{m:02}-{d:02} <a href=\"{stem}.xhtml\">{title}</a></li>"
        ));
    }

    let index = fs::read_to_string(&index_path)?;
    fs::write(&index_path, index.replace("<!--blogs-->", &list))?;

    Ok(())
}

fn create_md(filename: &str, root: &str, input: &str, output: &str) -> Result<(), Error> {
    let input_dir = PathBuf::from(input);
    let output_dir = PathBuf::from(output);

    fs::create_dir_all(&output_dir)?;

    //let header = fs::read_to_string(input_dir.join("_header.xhtml"))?;
    //let footer = fs::read_to_string(input_dir.join("_footer.xhtml"))?;
    let header = fs::read_to_string(Path::new(root).join("_header.xhtml"))?;
    let footer = fs::read_to_string(Path::new(root).join("_footer.xhtml"))?;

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

    fs::create_dir_all(&output_dir)?;

    let input_path = input_dir.join(format!("{filename}.{extension}"));
    let output_path = output_dir.join(format!("{filename}.{extension}"));

    fs::copy(input_path, output_path)?;

    Ok(())
}

fn create_xhtml(filename: &str, root: &str, input: &str, output: &str) -> Result<(), Error> {
    let input_dir = PathBuf::from(input);
    let output_dir = PathBuf::from(output);

    fs::create_dir_all(&output_dir)?;

    //let header = fs::read_to_string(input_dir.join("_header.xhtml"))?;
    //let footer = fs::read_to_string(input_dir.join("_footer.xhtml"))?;
    let header = fs::read_to_string(Path::new(root).join("_header.xhtml"))?;
    let footer = fs::read_to_string(Path::new(root).join("_footer.xhtml"))?;

    let body = fs::read_to_string(input_dir.join(format!("{filename}.xhtml")))?;

    let output_path = output_dir.join(format!("{filename}.xhtml"));

    fs::write(&output_path, format!("{header}{body}{footer}"))?;

    Ok(())
}

fn sort_file(
    filename: &str,
    extension: &str,
    root: &str,
    input: &str,
    output: &str,
) -> Result<(), Error> {
    match extension {
        "xhtml" => create_xhtml(filename, root, input, output),
        "md" => create_md(filename, root, input, output),
        _ => create_file(filename, extension, input, output),
    }
}

fn split_file(path: &Path) -> Option<(&str, &str)> {
    let filename = path.file_stem()?.to_str()?;
    let extension = path.extension()?.to_str()?;

    Some((filename, extension))
}

fn build_dir(root: &str, input: &str, output: &str) -> Result<(), Error> {
    for entry in fs::read_dir(input)? {
        let path = entry?.path();

        if path
            .file_name()
            .is_some_and(|n| n == "_header.xhtml" || n == "_footer.xhtml")
        {
            continue;
        }

        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                build_dir(
                    root,
                    &format!("{input}/{name}"),
                    &format!("{output}/{name}"),
                )?;
            }
        } else if let Some((filename, extension)) = split_file(&path) {
            sort_file(filename, extension, root, input, output)?
        }
    }

    Ok(())
}

fn build_site(input: &str, output: &str) -> Result<(), Error> {
    build_dir(input, input, output)?;
    insert_blog(input, output)?;
    Ok(())
}

fn clear_dir(dir: &Path) -> Result<(), Error> {
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    fs::create_dir_all(dir)
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let args: Vec<String> = env::args().collect();

    let input = args.get(1).map(String::as_str).unwrap_or("www");
    let output = args.get(2).map(String::as_str).unwrap_or("dst");

    clear_dir(Path::new(output))?;

    build_site(input, output)?;

    let addr = std::env::var("BIND").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let app = Router::new()
        .route_service("/", ServeFile::new(format!("{output}/index.xhtml")))
        .fallback_service(ServeDir::new(output));
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("serving {output} on http://{}", listener.local_addr()?);
    axum::serve(listener, app).await?;

    Ok(())
}

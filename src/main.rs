use axum::{
    Router, http::header, response::IntoResponse, routing::get,
};
use std::{net::{Ipv4Addr, SocketAddr}, path::PathBuf};
use serde::Deserialize;
use std::fs::{File};
use toml::{Table};

const INDEX: &str = include_str!("public/index.html");
const CSS: &str = include_str!("public/style.css");
const SETUP: &str = include_str!("public/setup.html");

const WARN: &str = "[\x1b[33mWARN\x1b[0m]";
const OK: &str = "[\x1b[32mOK\x1b[0m]";
const FAIL: &str = "[\x1b[31mFAIL\x1b[0m]";
const GET: &str = "[\x1b[35mGET\x1b[0m]";
const POST: &str = "[\x1b[35mPOST\x1b[0m]";

#[derive(Deserialize)]
struct RawConfig {
    ip: String,
    port: u16,
    password: String,
}


struct Config {
    ip: Ipv4Addr,
    port: u16,
    password: String,
}

#[cfg(target_os = "linux")]
fn read_conf() -> Config {
    println!("{} Detected platform as linux", OK);
    if let Some(mut conf_file) = dirs::config_dir() {
        use std::fs;

        conf_file.push("ipp-webprint-server");
        let conf_folder = conf_file.clone();
        conf_file.push("conf.toml");
        if !conf_file.exists() {
            use std::io::{self, Write};

            

            if !conf_folder.exists() {
                std::fs::create_dir_all(conf_folder).expect(&format!("{} Failed to create config directory at ~/.config/ipp-webprint-server", FAIL));
            }
           File::create(conf_file).expect(&format!("{} Failed to create config file", FAIL));
            println!("{} Config file not found, please follow instructions here", WARN);
            print!("Please enter the printer's ip: ");
            io::stdout().flush().expect(&format!("{} Failed to flush stdout", FAIL));
            let mut ip_raw = String::new();
            io::stdin().read_line(&mut ip_raw).expect(&format!("{} Failed to read from stdin", FAIL));
            print!("Please enter a password, this will be used to access the web interface: ");
            io::stdout().flush().expect(&format!("{} Failed to flush stdout", FAIL));
            let mut pass = String::new();
            io::stdin().read_line(&mut pass).expect(&format!("{} Failed to read from stdin", FAIL));
            let ip_clean = ip_raw.trim();
            let pass_clean = pass.trim();
            let port: u16 = 631;
            let ip: Ipv4Addr = match ip_clean.parse::<Ipv4Addr>() {
                Ok(ip) => {
                    println!("{} IP is valid", OK);
                    ip
                },
                Err(e) => {
                    panic!("{} {}", FAIL, e);
                }
            };
            println!("{} Writing config file!", WARN);
            let mut conf_table = Table::new();
            conf_table.insert("ip".to_owned(), ip_clean.into()); // writing the string instead of the ipv4address into the toml file as its already been validated
            conf_table.insert("password".to_owned(), pass_clean.into());
            println!("{} Config saved", OK);
            return Config {
                ip: ip,
                port: port,
                password: pass_clean.to_string(),
            }
        }
        let conf_raw_file = fs::read_to_string(conf_file).expect("Failed to open config file");
        let conf_raw: RawConfig = toml::from_str(&conf_raw_file).expect(&format!("{} Failed to parse config file", FAIL));
        let ip_clean: Ipv4Addr = match conf_raw.ip.parse::<Ipv4Addr>() {
            Ok(ip) => ip,
            Err(e) => panic!("{} {}", FAIL, e),
        };
        return Config {
            ip: ip_clean,
            port: conf_raw.port,
            password: conf_raw.password,
        }

    } else {
        panic!("Failed to resolve configuration directory");
    }

}

#[tokio::main]
async fn main() {
    #[cfg(debug_assertions)]
    test_color_output();
    let config = read_conf();


    println!("{} listening on 127.0.0.1:3000", OK);
    let app = Router::new()
        .route("/", get(serve_index))
        .route("/style.css", get(serve_style));
    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

#[cfg(debug_assertions)]
fn test_color_output() {
    println!("COMPILED AS DEBUG");
    println!("testing color output");
    println!("{} YELLOW", WARN);
    println!("{} GREEN", OK);
    println!("{} RED", FAIL);
    println!("{} MAGENTA", GET);
    println!("{} MAGENTA", POST);
}

async fn serve_index() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        INDEX,
    )
}

async fn serve_style() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf8")],
        CSS,
    )
}
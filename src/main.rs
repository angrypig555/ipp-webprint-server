use axum::{
    Router, extract::{Multipart, multipart}, http::{StatusCode, header}, middleware::{self, Next}, response::IntoResponse, routing::get
};
use tower_http::validate_request::{ValidateRequestHeader, ValidateRequestHeaderLayer};
use tower_http::auth::AddAuthorizationLayer;
use std::{net::{Ipv4Addr, SocketAddr}, path::PathBuf};
use serde::Deserialize;
use std::fs::{File};
use toml::{Table};
use std::sync::{OnceLock, Arc};
use ipp::{operation::IppOperation, payload, prelude::*};
use std::io::Cursor;
use tokio_util::{bytes, io::ReaderStream};
use pdf2pwg::{Format::Pwg, Orientation::{self, Landscape, Portrait}, Resolution::Dpi300, *};
static URI: OnceLock<Uri> = OnceLock::new();
static USER: OnceLock<String> = OnceLock::new();

const INDEX: &str = include_str!("public/index.html");
const CSS: &str = include_str!("public/style.css");
const PRINT_R: &str = include_str!("public/print_response.html");
const PRINT_R_I: &str = include_str!("public/print_response_invalid.html");
const PRINT_R_R: &str = include_str!("public/print_response_rejected.html");
const PRINT_R_D: &str = include_str!("public/print_response_disconnect.html");
const PRINT_R_C: &str = include_str!("public/print_response_convert.html");

const WARN: &str = "[\x1b[33mWARN\x1b[0m]";
const OK: &str = "[\x1b[32mOK\x1b[0m]";
const FAIL: &str = "[\x1b[31mFAIL\x1b[0m]";
const GET: &str = "[\x1b[35mGET\x1b[0m]";
const POST: &str = "[\x1b[35mPOST\x1b[0m]";

#[derive(Deserialize)]
struct RawConfig {
    ip: String,
    port: u16,
    web_port: u16,
    username: String,
    password: String,
}

#[derive(Clone)]
struct Config {
    ip: Ipv4Addr,
    port: u16,
    web_port: u16,
    username: String,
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
            println!("{} Config file not found, please follow instructions here", WARN);
            println!("{WARN} To skip this, place an already created configuration file at ~/.config/ipp-webprint-server/conf.toml");
            print!("Please enter the printer's ip: ");
            io::stdout().flush().expect(&format!("{} Failed to flush stdout", FAIL));
            let mut ip_raw = String::new();
            io::stdin().read_line(&mut ip_raw).expect(&format!("{} Failed to read from stdin", FAIL));
            print!("Please enter a password, this will be used to access the web interface: ");
            io::stdout().flush().expect(&format!("{} Failed to flush stdout", FAIL));
            let mut pass = String::new();
            io::stdin().read_line(&mut pass).expect(&format!("{} Failed to read from stdin", FAIL));
            print!("Please enter a username for the web interface user: ");
            io::stdout().flush().expect(&format!("{} Failed to flush stdout", FAIL));
            let mut user = String::new();
            io::stdin().read_line(&mut user).expect(&format!("{} Failed to read from stdin", FAIL));
            print!("Please enter the port for the printer (631 is the most widely used): ");
            io::stdout().flush().expect(&format!("{} Failed to flush stdout", FAIL));
            let mut port= String::new();
            io::stdin().read_line(&mut port).expect(&format!("{} Failed to read from stdin", FAIL));
            print!("Please enter the port for the web interface (3000 is reccomended): ");
            io::stdout().flush().expect(&format!("{} Failed to flush stdout", FAIL));
            let mut web_port = String::new();
            io::stdin().read_line(&mut web_port).expect(&format!("{} Failed to read from stdin", FAIL));
            let ip_clean = ip_raw.trim();
            let pass_clean = pass.trim();
            let user_clean = user.trim();
            let port_clean = port.trim().parse::<u16>().expect(&format!("{FAIL} Failed to convert input into u16"));
            let web_port_clean = web_port.trim().parse::<u16>().expect(&format!("{FAIL} Failed to convert input into u16"));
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
            let mut file = File::create(&conf_file).expect(&format!("{} Failed to create config file", FAIL));
            let mut conf_table = Table::new();
            conf_table.insert("ip".to_owned(), ip_clean.into()); // writing the string instead of the ipv4address into the toml file as its already been validated
            conf_table.insert("username".to_owned(), user_clean.into());
            conf_table.insert("password".to_owned(), pass_clean.into());
            conf_table.insert("port".to_owned(), (port_clean as i64).into());
            conf_table.insert("web_port".to_owned(), (web_port_clean as i64).into());
            file.write_all(conf_table.to_string().as_bytes()).expect(&format!("{} Failed to write to config file", FAIL));
            println!("{} Config saved", OK);
            return Config {
                ip: ip,
                port: port_clean,
                web_port: web_port_clean,
                username: user_clean.to_string(),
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
            web_port: conf_raw.web_port,
            username: conf_raw.username,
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
    let printer_uri = format!("ipp://{}:{}/ipp/print", config.ip, config.port);
    URI.set(printer_uri.parse().expect(&format!("{FAIL} Failed to parse printer URI"))).expect(&format!("{FAIL} Failed to edit oncelock"));
    USER.set(config.username.clone());
    let uri: Uri = URI.get().unwrap().clone();
    println!("{} Fetching printer attributes", GET);
    let req = IppRequestResponse::new(
        IppVersion::v1_1(),
        Operation::GetPrinterAttributes,
        Some(uri.clone())
    ).expect(&format!("{FAIL} Failed to create IPP Request!"));
    let client= AsyncIppClient::new(uri);
    let resp = client.send(req).await.expect(&format!("{FAIL} Failed to send request"));
    if resp.header().status_code().is_success() {
        println!("{OK} Got printer attributes, printer is reachable");
    } else {
        panic!("{FAIL} Could not get printer attributes");
    }
    println!("{} listening on 127.0.0.1:3000", OK);
    let app = Router::new()
        .route("/", get(serve_index).post(print_document))
        .route("/style.css", get(serve_style))
        .layer(ValidateRequestHeaderLayer::basic(&config.username, &config.password));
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
    println!("{} Client requested index", GET);
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        INDEX,
    )
}

async fn serve_style() -> impl IntoResponse {
    println!("{} Client requested style.css", GET);
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf8")],
        CSS,
    )
}

async fn print_document(mut multipart: Multipart) -> impl IntoResponse{
    println!("{} Received document to print", POST);
    let mut pdf: Option<Vec<u8>> = None;
    let mut file_name = String::new();
    let mut orientation: Orientation = Landscape; // default is landscape
    let mut ftype = "application/pdf".to_string();
    while let Some(field) = multipart.next_field().await.unwrap() {
        
        let name = field.name().unwrap().to_string();
        
        
        if name == "file" {
            let mime = field.content_type().unwrap().to_string();
            if mime != "application/pdf" && mime != "text/plain" && mime != "application/octet-stream" {
                println!("{} Invalid file type, got {}, expected application/pdf, text/plain or application/octet-stream", FAIL, mime);
                return (   
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    [(header::CONTENT_TYPE, "text/html; charset=utf8")],
                    PRINT_R_I,
                )
            }
            ftype = mime.clone();
            let file_name = field.file_name().unwrap_or("doc.pdf").to_string();
            let data = field.bytes().await.unwrap();
            pdf = Some(data.to_vec());
            println!("{} Document name: {}", OK, file_name);
        } else if name == "orientation" {
            let data = field.bytes().await.unwrap();
            let value_str = std::str::from_utf8(&data).unwrap_or("");
            if value_str == "landscape" {
                orientation = Landscape;
            } else if value_str == "portrait" {
                orientation = Portrait;
            } else {
                orientation = Landscape;
                println!("{WARN} Orientation not provided, falling back to landscape");
            }
        }
        
    }
    let uri: Uri = URI.get().unwrap().clone();
    let pdf_bytes = match pdf {
            Some(bytes) => bytes,
            None => {
                println!("{FAIL} Request is missing data");
                return (
                    StatusCode::BAD_REQUEST,
                    [(header::CONTENT_TYPE, "text/html; charset=utf8")],
                    PRINT_R_I,
                )
            }
        };
    
    let print_job = if ftype == "application/pdf" {
        
        let pdf_arc = Arc::new(pdf_bytes);
        let pwg_payload: Vec<u8> =  match pdf2pwg::render(pdf_arc, Pwg, orientation, Dpi300, Dpi300).await {
            Ok(pwg) => {
                println!("{OK} Converted PDF to PWG");
                pwg
            }
            Err(e) => {
                println!("{FAIL} Failed to convert PDF to PWG {}", e);
                return (   
                    StatusCode::INTERNAL_SERVER_ERROR,
                    [(header::CONTENT_TYPE, "text/html; charset=utf8")],
                    PRINT_R_C,
                )
            }
        };
        let orientation_text = match orientation {
            Portrait => "portrait",
            Landscape => "landscape",
        };
        println!("{OK} Printing {} in {} mode", file_name, orientation_text);
        let file_payload = IppPayload::new(Cursor::new(pwg_payload));
        let user = USER.get().unwrap().clone();
        IppOperationBuilder::print_job(uri.clone(), file_payload).user_name(user).job_title("Webprint-job").document_format("image/pwg-raster").build().unwrap()
    } else if ftype == "text/plain" {
        println!("{OK} Printing {} in raw text mode", file_name);
        let file_payload = IppPayload::new(Cursor::new(pdf_bytes));
        let user = USER.get().unwrap().clone();
        IppOperationBuilder::print_job(uri.clone(), file_payload).user_name(user).job_title("Webprint-job").document_format("application/octet-stream").build().unwrap()
    } else {
        println!("{OK} Printing {} in raw text mode (FALLBACK, MIME TYPE {} IS UNKNOWN)", file_name, ftype);
        let file_payload = IppPayload::new(Cursor::new(pdf_bytes));
        let user = USER.get().unwrap().clone();
        IppOperationBuilder::print_job(uri.clone(), file_payload).user_name(user).job_title("Webprint-job").document_format("application/octet-stream").build().unwrap()
    };
    
    
    let client= AsyncIppClient::new(uri);
    match client.send(print_job).await {
        Ok(response) => {
            if response.header().status_code().is_success() {
                println!("{OK} Printer accepted new job");
            } else {
                println!("{FAIL} Printer rejected job with code {}", response.header().status_code());
                return (   
                    StatusCode::INTERNAL_SERVER_ERROR,
                    [(header::CONTENT_TYPE, "text/html; charset=utf8")],
                    PRINT_R_R,
                )
            }
        }
        Err(err) => {
            println!("{FAIL} Failed to connect to printer {err}");
            return (   
                StatusCode::BAD_GATEWAY,
                [(header::CONTENT_TYPE, "text/html; charset=utf8")],
                PRINT_R_D,
            )
        }
    }
    (   
        StatusCode::ACCEPTED,
        [(header::CONTENT_TYPE, "text/html; charset=utf8")],
        PRINT_R,
    )
}
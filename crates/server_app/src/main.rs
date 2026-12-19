use std::{path::PathBuf, sync::OnceLock};

use axum::{
    Router,
    extract::Query,
    routing::{get, post},
};
use clap::Parser;
use rand_core::OsRng;
use short_signed_id::ShortSignedId;
use tokio::net::TcpListener;

use serde::Deserialize;

mod email;
mod error;

static KEY: OnceLock<[u8; 128]> = OnceLock::new();

static DOMAIN: OnceLock<String> = OnceLock::new();
static API_KEY: OnceLock<Option<String>> = OnceLock::new();

#[derive(Parser, Debug)]
struct Args {
    #[arg(long, short)]
    key_file: PathBuf,
    #[arg(long, short)]
    bind: String,
    /// Domain for emails.
    #[arg(long, short, default_value = "unknown.invalid")]
    domain: String,
    /// API key for /api endpoint. DO NOT make other endpoints public even if you set this key!
    #[arg(long, short)]
    api_key: Option<String>,
    /// Disable /new endpoint. This is useful if you want to use this server only for email creation.
    #[arg(long)]
    disable_new: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let key: [u8; 128] = std::fs::read(args.key_file)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Key file must be exactly 128 bytes"))?;
    KEY.set(key).unwrap();

    DOMAIN.set(args.domain).unwrap();
    API_KEY.set(args.api_key).unwrap();

    let app = Router::new()
        .route("/verify", get(verify_id))
        .route("/api/v1/aliases", post(email::create::create_email)); // andy.io compatible endpoint
    let app = if args.disable_new {
        app
    } else {
        app.route("/new", get(new_id))
    };
    let listener = TcpListener::bind(args.bind).await.unwrap();
    axum::serve(listener, app).await.unwrap();
    Ok(())
}

#[derive(Deserialize)]
struct NewIdQuery {
    name: String,
}

async fn new_id(Query(params): Query<NewIdQuery>) -> Result<String, error::AppError> {
    let id = ShortSignedId::new(params.name, KEY.get().unwrap(), &mut OsRng)?;
    Ok(id.to_string())
}

#[derive(Deserialize)]
struct VerifyIdQuery {
    id: String,
}

async fn verify_id(Query(params): Query<VerifyIdQuery>) -> Result<String, error::AppError> {
    let id = ShortSignedId::parse(&params.id)?;
    if id.verify(KEY.get().unwrap())? {
        Ok("true".to_string())
    } else {
        Ok("false".to_string())
    }
}

//! A second client for the offline repository built by the trial.
//! Only reads files in the test directory. No network transport.
#![forbid(unsafe_code)]

use std::error::Error;
use std::fs;
use std::path::Path;
use tough::{FilesystemTransport, Prefix, RepositoryLoader, TargetName};
use url::Url;

fn local(path: &str) -> Url {
    Url::from_directory_path(Path::new(path).canonicalize().unwrap()).unwrap()
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let root = fs::read("trusted-root.json")?;
    let repo = RepositoryLoader::new(&root, local("meta"), local("packages"))
        .transport(FilesystemTransport)
        .datastore("cache")
        .load()
        .await?;
    if let Some(name) = std::env::args().nth(1) {
        let target = TargetName::new(name)?;
        repo.save_target(&target, "staging", Prefix::None).await?;
    }
    Ok(())
}

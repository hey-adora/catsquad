mod server;

pub mod api;
pub mod api_config;
pub mod assets;
pub mod state;

pub mod auth;
pub mod process_images;
pub mod scan_images;
pub mod utils;
// pub mod validation;
// pub mod web;

#[cfg(any(test, feature = "test_server"))]
use std::os::unix::fs::MetadataExt;

pub use server::server;

pub use server::promote_admin::promote_admin;
pub use utils::UserAgent;

#[cfg(any(test, feature = "test_server"))]
mod test_server;
#[cfg(any(test, feature = "test_server"))]
pub use test_server::TestServer;

#[cfg(any(test, feature = "test_server"))]
pub async fn get_file_size(file_path: impl AsRef<std::path::Path>) -> u32 {
    let file = tokio::fs::metadata(file_path).await.unwrap();
    file.size() as u32
}

#[cfg(any(test, feature = "test_server"))]
pub async fn get_file_hash_for_testing_by_path(file_path: impl AsRef<std::path::Path>) -> i64 {
    use catsquad_log::prelude::*;
    let file_path = file_path.as_ref();
    trace!("get_file_hash_for_testing_by_path {file_path:?}");
    let file = tokio::fs::read(file_path).await.unwrap();
    get_file_hash_for_testing(&file)
}

#[cfg(any(test, feature = "test_server"))]
pub fn get_file_hash_for_testing(file: &[u8]) -> i64 {
    use std::hash::Hasher;
    // let file = tokio::fs::read(file_path.as_ref()).await.unwrap();
    // let mut hasher = GxBuildHasher::default();
    let mut hasher = std::hash::DefaultHasher::default();
    // let mut hasher = GxHasher::with_seed(0);
    hasher.write(&file);
    let hash = hasher.finish();
    hash as i64
    // hash.to_string()
}

#[inline]
pub fn fibonacci(n: u64) -> u64 {
    match n {
        0 => 1,
        1 => 1,
        n => fibonacci(n - 1) + fibonacci(n - 2),
    }
}

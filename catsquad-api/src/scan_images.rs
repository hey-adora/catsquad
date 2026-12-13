use catsquad_db::Db;
use catsquad_log::prelude::*;
use catsquad_shared::{FileImageState, SessionTokenKind};
use std::{path::Path, thread::sleep_ms, time::Duration};

pub async fn scan_images_all(
    time: u64,
    db: Db,
    // storage_path: impl AsRef<Path>,
    // resolution_limit: u32,
) -> Result<(), anyhow::Error> {
    // let storage_path = storage_path.as_ref();
    let images = db
        .file_image_get_by_state(FileImageState::Scanning, 1)
        .await?;
    for image in images {
        let Some(next_image_state) = FileImageState::Scanning.next() else {
            error!("failed to get next image state");
            continue;
        };

        // TODO implement scanning
        tokio::time::sleep(Duration::from_secs(5)).await;

        // db.file_image_update_state(time, image.hash, next_image_state)
        //     .await?;
        db.file_image_update_state(
            SessionTokenKind::Root,
            time,
            image.hash,
            FileImageState::ErrorNSFW,
        )
        .await?;
    }
    Ok(())
}

use anyhow::anyhow;
use catsquad_db::Db;
use catsquad_log::prelude::*;
use catsquad_shared::{
    FILE_IMAGE_SCAN_HEIGHT, FILE_IMAGE_SCAN_POSTFIX_WITH_EXTENSION, FILE_IMAGE_SCAN_WIDTH,
    FILE_IMAGE_THUMBNAIL_POSTFIX_WITH_EXTENSION, FileImageState, Hash, SessionTokenKind, Uuid,
    i64_to_str,
};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

pub fn scale_res_by_width(width: u32, height: u32, new_width: u32) -> (u32, u32) {
    let ratio = height as f32 / width as f32;
    let new_height = ratio * new_width as f32;
    (new_width as u32, new_height as u32)
}

#[test]
fn test_scale_res_by_width() {
    let result = scale_res_by_width(1920, 1080, 1280);
    assert_eq!(result, (1280, 720));

    let result = scale_res_by_width(1080, 1920, 1280);
    assert_eq!(result, (1280, 2275));
}

pub fn scale_res_by_height(width: u32, height: u32, new_height: u32) -> (u32, u32) {
    let ratio = width as f32 / height as f32;
    let new_width = ratio * new_height as f32;
    (new_width as u32, new_height as u32)
}

#[test]
fn test_scale_res_by_height() {
    let result = scale_res_by_height(1920, 1080, 720);
    assert_eq!(result, (1280, 720));
    let result = scale_res_by_height(1080, 1920, 720);
    assert_eq!(result, (405, 720));
}

pub fn scale_resolution(width: u32, height: u32, clamp: u32) -> (u32, u32) {
    match (width, height) {
        (width, height) if width > clamp && width >= height => {
            scale_res_by_width(width, height, clamp)
        }
        (width, height) if height > clamp && height >= width => {
            scale_res_by_height(width, height, clamp)
        }
        (width, height) => (width, height),
    }
}

#[test]
fn test_scale_resolution() {
    let result = scale_resolution(1920, 1080, 1280);
    assert_eq!(result, (1280, 720));
    let result = scale_resolution(1080, 1920, 1280);
    assert_eq!(result, (720, 1280));
    let result = scale_resolution(1280, 720, 1280);
    assert_eq!(result, (1280, 720));
}

/// i keep param name as str to avoid duplicate i64_to_str calls
pub fn storage_file_path(
    storage_path: impl AsRef<Path>,
    name: impl AsRef<str>,
    extension: impl AsRef<OsStr>,
) -> PathBuf {
    storage_path
        .as_ref()
        .join(name.as_ref())
        .with_extension(extension.as_ref())
}

pub fn tmp_file_path(
    tmp_path: impl AsRef<Path>,
    name: impl AsRef<str>,
    extension: impl AsRef<OsStr>,
) -> PathBuf {
    tmp_path
        .as_ref()
        .join(name.as_ref())
        .with_extension(extension.as_ref())
}

pub fn thumbnail_file_path(storage_path: impl AsRef<Path>, name: impl AsRef<str>) -> PathBuf {
    storage_path.as_ref().join(format!(
        "{}{}",
        name.as_ref(),
        FILE_IMAGE_THUMBNAIL_POSTFIX_WITH_EXTENSION
    ))
}

pub fn scan_file_path(storage_path: impl AsRef<Path>, name: impl AsRef<str>) -> PathBuf {
    storage_path.as_ref().join(format!(
        "{}{}",
        name.as_ref(),
        FILE_IMAGE_SCAN_POSTFIX_WITH_EXTENSION
    ))
}

#[test]
fn test_paths() {
    assert_eq!(
        storage_file_path("/tmp", "0", "webp").to_str().unwrap(),
        "/tmp/0.webp"
    );
    assert_eq!(
        tmp_file_path("/tmp", "0", "webp").to_str().unwrap(),
        "/tmp/0.webp"
    );
    assert_eq!(
        thumbnail_file_path("/tmp", "0").to_str().unwrap(),
        "/tmp/0_thumbnail.webp"
    );
}

#[derive(Debug, Clone)]
pub struct ProccesedFileResult {
    pub path: PathBuf,
    pub already_existed: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ProccessFileErr {
    #[error("image not found input={input_path} output={output_path}")]
    ImageNotFound {
        input_path: PathBuf,
        output_path: PathBuf,
    },
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub async fn proccess_image(
    storage_path: impl AsRef<Path>,
    file_hash: Hash,
    file_extension: impl AsRef<OsStr>,
    // width: u32,
    // height: u32,
    // resolution_limit: u32,
    output_width: u32,
    output_height: u32,
    output_postfix: impl AsRef<str>,
) -> Result<ProccesedFileResult, ProccessFileErr> {
    // TODO fix performance, strings and format and Path are bad

    let storage_path = storage_path.as_ref();
    let output_postfix = output_postfix.as_ref();
    let file_hash_str = i64_to_str(file_hash);

    // thumbnail path
    let thumbnail_path = {
        let thumbnail_path = storage_path.join(format!("{}{}", file_hash_str, output_postfix));
        // let thumbnail_path = thumbnail_file_path(storage_path, &file_hash_str);

        if thumbnail_path.exists() {
            return Ok(ProccesedFileResult {
                path: thumbnail_path,
                already_existed: true,
            });
        }

        thumbnail_path
    };

    // create thumbnail
    let (arg_output_path, arg_input_path) = {
        // let (new_width, new_height) = scale_resolution(width, height, resolution_limit);

        let arg_input_path = storage_file_path(storage_path, file_hash_str, file_extension);
        let arg_input_path_str = arg_input_path
            .to_str()
            .ok_or_else(|| anyhow!("failed to get input_path"))?;

        let arg_output_path = thumbnail_path;
        let arg_output_path_str = arg_output_path
            .to_str()
            .ok_or_else(|| anyhow!("failed to get output_path"))?;

        let arg_scale = format!("scale={output_width}:{output_height}");

        let mut command = tokio::process::Command::new("ffmpeg");
        let command = command.args(&[
            "-y",
            "-i",
            arg_input_path_str,
            "-vf",
            &arg_scale,
            arg_output_path_str,
        ]);
        trace!("running command {command:?}");
        let result = command.output().await.map_err(|err| anyhow!("{err}"))?;

        let result = String::from_utf8(result.stdout).map_err(|err| anyhow!("{err}"))?;
        let result = result.trim();
        trace!("command output {result}");

        (arg_output_path, arg_input_path)
    };

    if !arg_output_path.exists() {
        return Err(ProccessFileErr::ImageNotFound {
            input_path: arg_output_path,
            output_path: arg_input_path,
        });
    }

    Ok(ProccesedFileResult {
        path: arg_output_path,
        already_existed: false,
    })
}

#[cfg(test)]
#[tokio::test]
async fn test_proccess_image_() {
    use tokio::fs;

    init_log();

    let img_path = "../assets/upload.svg";

    let server = crate::TestServer::new(0, "test_proccess_image_").await;
    let storage_path = server.state.get_storage_path().await;

    let storage_file_path = storage_file_path(storage_path.clone(), "0", "svg");

    // expect not found
    let result = proccess_image(
        storage_path.clone(),
        0,
        "svg",
        10,
        10,
        FILE_IMAGE_THUMBNAIL_POSTFIX_WITH_EXTENSION,
    )
    .await;
    assert!(matches!(result, Err(_)));

    fs::copy(img_path, storage_file_path).await.unwrap();

    let result = proccess_image(
        storage_path.clone(),
        0,
        "svg",
        10,
        10,
        FILE_IMAGE_THUMBNAIL_POSTFIX_WITH_EXTENSION,
    )
    .await;
    trace!("{result:#?}");
    assert!(matches!(result, Ok(_)));
}

pub async fn proccess_images_all(
    time: u64,
    db: Db,
    storage_path: impl AsRef<Path>,
    resolution_limit: u32,
) -> Result<(), anyhow::Error> {
    let storage_path = storage_path.as_ref();

    let images = db
        .file_image_get_by_state(FileImageState::Process, 100)
        .await?;

    'img_loop: for image in images {
        let (new_width, new_height) = scale_resolution(image.width, image.height, resolution_limit);

        let output_params = [
            (
                new_width,
                new_height,
                FILE_IMAGE_THUMBNAIL_POSTFIX_WITH_EXTENSION,
            ),
            (
                FILE_IMAGE_SCAN_WIDTH,
                FILE_IMAGE_SCAN_HEIGHT,
                FILE_IMAGE_SCAN_POSTFIX_WITH_EXTENSION,
            ),
        ];

        for (new_width, new_height, output_postfix) in output_params {
            let result = proccess_image(
                storage_path,
                image.hash,
                image.extension.as_str(),
                new_width,
                new_height,
                output_postfix,
            )
            .await;

            // try remove from database if its missing in storage
            if let Err(ProccessFileErr::ImageNotFound {
                input_path,
                output_path,
            }) = result
            {
                error!(
                    "missing image \n{:?}\n{:?}\n{:#?}",
                    input_path, output_path, image
                );
                db.file_image_remove(SessionTokenKind::Root, time, image.hash)
                    .await?;
                continue 'img_loop;
            }

            result?;

            let Some(next_image_state) = FileImageState::Process.next() else {
                error!("failed to get next image state");
                continue 'img_loop;
            };

            db.file_image_update_state(SessionTokenKind::Root, time, image.hash, next_image_state)
                .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[tokio::test]
async fn test_proccess_images_all() {
    init_log();

    let server = crate::TestServer::new(0, "test_proccess_images_all").await;
    let storage_path = server.state.get_storage_path().await;
    let input1_img = server.create_img_input(0).await;
    let input2_img = server.create_img_input(1).await;

    let (user1, session_key1) = server
        .user_add_full("prime", "prime@heyadora.com", "1234567890111GGd11$")
        .await;

    // add post
    let post1 = {
        let post1 = server
            .post_add("title", "description1", "tags1", session_key1)
            .await
            .unwrap();

        assert_eq!(post1.images.len(), 0);

        let image = server
            .post_update_image_add(
                post1.id,
                &[input1_img.saved_path.to_str().unwrap()],
                session_key1,
            )
            .await
            .unwrap();

        assert_eq!(image.state, FileImageState::default());

        post1
    };

    // get post
    {
        let post1 = server.post_add("", "", "", session_key1).await.unwrap();

        assert_eq!(post1.images.len(), 1);
        assert_eq!(post1.images[0].state, FileImageState::default());
    }

    // get status
    {
        let img1 = server
            .file_image_state_get_by_hash(input1_img.hash)
            .await
            .unwrap();

        assert_eq!(img1.state, FileImageState::default());
    }

    // proccess
    {
        assert!(input1_img.storage_path.exists());
        assert!(!input1_img.thumbnail_path.exists());

        proccess_images_all(0, server.state.db.clone(), storage_path.clone(), 1280)
            .await
            .unwrap();

        assert!(input1_img.storage_path.exists());
        assert!(input1_img.thumbnail_path.exists());
    }

    // get post
    {
        // gets the same post
        let post1 = server.post_add("", "", "", session_key1).await.unwrap();

        assert_eq!(post1.images.len(), 1);
        assert_eq!(
            post1.images[0].state,
            FileImageState::Process.next().unwrap() // becomes FileImageState::Scanning
        );
    }

    // get status
    {
        let img1 = server
            .file_image_state_get_by_hash(input1_img.hash)
            .await
            .unwrap();

        assert_eq!(img1.state, FileImageState::Process.next().unwrap()); // becomes FileImageState::Scanning
    }

    // proccess
    {
        proccess_images_all(0, server.state.db.clone(), storage_path.clone(), 1280)
            .await
            .unwrap();

        assert!(input1_img.storage_path.exists());
        assert!(input1_img.thumbnail_path.exists());
        assert!(input1_img.scan_path.exists());
    }

    // assert remove file unexpected:
    // if unproccesed file is missing when running proccess_images,
    // it should be removed from the database
    // removed from posts imgs
    // removed from users pfp's
    {
        use catsquad_db::DbFileImageGetByHashErr;
        use catsquad_shared::SessionTokenKind;
        use tokio::fs;

        let _files = server
            .post_update_image_add(
                post1.id,
                &[input2_img.saved_path.to_str().unwrap()],
                session_key1,
            )
            .await
            .unwrap();

        let _result = server
            .user_update_pfp(&[input2_img.saved_path.to_str().unwrap()], session_key1)
            .await
            .unwrap();

        let img2 = server
            .state
            .db
            .file_image_get_by_hash(SessionTokenKind::Root, input2_img.hash)
            .await
            .unwrap();

        assert!(input2_img.storage_path.exists());
        assert!(!input2_img.thumbnail_path.exists());
        assert!(!input2_img.scan_path.exists());

        assert_eq!(img2.state, FileImageState::default());
        assert_eq!(img2.used_count, 2);

        fs::remove_file(input2_img.storage_path.as_path())
            .await
            .unwrap();

        proccess_images_all(0, server.state.db.clone(), storage_path.clone(), 1280)
            .await
            .unwrap();

        let result = server
            .state
            .db
            .file_image_get_by_hash(SessionTokenKind::Root, input2_img.hash)
            .await;

        // gets the same post
        let post1 = server.post_add("", "", "", session_key1).await.unwrap();
        let user1 = server
            .state
            .db
            .user_get_by_username(SessionTokenKind::None, user1.username.clone())
            .await
            .unwrap();
        // let post1 = server.post_get_by_id(post1.id, session_key1).await.unwrap();

        assert!(!input2_img.storage_path.exists());
        assert!(!input2_img.thumbnail_path.exists());
        assert!(!input2_img.scan_path.exists());

        assert!(matches!(result, Err(DbFileImageGetByHashErr::NotFound)));
        assert_eq!(post1.images.len(), 1);
        assert_eq!(post1.images[0].hash, input1_img.hash);
        assert_eq!(user1.pfp_image_hash, 0);
    }
}

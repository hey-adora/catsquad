use catsquad_db::Db;
use catsquad_log::prelude::*;
use catsquad_shared::{
    ASSET_DEFAULT_DIRECTORY, ASSET_NAME_NSFW_DETECTION_MODEL, FileImageState, SessionTokenKind,
    i64_to_str,
};
use image::GenericImageView;
use image::imageops::FilterType;
use ndarray::{Array, ArrayBase, OwnedRepr};
use ort::environment::Environment;
use ort::inputs;
use ort::session::{Session, SessionOutputs};
use ort::value::TensorRef;
use std::sync::OnceLock;
use std::{env, path::Path, sync::Arc, time::Duration};
use tokio::fs;
use tokio::sync::RwLock;

use crate::process_images::scan_file_path;

pub fn ort_test_env() -> &'static Environment {
    static TEST_ENV: OnceLock<Environment> = OnceLock::new();
    TEST_ENV.get_or_init(|| {
        ort::init()
            .build()
            .expect("failed to create test environment")
    })
}

#[cfg(any(test, feature = "test_server"))]
pub async fn copy_model_for_tests(test_asset_path: impl AsRef<Path>) {
    let test_asset_path = test_asset_path.as_ref();
    if let Ok(current_dir) = env::current_dir() {
        let from_model_path = current_dir
            .join("..")
            .join(ASSET_DEFAULT_DIRECTORY)
            .join(ASSET_NAME_NSFW_DETECTION_MODEL);
        let to_modal_path = test_asset_path.join(ASSET_NAME_NSFW_DETECTION_MODEL);

        debug!("reading modal from {from_model_path:?} to {to_modal_path:?}");

        fs::copy(from_model_path, to_modal_path).await.unwrap();
    }
}

pub async fn init_scan_model(assets_path: impl AsRef<Path>) -> Session {
    let assets_path = assets_path.as_ref();
    let env = ort_test_env();
    // let env = ort::init().with_telemetry(false).build().unwrap();
    let modal_this = assets_path.join(ASSET_NAME_NSFW_DETECTION_MODEL);

    trace!("reading nsfw modal from {modal_this:?}");

    let model_nsfw = Session::builder(&env)
        .unwrap()
        .commit_from_file(modal_this)
        .unwrap();
    model_nsfw
}

#[derive(Clone, Debug)]
struct Inputs {
    pub width: u32,
    pub height: u32,
    pub data: ArrayBase<OwnedRepr<f32>, ndarray::Dim<[usize; 4]>, f32>,
}

fn img_to_rgb(img_path: impl AsRef<Path>) -> anyhow::Result<Inputs> {
    let original_img = image::open(img_path)?;
    let (img_width, img_height) = (original_img.width(), original_img.height());
    let mut input_input = Array::zeros((1, 3, img_width as usize, img_height as usize));
    for pixel in original_img.pixels() {
        let x = pixel.0 as _;
        let y = pixel.1 as _;
        let [r, g, b, _] = pixel.2.0;
        input_input[[0, 0, y, x]] = (r as f32) / 255.;
        input_input[[0, 1, y, x]] = (g as f32) / 255.;
        input_input[[0, 2, y, x]] = (b as f32) / 255.;
    }

    Ok(Inputs {
        width: img_width,
        height: img_height,
        data: input_input,
    })
}

pub async fn scan_images_all(
    time: u64,
    db: Db,
    ort_session: Arc<RwLock<Session>>,
    storage_path: impl AsRef<Path>,
    nsfw_score: f32,
    sfw_score: f32,
    // resolution_limit: u32,
) -> Result<(), anyhow::Error> {
    // let model Path::new(&assets_path).join(file_name);
    let storage_path = storage_path.as_ref();
    let ort_session = &mut *ort_session.write().await;

    let images = db
        .file_image_get_by_state(FileImageState::Scanning, 100)
        .await?;
    for image in images {
        let next_image_state = FileImageState::Scanning.next().unwrap();
        let image_hash_str = i64_to_str(image.hash);
        let scan_file_path = scan_file_path(&storage_path, image_hash_str);
        trace!("scan_file_path {scan_file_path:?}");

        let input = img_to_rgb(scan_file_path.clone());
        let input = match input {
            Ok(v) => v,
            Err(err) => {
                error!("error img_to_rgb {err} {scan_file_path:?} {image:#?}");
                tokio::time::sleep(Duration::from_secs(5)).await;
                break;
            }
        };

        let outputs: SessionOutputs =
            ort_session.run(inputs!["image" => TensorRef::from_array_view(&input.data)?])?;

        let output = outputs["logits"]
            .try_extract_array::<f32>()?
            .t()
            .into_owned();

        trace!("MODEL OUTPUT {output:?}");

        let result_nsfw_score = output[[0, 0]];
        let result_sfw_score = output[[1, 0]];

        let new_img_state = if result_nsfw_score > nsfw_score && result_sfw_score < sfw_score {
            FileImageState::ErrorNSFW
        } else {
            next_image_state
        };

        db.file_image_update_state(SessionTokenKind::Root, time, image.hash, new_img_state)
            .await?;

        // let outputs: SessionOutputs =
        //     model.run(inputs!["image" => TensorRef::from_array_view(&input.data)?])?;
        // println!("{outputs:#?}");

        // let env = Environment::current();

        // TODO implement scanning

        // db.file_image_update_state(time, image.hash, next_image_state)
        //     .await?;
    }
    Ok(())
}

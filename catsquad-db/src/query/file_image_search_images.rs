use crate::{Db, DbFileImageSearch, DbFileImageSearchBuilderErr};
use catsquad_log::prelude::*;
use catsquad_shared::{FileImageState, Order, SessionTokenKind};

impl Db {
    pub async fn image_search_images(
        &self,
        auth_session_token: SessionTokenKind,
        offset: usize,
        limit: usize,
        state: Option<FileImageState>,
        order: Order,
        search: impl Into<String>,
    ) -> Result<Vec<DbFileImageSearch>, DbFileImageSearchBuilderErr> {
        let result = self
            .file_image_search_builder(
                auth_session_token,
                false,
                offset,
                limit,
                state,
                order,
                search,
            )
            .await;

        match result {
            Ok(crate::DbImageSearchBuilder::Images(images)) => Ok(images),
            Ok(crate::DbImageSearchBuilder::Pagination(_pagination)) => {
                error!("invalid quary, should only return images");
                Err(DbFileImageSearchBuilderErr::InternalError)
            }
            Err(err) => Err(err),
        }
    }
}

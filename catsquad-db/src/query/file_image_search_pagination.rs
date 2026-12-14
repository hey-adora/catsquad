use crate::{Db, DbFileImageSearchBuilderErr};
use catsquad_log::prelude::*;
use catsquad_shared::{FileImageState, Order, SessionTokenKind};

impl Db {
    pub async fn image_search_pagination(
        &self,
        auth_session_token: SessionTokenKind,
        state: Option<FileImageState>,
        search: impl Into<String>,
    ) -> Result<u32, DbFileImageSearchBuilderErr> {
        let result = self
            .file_image_search_builder(
                auth_session_token,
                true,
                0,
                0,
                state,
                Order::ThreeTwoOne,
                search,
            )
            .await;

        match result {
            Ok(crate::DbImageSearchBuilder::Pagination(pagination)) => Ok(pagination),
            Ok(crate::DbImageSearchBuilder::Images(_images)) => {
                error!("invalid quary, should only return pages");
                Err(DbFileImageSearchBuilderErr::InternalError)
            }
            Err(err) => Err(err),
        }
    }
}

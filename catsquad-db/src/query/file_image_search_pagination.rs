use crate::{Db, DbFileImageSearchBuilderErr};
use catsquad_log::prelude::*;
use catsquad_shared::{FileImageState, SessionTokenKind};

impl Db {
    pub async fn image_search_pagination(
        &self,
        auth_session_token: SessionTokenKind,
        offset: usize,
        limit: usize,
        state: Option<FileImageState>,
    ) -> Result<u32, DbFileImageSearchBuilderErr> {
        let result = self
            .file_image_search_builder(auth_session_token, true, offset, limit, state)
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

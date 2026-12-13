use crate::{Db, DbFileImage};
use catsquad_log::prelude::*;
use catsquad_shared::FileImageState;

#[derive(Debug, thiserror::Error)]
pub enum DbPostGetByStateErr {
    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),
}

impl Db {
    pub async fn file_image_get_by_state(
        &self,
        image_state: FileImageState,
        limit: usize,
    ) -> Result<Vec<DbFileImage>, DbPostGetByStateErr> {
        let pool = &self.db;

        let query = "SELECT * FROM files_images WHERE image_state = $1 ORDER BY image_created_at ASC LIMIT $2;";

        let result = sqlx::query_as(query)
            .bind(image_state.as_str())
            .bind(limit as i64)
            .fetch_all(pool)
            .await;

        debug!("query {query}\nresults {result:?}");

        let img = match result {
            Ok(v) => v,
            Err(err) => {
                error!("unexpected db error {err}");
                return Err(DbPostGetByStateErr::Db(err));
            }
        };

        Ok(img)
    }
}

// test in /api/post_update_state

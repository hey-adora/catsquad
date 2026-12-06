use crate::{Db, XTimestamp};
use catsquad_log::prelude::*;
use catsquad_shared::FileImageState;

#[derive(Debug, thiserror::Error)]
pub enum DbPostUpdateStateErr {
    #[error("not found")]
    NotFound,

    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),

    #[error("internal error {0}")]
    InternalError(String),
}

impl Db {
    pub async fn file_image_update_state(
        &self,
        time: u64,
        file_hash: i64,
        new_state: FileImageState,
    ) -> Result<(), DbPostUpdateStateErr> {
        let pool = &self.db;

        let query = "UPDATE files_images SET
                            image_state = $3,
                            image_modified_at = $1
                            WHERE image_hash = $2";

        let result = sqlx::query(query)
            .bind(XTimestamp(time as i64))
            .bind(file_hash)
            .bind(new_state.as_str())
            .execute(pool)
            .await;

        debug!("file_image_update_state query: {query}\nresult: {result:#?}");

        let result = match result {
            Ok(v) => v,
            Err(sqlx::Error::RowNotFound) => {
                return Err(DbPostUpdateStateErr::NotFound);
            }
            Err(err) => {
                error!("unexpected db error {err}");
                return Err(DbPostUpdateStateErr::Db(err));
            }
        };

        let affected = result.rows_affected();
        if affected != 1 {
            let error = format!(
                "something is wrong, updated wrong number of rows, expected 1, got {}, query {}, params {} {}",
                affected, query, file_hash, time
            );
            error!("{error}");
            return Err(DbPostUpdateStateErr::InternalError(error));
        }
        Ok(())
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_post_update_state() {
    use crate::{DbPostGet, DbUser, user_add_for_testing};
    use catsquad_shared::FileImageState;

    init_log();

    let db = Db::test_db(0, "test_post_update_state").await;

    let user = user_add_for_testing(&db, 0, "hey", "pss", "hey@heyadora.com", 10, 10).await;
    let user2 = user_add_for_testing(&db, 0, "hey2", "pss", "hey2@heyadora.com", 10, 10).await;

    let (post, post2) = {
        use catsquad_shared::PostState;

        let post = db
            .post_add(0, user.username.clone(), "title", "description", "")
            .await
            .unwrap();
        db.post_update_state(0, user.username.clone(), post.id, PostState::Active)
            .await
            .unwrap();

        let post2 = db
            .post_add(1, user2.username.clone(), "title2", "description", "")
            .await
            .unwrap();
        db.post_update_state(0, user2.username.clone(), post2.id, PostState::Active)
            .await
            .unwrap();

        (post, post2)
    };

    // add images
    {
        let add_post_file_fn =
            async |time: u64, user: &DbUser, post: &DbPostGet, hash: i64, size: u32| {
                db.post_update_image_add(
                    time,
                    user.username.clone(),
                    post.id,
                    size,
                    hash,
                    "png",
                    50,
                    50,
                )
                .await
            };
        add_post_file_fn(3, &user, &post, 10, 1).await.unwrap();
        add_post_file_fn(4, &user, &post, 20, 1).await.unwrap();
        add_post_file_fn(5, &user2, &post2, 10, 1).await.unwrap();
    }

    // assert success
    {
        let images = db
            .file_image_get_by_state(FileImageState::default())
            .await
            .unwrap();
        assert_eq!(images.len(), 2);
        assert_eq!(images[0].hash, 10);
        assert_eq!(images[0].state, FileImageState::default());
        assert_eq!(images[0].used_count, 2);
        assert_eq!(images[1].hash, 20);
        assert_eq!(images[1].state, FileImageState::default());
        assert_eq!(images[1].used_count, 1);

        db.file_image_update_state(6, 10, FileImageState::Active)
            .await
            .unwrap();

        let images = db
            .file_image_get_by_state(FileImageState::default())
            .await
            .unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].hash, 20);
        assert_eq!(images[0].state, FileImageState::default());
        assert_eq!(images[0].used_count, 1);
    }
}

use crate::{Db, DbComment};
use catsquad_log::prelude::*;
use catsquad_shared::FileImageState;

#[derive(Debug, thiserror::Error)]
pub enum DbCommentGetByIdErr {
    #[error("not found")]
    NotFound,

    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),
}

impl Db {
    /// dont use in api, it has no permission checks
    pub async fn comment_get_by_id(
        &self,
        comment_id: i64,
    ) -> Result<DbComment, DbCommentGetByIdErr> {
        let pool = &self.db;
        let query = "SELECT
                                comment_id,
                                comment_user_id,
                                user_username as comment_user_username,
                                user_pfp_image_hash as comment_user_pfp_hash,
                                coalesce(image_state, $2) as comment_user_pfp_state,
                                comment_post_id,
                                comment_replies_count,
                                comment_parents,
                                comment_text,
                                comment_modified_at,
                                comment_created_at
                            FROM comments
                            JOIN users ON comment_user_id=user_id
                            LEFT JOIN files_images ON user_pfp_image_hash=image_hash
                            WHERE comment_id = $1";

        trace!("about to run {query}");

        let result = sqlx::query_as(query)
            .bind(comment_id)
            .bind(FileImageState::default().as_str())
            .fetch_one(pool)
            .await;

        let comment = match result {
            Ok(v) => v,
            Err(sqlx::Error::RowNotFound) => {
                return Err(DbCommentGetByIdErr::NotFound);
            }
            Err(err) => {
                error!("unexpected db error {err}");
                return Err(DbCommentGetByIdErr::Db(err));
            }
        };

        Ok(comment)
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_comment_get_by_id() {
    use crate::user_add_for_testing;
    use catsquad_shared::{FileImageState, PostState, SessionTokenKind};

    init_log();
    let db = Db::test_db(0, "test_comment_get_by_id").await;

    let user = user_add_for_testing(&db, 0, "hey", "pss", "hey@heyadora.com", 10, 10).await;

    let post1 = db
        .post_add(0, user.username.clone(), "title", "description", "tags")
        .await
        .unwrap();
    db.post_update_state(0, user.username.clone(), post1.id, PostState::Active)
        .await
        .unwrap();

    let comment1 = db
        .comment_add(0, user.username.clone(), post1.id, None, "one")
        .await
        .unwrap();

    let result = db.comment_get_by_id(comment1.id).await.unwrap();

    assert_eq!(result.id, result.id);
    assert_eq!(result.user_pfp_hash, 0);
    assert_eq!(result.user_pfp_state, FileImageState::default());

    db.user_update_pfp(
        0,
        user.username.clone(),
        async move |_, _| (),
        10,
        666,
        "webp",
        10,
        10,
    )
    .await
    .unwrap();

    let result = db.comment_get_by_id(comment1.id).await.unwrap();

    assert_eq!(result.id, result.id);
    assert_eq!(result.user_pfp_hash, 666);
    assert_eq!(result.user_pfp_state, FileImageState::default());

    db.file_image_update_state(SessionTokenKind::Root, 0, 666, FileImageState::Active)
        .await
        .unwrap();

    let result = db.comment_get_by_id(comment1.id).await.unwrap();

    assert_eq!(result.id, result.id);
    assert_eq!(result.user_pfp_hash, 666);
    assert_eq!(result.user_pfp_state, FileImageState::Active);
}

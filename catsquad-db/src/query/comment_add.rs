use crate::{Db, DbAuthErr, XTimestamp};
use catsquad_log::prelude::*;
use catsquad_shared::{FileImageState, PostState};

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct DbComment {
    #[sqlx(rename = "comment_id")]
    pub id: i64,
    #[sqlx(rename = "comment_user_id")]
    pub user_id: i64,
    #[sqlx(rename = "comment_user_username")]
    pub user_username: String,
    #[sqlx(rename = "comment_user_pfp_hash")]
    pub user_pfp_hash: i64,
    #[sqlx(rename = "comment_user_pfp_state")]
    #[sqlx(try_from = "String")]
    pub user_pfp_state: FileImageState,
    #[sqlx(rename = "comment_post_id")]
    pub post_id: i64,
    #[sqlx(rename = "comment_replies_count")]
    #[sqlx(try_from = "i64")]
    pub replies_count: u32,
    #[sqlx(default, rename = "comment_parent_id")]
    pub parent_id: Option<i64>, // exists just for cascade_delete
    #[sqlx(rename = "comment_parents")]
    pub parents: Vec<i64>,
    #[sqlx(rename = "comment_text")]
    pub text: String,
    #[sqlx(rename = "comment_modified_at")]
    #[sqlx(try_from = "XTimestamp")]
    pub modified_at: u64,
    #[sqlx(rename = "comment_created_at")]
    #[sqlx(try_from = "XTimestamp")]
    pub created_at: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum DbCommentAddErr {
    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),

    #[error("post \"{0}\" was not found")]
    PostNotFound(i64),

    #[error("user \"{0}\" was not found")]
    UserNotFound(String),

    #[error("reply_comment \"{0}\" was not found")]
    ParentNotFound(i64),

    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[error("internal server error")]
    InternalServerErr,
}

fn from_db_auth_err(value: DbAuthErr) -> DbCommentAddErr {
    match value {
        DbAuthErr::Unauthorized(err) => DbCommentAddErr::Unauthorized(err),
        DbAuthErr::InternalServerErr => DbCommentAddErr::InternalServerErr,
    }
}

impl Db {
    /// Create table Comments and indexes
    pub async fn comment_define(&self) {
        let pool = &self.db;
        let query = "
            CREATE TABLE comments (
                comment_id int8 PRIMARY KEY generated always as identity,
                comment_user_id int8 NOT NULL references users(user_id) ON DELETE CASCADE,
                comment_post_id int8 NOT NULL references posts(post_id) ON DELETE CASCADE,
                comment_replies_count int8 DEFAULT 0,
                comment_parent_id int8 references comments(comment_id) ON DELETE CASCADE,
                comment_parents int8[] DEFAULT array[]::int8[],
                comment_text text NOT NULL,
                comment_modified_at timestamp NOT NULL,
                comment_created_at timestamp NOT NULL
            );
            CREATE INDEX comment_user_id_idx ON comments (comment_user_id);
        ";
        trace!("about to run {query}");
        let _result = sqlx::raw_sql(query).execute(pool).await.unwrap();
    }

    /// Insert comment.
    /// Targets self.
    pub async fn comment_add(
        &self,
        time: u64,
        user_username: impl Into<String>,
        post_id: i64,
        comment_parent_id: Option<i64>,
        text: impl Into<String>,
    ) -> Result<DbComment, DbCommentAddErr> {
        let pool = &self.db;
        let user_username = user_username.into();
        let text = text.into();

        let mut tx = pool
            .begin()
            .await
            .inspect_err(|err| error!("post_like_add {err}"))?;

        // get post
        {
            let query = "
                SELECT
                       user_username AS post_user_username,
                       post_state
                FROM posts
                JOIN users ON post_user_id=user_id
                WHERE
                    post_id = $1";

            let result = sqlx::query_as(query)
                .bind(post_id)
                .fetch_one(&mut *tx)
                .await;

            debug!("query: {query}\nresult: {result:#?}");

            let (post_user_username, post_state): (String, String) = match result {
                Ok(v) => v,
                Err(sqlx::Error::RowNotFound) => {
                    return Err(DbCommentAddErr::PostNotFound(post_id));
                }
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbCommentAddErr::Db(err));
                }
            };

            // auth
            {
                let post_state = PostState::try_from(post_state)
                    .inspect_err(|err| error!("{err}"))
                    .map_err(|_err| DbCommentAddErr::InternalServerErr)?;

                let post_is_mine = user_username == post_user_username;
                let post_is_active = post_state.is_active();
                let post_is_draft = post_state.is_draft();

                let can_read_post = !post_is_draft && (post_is_active || post_is_mine);

                if !can_read_post {
                    return Err(DbCommentAddErr::Unauthorized("unauthorized".to_string()));
                }
            }
        }

        // if exists: update parent and parent id's
        let parent_ids = if let Some(parent_id) = comment_parent_id {
            // let query = "SELECT comment_parents FROM comments WHERE comment_id=$1";
            let query = "UPDATE comments SET
                               comment_replies_count = comment_replies_count + 1,
                               comment_modified_at = $2
                               WHERE comment_id=$1
                               RETURNING comment_parents";

            let result = sqlx::query_as(query)
                .bind(parent_id)
                .bind(XTimestamp(time as i64))
                .fetch_one(&mut *tx)
                .await;

            debug!("query: {query}\nresult: {result:#?}");

            let (mut parent_ids,): (Vec<i64>,) = match result {
                Ok(v) => v,
                Err(sqlx::Error::RowNotFound) => {
                    return Err(DbCommentAddErr::ParentNotFound(parent_id));
                }
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbCommentAddErr::Db(err));
                }
            };

            parent_ids.push(parent_id);

            parent_ids
        } else {
            Vec::new()
        };

        let parent_id = parent_ids.last().cloned();

        // insert comment
        let (comment_id, comment_user_id) = {
            let query = "
                    INSERT INTO comments (
                            comment_user_id,
                            comment_post_id,
                            comment_parents,
                            comment_text,
                            comment_modified_at,
                            comment_created_at,
                            comment_parent_id
                        )
                        SELECT user_id, $2, $3, $4, $5, $5, $6
                            FROM users
                            WHERE user_username = $1
                        RETURNING comment_id, comment_user_id
                    ";

            let result = sqlx::query_as(query)
                .bind(&user_username)
                .bind(post_id)
                .bind(&parent_ids)
                .bind(&text)
                .bind(XTimestamp(time as i64))
                .bind(parent_id)
                .fetch_one(&mut *tx)
                .await;

            debug!(
                "query: {query}
                    $1 = {user_username}
                    $2 = {post_id}
                    $3 = {parent_ids:?}
                    $4 = {text:?}
                    $5 = {time:?}
                    $6 = {parent_id:?}
                    nresult: {result:#?}
                    "
            );

            let (comment_id, comment_user_id): (i64, i64) = match result {
                Ok(v) => v,
                Err(sqlx::Error::RowNotFound) => {
                    return Err(DbCommentAddErr::UserNotFound(user_username));
                }
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbCommentAddErr::Db(err));
                }
            };

            (comment_id, comment_user_id)
        };

        // get user
        let query = "
                SELECT
                    user_pfp_image_hash,
                    coalesce(image_state, $2) as user_pfp_image_state
                FROM users
                LEFT JOIN files_images ON user_pfp_image_hash=image_hash
                WHERE user_username = $1
            ";

        let result = sqlx::query_as(query)
            .bind(&user_username)
            .bind(FileImageState::default().as_str())
            .fetch_one(&mut *tx)
            .await;

        debug!("query: {query}\n$1={user_username}\nresult: {result:#?}");

        let (pfp_hash, pfp_state): (i64, String) = match result {
            Ok(v) => v,
            Err(err) => {
                error!("unexpected db error {err}");
                return Err(DbCommentAddErr::Db(err));
            }
        };
        let pfp_state = FileImageState::try_from(pfp_state)
            .inspect_err(|err| error!("comment_add pfp_state {err}"))
            .map_err(|_| DbCommentAddErr::InternalServerErr)?;

        tx.commit()
            .await
            .inspect_err(|err| error!("post_like_add {err}"))?;

        let comment = DbComment {
            id: comment_id,
            user_id: comment_user_id,
            user_username,
            user_pfp_hash: pfp_hash,
            user_pfp_state: pfp_state,
            parent_id,
            post_id,
            replies_count: 0,
            parents: parent_ids,
            text,
            modified_at: time,
            created_at: time,
        };

        Ok(comment)
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_comment_add() {
    // TODO check un-authorized errors

    use crate::user_add_for_testing;
    use catsquad_shared::FileImageState;
    use catsquad_shared::SessionTokenKind;

    init_log();
    let db = Db::test_db(0, "test_comment_add").await;

    let user = user_add_for_testing(&db, 0, "hey", "pss", "hey@heyadora.com", 10, 10).await;

    // create post
    let post1 = {
        let post1 = db
            .post_add(0, user.username.clone(), "title", "description", "tags")
            .await
            .unwrap();
        db.post_update_state(0, user.username.clone(), post1.id, PostState::Active)
            .await
            .unwrap();

        post1
    };

    let comment1 = db
        .comment_add(0, user.username.clone(), post1.id, None, "one")
        .await
        .unwrap();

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

    // assert success
    {
        let comment2 = db
            .comment_add(
                1,
                user.username.clone(),
                post1.id,
                Some(comment1.id),
                "one3",
            )
            .await
            .unwrap();

        db.file_image_update_state(SessionTokenKind::Root, 0, 666, FileImageState::Active)
            .await
            .unwrap();

        let comment3 = db
            .comment_add(
                2,
                user.username.clone(),
                post1.id,
                Some(comment2.id),
                "one4",
            )
            .await
            .unwrap();

        let comments = db.comment_get_all().await.unwrap();

        assert_eq!(comment1.user_pfp_hash, 0);
        assert_eq!(comment1.user_pfp_state, FileImageState::default());

        assert_eq!(comment2.user_pfp_hash, 666);
        assert_eq!(comment2.user_pfp_state, FileImageState::default());

        assert_eq!(comment3.user_pfp_hash, 666);
        assert_eq!(comment3.user_pfp_state, FileImageState::Active);

        assert_eq!(comments.len(), 3);
        assert_eq!(comments[0].parents.len(), 2);
        assert_eq!(comments[0].user_pfp_hash, 666);
        assert_eq!(comments[0].user_pfp_state, FileImageState::Active);
        assert_eq!(comments[0].parent_id, Some(comment2.id));
        assert_eq!(comments[0].parents[0], comment1.id);
        assert_eq!(comments[0].parents[1], comment2.id);
        assert_eq!(comments[0].text, "one4");
        assert_eq!(comments[1].parents.len(), 1);
        assert_eq!(comments[1].parent_id, Some(comment1.id));
        assert_eq!(comments[1].parents[0], comment1.id);
        assert_eq!(comments[1].text, "one3");
        assert_eq!(comments[2].parents.len(), 0);
        assert_eq!(comments[2].parent_id, None);
        assert_eq!(comments[2].text, "one");
    }

    // assert errors
    {
        let result = db
            .comment_add(0, user.username.clone(), 0, None, "one1")
            .await;
        assert!(matches!(result, Err(DbCommentAddErr::PostNotFound(_))));

        let result = db.comment_add(0, "invalid", post1.id, None, "one2").await;
        assert!(matches!(result, Err(DbCommentAddErr::UserNotFound(_))));

        let result = db
            .comment_add(0, user.username.clone(), post1.id, Some(0), "one2")
            .await;
        assert!(matches!(result, Err(DbCommentAddErr::ParentNotFound(_))));
    }
}

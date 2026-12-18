use crate::{
    Db, DbFileImageRemoveTxErr, DbUserGetBySessionAndRolesErr, DbUserGetBySessionAndRolesSimpleErr,
    XTimestamp, auth_id, auth_perms,
};
use catsquad_log::prelude::*;
use catsquad_shared::{PostState, RoleValue, SessionTokenKind, contains_perms_or_is_root};

#[derive(Debug, thiserror::Error)]
pub enum DbPostRemoveErr {
    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),

    #[error("comment \"{0}\" was not found")]
    NotFound(i64),

    // #[error("user \"{0}\" was not found")]
    // UserNotFound(String),
    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[error(transparent)]
    Image(#[from] DbFileImageRemoveTxErr),

    #[error("internal server error")]
    InternalServerError,
}

fn from_user_get_by_session_and_roles_err(value: DbUserGetBySessionAndRolesErr) -> DbPostRemoveErr {
    match DbUserGetBySessionAndRolesSimpleErr::from(value) {
        DbUserGetBySessionAndRolesSimpleErr::Unauthorized(err) => {
            DbPostRemoveErr::Unauthorized(err)
        }
        DbUserGetBySessionAndRolesSimpleErr::Db(err) => DbPostRemoveErr::Db(err),
    }
}

impl Db {
    pub async fn post_remove(
        &self,
        auth_session_token: SessionTokenKind,
        time: u64,
        mut callback_remove_image: impl AsyncFnMut(i64, &str),
        post_id: i64,
    ) -> Result<(), DbPostRemoveErr> {
        let pool = &self.db;
        // let user_username = user_username.into();

        let mut tx = pool
            .begin()
            .await
            .inspect_err(|err| error!("post_like_add {err}"))?;

        // check auth
        let (user_id, can_remove_any_post) = {
            let user = self
                .auth_required_tx(&mut *tx, auth_session_token, &[] as &[RoleValue])
                .await
                .map_err(from_user_get_by_session_and_roles_err)?;
            let user_permissions = auth_perms(&user);
            let user_id = auth_id(&user);
            // let user_username = auth_username(&user);

            let can_remove_any_post = contains_perms_or_is_root(
                auth_session_token,
                &[RoleValue::PermissionPostRemoveAny],
                &user_permissions,
            );

            (user_id, can_remove_any_post)
        };

        // get post
        let (images, post_user_id) = {
            let query = "SELECT
                                user_id,
                                post_state,
                                post_images_hashes
                               FROM posts
                               JOIN users ON post_user_id=user_id
                               WHERE post_id = $1";

            let result = sqlx::query_as(query)
                .bind(post_id)
                .fetch_one(&mut *tx)
                .await;

            debug!("query: {query}\nresult: {result:#?}");

            let (post_user_id, post_state, images): (i64, String, Vec<i64>) = match result {
                Ok(v) => v,
                Err(sqlx::Error::RowNotFound) => {
                    return Err(DbPostRemoveErr::NotFound(post_id));
                }
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbPostRemoveErr::Db(err));
                }
            };

            // TODO add better err msg
            let post_state = PostState::try_from(post_state)
                .map_err(|err| DbPostRemoveErr::InternalServerError)?;

            // check auth
            {
                let is_my_post = post_user_id == user_id;
                let can_remove_post = is_my_post || can_remove_any_post;

                if !can_remove_post {
                    return Err(DbPostRemoveErr::Unauthorized(format!(
                        "is my post {is_my_post}, can remove any post {can_remove_any_post}"
                    )));
                }

                match post_state {
                    PostState::Draft => {
                        return Err(DbPostRemoveErr::Unauthorized(
                            "cant remove draft".to_string(),
                        ));
                    }
                    PostState::Hidden => (),
                    PostState::Active => (),
                }
            }

            (images, post_user_id)
        };

        let mut delete_these_images = Vec::<(i64, String)>::new();
        let mut total_removed_imgs_size = 0;

        for hash in images {
            let (img_used_count, img_size, extension) =
                self.file_image_remove_tx(&mut *tx, time, hash).await?;
            if img_used_count == 0 {
                delete_these_images.push((hash, extension));
            }
            total_removed_imgs_size += img_size;
        }

        // update user
        {
            let query = "UPDATE users SET
                            user_used_storage_bytes = user_used_storage_bytes - $1,
                            user_modified_at = $2
                            WHERE user_id = $3";

            let result = sqlx::query(query)
                .bind(total_removed_imgs_size as i64)
                .bind(XTimestamp(time as i64))
                .bind(&post_user_id)
                .execute(&mut *tx)
                .await;

            debug!(
                "query {query}, $1={total_removed_imgs_size } $2={time} $3={post_user_id:?}, result: {result:#?}"
            );

            let _result = match result {
                Ok(v) => v,
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbPostRemoveErr::Db(err));
                }
            };
        }

        // delete post like
        {
            let query = "DELETE FROM posts WHERE post_id = $1";

            let result = sqlx::query(query).bind(post_id).execute(&mut *tx).await;

            debug!("query: {query}\nresult: {result:#?}");

            let result = match result {
                Ok(v) => v,
                // Err(sqlx::Error::RowNotFound) => {
                //     DOESNT GET TRIGGERED ON DELETE
                // }
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbPostRemoveErr::Db(err));
                }
            };

            let affected = result.rows_affected();

            match affected {
                0 => return Err(DbPostRemoveErr::NotFound(post_id)),
                1 => (),
                _ => panic!("query is wrong, it must only delete 1 row max"),
            }
        }

        //

        tx.commit()
            .await
            .inspect_err(|err| error!("post_like_add {err}"))?;

        for (hash, extension) in delete_these_images {
            callback_remove_image(hash, extension.as_str()).await;
        }

        Ok(())
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_post_remove() {
    use crate::user_add_i;
    use catsquad_shared::SessionTokenKind;

    init_log();

    let db = Db::test_db(0, "test_post_remove").await;

    let (user, token1) = user_add_i(&db, 0, 0).await;
    let (user2, token2) = user_add_i(&db, 0, 1).await;

    let callback_remove = async move |hash: i64, extension: &str| {
        //
    };

    let result = db
        .post_remove(SessionTokenKind::Root, 0, callback_remove, 0)
        .await;
    assert!(matches!(result, Err(DbPostRemoveErr::NotFound(_))));

    let post1_id = {
        let post1 = db
            .post_add(0, user.username.clone(), "title", "description", "tags")
            .await
            .unwrap();

        db.post_update_state(0, user.username.clone(), post1.id, PostState::Active)
            .await
            .unwrap();

        db.post_update_image_add(0, user.username.clone(), post1.id, 1, 666, "png", 15, 15)
            .await
            .unwrap();

        db.post_update_image_add(0, user.username.clone(), post1.id, 1, 667, "png", 15, 15)
            .await
            .unwrap();

        db.post_like_add(0, user2.username.clone(), post1.id)
            .await
            .unwrap();

        let comment1 = db
            .comment_add(0, user2.username.clone(), post1.id, None, "one")
            .await
            .unwrap();

        db.comment_add(
            0,
            user2.username.clone(),
            post1.id,
            Some(comment1.id),
            "one1",
        )
        .await
        .unwrap();

        post1.id
    };

    let post2_id = {
        let post2 = db
            .post_add(0, user.username.clone(), "title2", "description", "tags")
            .await
            .unwrap();
        db.post_update_state(0, user.username.clone(), post2.id, PostState::Active)
            .await
            .unwrap();

        db.post_update_image_add(0, user.username.clone(), post2.id, 1, 667, "png", 15, 15)
            .await
            .unwrap();

        db.post_like_add(0, user2.username.clone(), post2.id)
            .await
            .unwrap();

        db.comment_add(0, user.username.clone(), post2.id, None, "one2")
            .await
            .unwrap();
        post2.id
    };

    // assert errors
    {
        let result = db
            .post_remove(SessionTokenKind::None, 0, callback_remove, post1_id)
            .await;
        assert!(matches!(result, Err(DbPostRemoveErr::Unauthorized(_))));

        let result = db.post_remove(token2, 0, callback_remove, post1_id).await;
        assert!(matches!(result, Err(DbPostRemoveErr::Unauthorized(_))));

        let result = db.post_remove(token2, 0, callback_remove, 0).await;
        assert!(matches!(result, Err(DbPostRemoveErr::NotFound(_))));

        let posts = db.post_get_all().await.unwrap();
        let comments = db.comment_get_all().await.unwrap();
        let likes = db.post_like_get_all().await.unwrap();

        assert_eq!(posts.len(), 2);
        assert_eq!(comments.len(), 3);
        assert_eq!(likes.len(), 2);
    }

    // assert success
    {
        use crate::DbFileImageGetByHashErr;

        let user1 = db
            .user_get_by_username(SessionTokenKind::None, "prime0")
            .await
            .unwrap();
        let user2 = db
            .user_get_by_username(SessionTokenKind::None, "prime1")
            .await
            .unwrap();
        let img1 = db
            .file_image_get_by_hash(SessionTokenKind::Root, 666)
            .await
            .unwrap();
        let img2 = db
            .file_image_get_by_hash(SessionTokenKind::Root, 667)
            .await
            .unwrap();

        assert_eq!(user1.used_storage_bytes, 3);
        assert_eq!(user2.used_storage_bytes, 0);
        assert_eq!(img1.used_count, 1);
        assert_eq!(img2.used_count, 2);

        db.post_remove(token1, 0, callback_remove, post1_id)
            .await
            .unwrap();

        let user1 = db
            .user_get_by_username(SessionTokenKind::None, "prime0")
            .await
            .unwrap();
        let user2 = db
            .user_get_by_username(SessionTokenKind::None, "prime1")
            .await
            .unwrap();
        let img1 = db.file_image_get_by_hash(SessionTokenKind::Root, 666).await;
        let img2 = db
            .file_image_get_by_hash(SessionTokenKind::Root, 667)
            .await
            .unwrap();

        let posts = db.post_get_all().await.unwrap();
        let comments = db.comment_get_all().await.unwrap();
        let likes = db.post_like_get_all().await.unwrap();

        assert_eq!(user1.used_storage_bytes, 1);
        assert_eq!(user2.used_storage_bytes, 0);
        assert!(matches!(img1, Err(DbFileImageGetByHashErr::NotFound)));
        assert_eq!(img2.used_count, 1);

        assert_eq!(posts.len(), 1);
        assert_eq!(comments.len(), 1);
        assert_eq!(likes.len(), 1);
        assert_eq!(posts[0].title, "title2");
        assert_eq!(comments[0].text, "one2");
        assert_eq!(likes[0].post_id, post2_id);
    }

    // assert auth again
    {
        let result = db.post_remove(token2, 0, callback_remove, post2_id).await;
        assert!(matches!(result, Err(DbPostRemoveErr::Unauthorized(_))));
    }

    // assert success remove_any_post
    {
        db.role_update_value(
            SessionTokenKind::Root,
            0,
            user2.roles[0],
            vec![RoleValue::PermissionPostRemoveAny],
        )
        .await
        .unwrap();

        let result = db.post_remove(token2, 0, callback_remove, post2_id).await;
        assert!(matches!(result, Ok(_)));
    }
}

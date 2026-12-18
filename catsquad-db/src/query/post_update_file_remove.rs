use crate::{
    Db, DbUserGetBySessionAndRolesErr, DbUserGetBySessionAndRolesSimpleErr, XTimestamp, auth_id,
    auth_perms, query::file_image_remove_tx::DbFileImageRemoveTxErr,
};
use catsquad_log::prelude::*;
use catsquad_shared::{RoleValue, SessionTokenKind, contains_perms_or_is_root};

#[derive(Debug, thiserror::Error)]
pub enum DbPostUpdateImageRemoveErr {
    #[error("post not found")]
    PostNotFound,

    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[error("file already exists")]
    FileNotFound,

    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),

    #[error("internal error {0}")]
    InternalError(String),

    #[error("image remove error {0}")]
    ImageRemove(#[from] DbFileImageRemoveTxErr),
}

fn from_user_get_by_session_and_roles_err(
    value: DbUserGetBySessionAndRolesErr,
) -> DbPostUpdateImageRemoveErr {
    match DbUserGetBySessionAndRolesSimpleErr::from(value) {
        DbUserGetBySessionAndRolesSimpleErr::Unauthorized(err) => {
            DbPostUpdateImageRemoveErr::Unauthorized(err)
        }
        DbUserGetBySessionAndRolesSimpleErr::Db(err) => DbPostUpdateImageRemoveErr::Db(err),
    }
}

impl Db {
    pub async fn post_update_file_remove(
        &self,
        auth_session_token: SessionTokenKind,
        time: u64,
        callback_remove_image: impl AsyncFnOnce(i64, &str),
        post_id: i64,
        file_hash: i64,
    ) -> Result<u32, DbPostUpdateImageRemoveErr> {
        let mut tx = self
            .db
            .begin()
            .await
            .inspect_err(|err| error!("post_update_file_remove {err}"))?;

        // check auth
        let (user_id, can_remove_any_post_image) = {
            let user = self
                .auth_required_tx(&mut *tx, auth_session_token, &[] as &[RoleValue])
                .await
                .map_err(from_user_get_by_session_and_roles_err)?;
            let user_permissions = auth_perms(&user);
            let user_id = auth_id(&user);
            // let user_username = auth_username(&user);

            let can_remove_any_post_image = contains_perms_or_is_root(
                auth_session_token,
                &[RoleValue::PermissionPostImageRemoveAny],
                &user_permissions,
            );

            (user_id, can_remove_any_post_image)
        };

        // get post
        let (post_img_pos, post_images_hashes, post_size_bytes, post_user_id) = {
            let query = "SELECT
                                user_id,
                                post_images_hashes,
                                post_size_bytes
                               FROM posts
                               JOIN users ON post_user_id = user_id
                               WHERE post_id = $1";
            // let query = "SELECT image_used_count FROM files_images WHERE image_hash=$1";
            let result = sqlx::query_as(query)
                .bind(post_id)
                .fetch_one(&mut *tx)
                .await;

            debug!("query {query}, result: {result:#?}");

            let result = match result {
                Ok(v) => v,
                Err(sqlx::Error::RowNotFound) => {
                    return Err(DbPostUpdateImageRemoveErr::PostNotFound);
                }
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbPostUpdateImageRemoveErr::Db(err));
                }
            };
            let (post_user_id, post_images_hashes, post_size_bytes): (i64, Vec<i64>, i64) = result;

            // check auth
            {
                let is_my_post = post_user_id == user_id;
                let can_remove_post_image = is_my_post || can_remove_any_post_image;
                if !can_remove_post_image {
                    return Err(DbPostUpdateImageRemoveErr::Unauthorized(format!(
                        "is_my_post {is_my_post}, can_remove_any_post_image {can_remove_post_image}"
                    )));
                }
            }

            let Some(post_img_pos) = post_images_hashes.iter().position(|v| *v == file_hash) else {
                return Err(DbPostUpdateImageRemoveErr::FileNotFound);
            };

            (
                post_img_pos,
                post_images_hashes,
                post_size_bytes as u32,
                post_user_id,
            )
        };

        // remove image
        let (img_used_count, img_size_bytes, extension) =
            self.file_image_remove_tx(&mut *tx, time, file_hash).await?;

        // update post
        {
            let new_post_size_bytes = post_size_bytes.checked_sub(img_size_bytes).ok_or_else(|| DbPostUpdateImageRemoveErr::InternalError(format!("{post_size_bytes} - {img_size_bytes} < 0 = post_size_bytes - img_size_bytes = post_id {post_id}"))).inspect_err(|err| error!("{err}"))?;
            let mut new_post_images_hashes = post_images_hashes;
            new_post_images_hashes.remove(post_img_pos);

            let query = "UPDATE posts SET
                            post_images_hashes = $1,
                            post_size_bytes = $2,
                            post_modified_at = $3
                            WHERE post_id = $4";

            let result = sqlx::query(query)
                .bind(new_post_images_hashes)
                .bind(new_post_size_bytes as i64)
                .bind(XTimestamp(time as i64))
                .bind(post_id)
                .execute(&mut *tx)
                .await;

            debug!("query: {query}\nresult: {result:#?}");

            let result = match result {
                Ok(v) => v,
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbPostUpdateImageRemoveErr::Db(err));
                }
            };

            if result.rows_affected() != 1 {
                return Err(DbPostUpdateImageRemoveErr::InternalError(
                    "rows affected != 1".to_string(),
                ));
            }
        }

        // update user
        {
            // let new_user_used_storage_bytes = user_used_storage_bytes + file_size;

            let query = "UPDATE users SET
                            user_used_storage_bytes = user_used_storage_bytes - $1,
                            user_modified_at = $2
                            WHERE user_id = $3";

            let result = sqlx::query(query)
                .bind(img_size_bytes as i64)
                .bind(XTimestamp(time as i64))
                .bind(&post_user_id)
                .execute(&mut *tx)
                .await;

            debug!("query: {query}\nresult: {result:#?}");

            let result = match result {
                Ok(v) => v,
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbPostUpdateImageRemoveErr::Db(err));
                }
            };

            if result.rows_affected() != 1 {
                return Err(DbPostUpdateImageRemoveErr::InternalError(
                    "rows affected != 1".to_string(),
                ));
            }
        }

        tx.commit()
            .await
            .inspect_err(|err| error!("post_update_file_remove {err}"))?;

        if img_used_count == 0 {
            callback_remove_image(file_hash, extension.as_str()).await;
        }

        Ok(img_used_count)
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_post_update_file_remove() {
    use crate::user_add_with_roles;
    use catsquad_shared::SessionTokenKind;

    init_log();

    let db = Db::test_db(0, "test_post_update_file_remove").await;

    let callback_remove_file = async move |hash: i64, extension: &str| {
        //
    };

    let (user, user_token) = user_add_with_roles(
        &db,
        0,
        35,
        15,
        "hey",
        "pss",
        "hey@heyadora.com",
        vec![] as Vec<&'static str>,
    )
    .await;

    let (user2, user2_token) = user_add_with_roles(
        &db,
        1,
        10,
        10,
        "hey2",
        "pss",
        "hey2@heyadora.com",
        vec![] as Vec<&'static str>,
    )
    .await;

    let (post1, post2) = {
        use catsquad_shared::PostState;

        let post1 = db
            .post_add(0, user.username.clone(), "title1", "description1", "tags")
            .await
            .unwrap();
        db.post_update_state(0, user.username.clone(), post1.id, PostState::Active)
            .await
            .unwrap();

        let post2 = db
            .post_add(0, user.username.clone(), "title2", "description2", "tags")
            .await
            .unwrap();
        db.post_update_state(0, user.username.clone(), post2.id, PostState::Active)
            .await
            .unwrap();

        (post1, post2)
    };

    // add few imgs
    {
        db.post_update_image_add(0, user.username.clone(), post2.id, 15, 12, "png", 10, 10)
            .await
            .unwrap();
        db.post_update_image_add(0, user.username.clone(), post1.id, 5, 11, "png", 10, 10)
            .await
            .unwrap();
        db.post_update_image_add(0, user.username.clone(), post1.id, 15, 12, "png", 10, 10)
            .await
            .unwrap();

        let post1 = db.post_get_by_id(user_token, post1.id).await.unwrap();
        let user1 = db
            .user_get_by_username(SessionTokenKind::None, user.username.clone())
            .await
            .unwrap();
        let img1 = db
            .file_image_get_by_hash(SessionTokenKind::Root, 11)
            .await
            .unwrap();
        let img2 = db
            .file_image_get_by_hash(SessionTokenKind::Root, 12)
            .await
            .unwrap();

        assert_eq!(post1.images.len(), 2);
        assert_eq!(post1.images[0].hash, 11);
        assert_eq!(post1.images[1].hash, 12);
        assert_eq!(post1.size_bytes, 20);
        assert_eq!(user1.used_storage_bytes, 35);
        assert_eq!(img1.used_count, 1);
        assert_eq!(img2.used_count, 2);
    }

    // assert errors
    {
        let result = db
            .post_update_file_remove(SessionTokenKind::Root, 0, callback_remove_file, 0, 0)
            .await;
        assert!(matches!(
            result,
            Err(DbPostUpdateImageRemoveErr::PostNotFound)
        ));

        let result = db
            .post_update_file_remove(SessionTokenKind::Root, 0, callback_remove_file, post1.id, 0)
            .await;
        assert!(matches!(
            result,
            Err(DbPostUpdateImageRemoveErr::FileNotFound)
        ));
    }

    // assert auth
    {
        let result = db
            .post_update_file_remove(SessionTokenKind::None, 0, callback_remove_file, post1.id, 0)
            .await;
        assert!(matches!(
            result,
            Err(DbPostUpdateImageRemoveErr::Unauthorized(_))
        ));

        let result = db
            .post_update_file_remove(user2_token, 0, callback_remove_file, post1.id, 0)
            .await;
        assert!(matches!(
            result,
            Err(DbPostUpdateImageRemoveErr::Unauthorized(_))
        ));
    }

    // assert success
    {
        use crate::DbFileImageGetByHashErr;

        let post1_file = db
            .post_update_file_remove(
                SessionTokenKind::Root,
                0,
                callback_remove_file,
                post1.id,
                11,
            )
            .await
            .unwrap();

        let post1 = db.post_get_by_id(user_token, post1.id).await.unwrap();
        let user1 = db
            .user_get_by_username(SessionTokenKind::None, user.username.clone())
            .await
            .unwrap();
        let img1 = db.file_image_get_by_hash(SessionTokenKind::Root, 11).await;
        let img2 = db
            .file_image_get_by_hash(SessionTokenKind::Root, 12)
            .await
            .unwrap();

        assert_eq!(post1_file, 0);
        assert_eq!(post1.images.len(), 1);
        assert_eq!(post1.images[0].hash, 12);
        assert_eq!(post1.size_bytes, 15);
        assert_eq!(user1.used_storage_bytes, 30);
        assert!(matches!(img1, Err(DbFileImageGetByHashErr::NotFound)));
        assert_eq!(img2.used_count, 2);
    }

    // assert success
    {
        use crate::DbFileImageGetByHashErr;

        let post1_file = db
            .post_update_file_remove(
                SessionTokenKind::Root,
                0,
                callback_remove_file,
                post1.id,
                12,
            )
            .await
            .unwrap();

        let post1 = db.post_get_by_id(user_token, post1.id).await.unwrap();
        let user1 = db
            .user_get_by_username(SessionTokenKind::None, user.username.clone())
            .await
            .unwrap();
        let img1 = db.file_image_get_by_hash(SessionTokenKind::Root, 11).await;
        let img2 = db
            .file_image_get_by_hash(SessionTokenKind::Root, 12)
            .await
            .unwrap();

        assert_eq!(post1_file, 1);
        assert_eq!(post1.images.len(), 0);
        assert_eq!(post1.size_bytes, 0);
        assert_eq!(user1.used_storage_bytes, 15);
        assert!(matches!(img1, Err(DbFileImageGetByHashErr::NotFound)));
        assert_eq!(img2.used_count, 1);
    }

    // assert auth again
    {
        let result = db
            .post_update_file_remove(user2_token, 0, callback_remove_file, post2.id, 0)
            .await;
        assert!(matches!(
            result,
            Err(DbPostUpdateImageRemoveErr::Unauthorized(_))
        ));
    }

    // assert - perm delete any post image
    {
        db.role_update_value(
            SessionTokenKind::Root,
            0,
            user2.roles[0],
            vec![RoleValue::PermissionPostImageRemoveAny],
        )
        .await
        .unwrap();

        let result = db
            .post_update_file_remove(user2_token, 0, callback_remove_file, post2.id, 12)
            .await;
        trace!("wtf {result:#?}");
        assert!(matches!(result, Ok(_)));
    }
}

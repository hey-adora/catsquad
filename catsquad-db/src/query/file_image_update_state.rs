use crate::{Db, DbUserGetBySessionAndRolesErr, DbUserGetBySessionAndRolesSimpleErr, XTimestamp};
use catsquad_log::prelude::*;
use catsquad_shared::{FileImageState, RoleValue, SessionTokenKind};

#[derive(Debug, thiserror::Error)]
pub enum DbFileImageUpdateStateErr {
    #[error("not found")]
    NotFound,

    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),

    #[error("unauthorized")]
    Unauthorized(String),

    #[error("internal error {0}")]
    InternalError(String),
}

fn from_user_get_by_session_and_roles_err(
    value: DbUserGetBySessionAndRolesErr,
) -> DbFileImageUpdateStateErr {
    match DbUserGetBySessionAndRolesSimpleErr::from(value) {
        DbUserGetBySessionAndRolesSimpleErr::Unauthorized(err) => {
            DbFileImageUpdateStateErr::Unauthorized(err)
        }
        DbUserGetBySessionAndRolesSimpleErr::Db(err) => DbFileImageUpdateStateErr::Db(err),
    }
}

impl Db {
    pub async fn file_image_update_state(
        &self,
        auth_session_token: SessionTokenKind,
        time: u64,
        file_hash: i64,
        new_state: FileImageState,
    ) -> Result<(), DbFileImageUpdateStateErr> {
        let pool = &self.db;
        let mut tx = pool
            .begin()
            .await
            .inspect_err(|err| error!("role_add {err}"))?;

        // check auth
        let _user = self
            .auth_required_tx(
                &mut *tx,
                auth_session_token,
                &[RoleValue::PermissionImageUpdateState],
            )
            .await
            .map_err(from_user_get_by_session_and_roles_err)?;

        // update files_images
        {
            let query = "UPDATE files_images SET
                            image_state = $3,
                            image_modified_at = $1
                            WHERE image_hash = $2";

            let result = sqlx::query(query)
                .bind(XTimestamp(time as i64))
                .bind(file_hash)
                .bind(new_state.as_str())
                .execute(&mut *tx)
                .await;

            debug!("file_image_update_state query: {query}\nresult: {result:#?}");

            let result = match result {
                Ok(v) => v,
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbFileImageUpdateStateErr::Db(err));
                }
            };

            let affected = result.rows_affected();
            match affected {
                0 => return Err(DbFileImageUpdateStateErr::NotFound),
                1 => (),
                _ => {
                    let error = format!(
                        "something is wrong, updated wrong number of rows, expected 1, got {}, query {}, params {} {}",
                        affected, query, file_hash, time
                    );
                    error!("{error}");
                    return Err(DbFileImageUpdateStateErr::InternalError(error));
                }
            }
        }

        tx.commit()
            .await
            .inspect_err(|err| error!("role_add {err}"))?;

        Ok(())
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_file_image_update_state() {
    use crate::{DbPostGet, DbUser, user_add_for_testing};
    use catsquad_shared::FileImageState;

    init_log();

    let db = Db::test_db(0, "test_file_image_update_state").await;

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

    // assert limit
    {
        let images = db
            .file_image_get_by_state(FileImageState::default(), 1)
            .await
            .unwrap();
        assert_eq!(images.len(), 1);
    }

    // assert success
    {
        let images = db
            .file_image_get_by_state(FileImageState::default(), 100)
            .await
            .unwrap();
        assert_eq!(images.len(), 2);
        assert_eq!(images[0].hash, 10);
        assert_eq!(images[0].state, FileImageState::default());
        assert_eq!(images[0].used_count, 2);
        assert_eq!(images[1].hash, 20);
        assert_eq!(images[1].state, FileImageState::default());
        assert_eq!(images[1].used_count, 1);

        db.file_image_update_state(SessionTokenKind::Root, 6, 10, FileImageState::Active)
            .await
            .unwrap();

        let images = db
            .file_image_get_by_state(FileImageState::default(), 100)
            .await
            .unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].hash, 20);
        assert_eq!(images[0].state, FileImageState::default());
        assert_eq!(images[0].used_count, 1);
    }
}

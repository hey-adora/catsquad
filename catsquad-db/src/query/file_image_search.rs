use crate::{Db, DbUserGetBySessionAndRolesErr, DbUserGetBySessionAndRolesSimpleErr};
use catsquad_log::prelude::*;
use catsquad_shared::{FileImageState, RoleValue, SessionTokenKind};

#[derive(Debug, thiserror::Error)]
pub enum DbFileImageSearchErr {
    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),

    #[error("unauthorized")]
    Unauthorized(String),
    // #[error("internal error")]
    // InternalError,
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct DbFileImageSearch {
    #[sqlx(rename = "image_hash")]
    pub hash: i64,

    #[sqlx(rename = "image_state")]
    #[sqlx(try_from = "String")]
    pub state: FileImageState,
}

fn from_user_get_by_session_and_roles_err(
    value: DbUserGetBySessionAndRolesErr,
) -> DbFileImageSearchErr {
    match DbUserGetBySessionAndRolesSimpleErr::from(value) {
        DbUserGetBySessionAndRolesSimpleErr::Unauthorized(err) => {
            DbFileImageSearchErr::Unauthorized(err)
        }
        DbUserGetBySessionAndRolesSimpleErr::Db(err) => DbFileImageSearchErr::Db(err),
    }
}

impl Db {
    pub async fn file_image_search(
        &self,
        auth_session_token: SessionTokenKind,
    ) -> Result<Vec<DbFileImageSearch>, DbFileImageSearchErr> {
        // let mut tx = self.db.begin().await?;
        let pool = &self.db;
        let mut tx = pool
            .begin()
            .await
            .inspect_err(|err| error!("post_like_add {err}"))?;

        // check auth
        let _user = self
            .auth_required(
                &mut *tx,
                auth_session_token,
                &[RoleValue::PermissionImageSearch],
            )
            .await
            .map_err(from_user_get_by_session_and_roles_err)?;

        // get images
        let images = {
            let query = "SELECT
                                    image_hash,
                                    image_state
                                 FROM files_images
                                 ORDER BY image_created_at
                                 LIMIT 100";

            let result = sqlx::query_as(query).fetch_all(&mut *tx).await;

            let images: Vec<DbFileImageSearch> = match result {
                Ok(v) => v,
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbFileImageSearchErr::Db(err));
                }
            };

            images
        };

        tx.commit()
            .await
            .inspect_err(|err| error!("post_like_add {err}"))?;
        // tx.commit().await?;

        Ok(images)
        // Ok(img_used_count)
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_file_image_search() {
    use crate::user_add_with_roles;
    use catsquad_shared::{RoleValue, SessionTokenKind};

    init_log();

    let db = Db::test_db(0, "test_file_image_search").await;

    let (user, token) = user_add_with_roles(
        &db,
        0,
        10,
        10,
        "hey",
        "pss",
        "hey@heyadora.com",
        vec![] as Vec<RoleValue>,
    )
    .await;

    let post1 = db.post_add(0, "hey", "title", "foo", "bar").await.unwrap();
    let _img1 = db
        .post_update_image_add(0, "hey", post1.id, 1, 666, "jpg", 10, 10)
        .await
        .unwrap();

    // assert error
    {
        let result = db.file_image_search(SessionTokenKind::None).await;
        assert!(matches!(result, Err(DbFileImageSearchErr::Unauthorized(_))));

        let result = db.file_image_search(token).await;
        assert!(matches!(result, Err(DbFileImageSearchErr::Unauthorized(_))));
    }

    // assert sucess
    {
        let hey_role = user.roles[0];
        db.role_update_value(
            SessionTokenKind::Root,
            0,
            hey_role,
            vec![RoleValue::PermissionImageSearch],
        )
        .await
        .unwrap();

        let images = db.file_image_search(token).await.unwrap();
        assert_eq!(images.len(), 1);

        let images = db.file_image_search(SessionTokenKind::Root).await.unwrap();
        assert_eq!(images.len(), 1);
    }
}

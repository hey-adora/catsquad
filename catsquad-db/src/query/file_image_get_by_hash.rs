use crate::{Db, DbFileImage, DbUserGetBySessionAndRolesErr, DbUserGetBySessionAndRolesSimpleErr};
use catsquad_log::prelude::*;
use catsquad_shared::{RoleValue, SessionTokenKind};

#[derive(Debug, thiserror::Error)]
pub enum DbFileImageGetByHashErr {
    #[error("not found")]
    NotFound,

    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),

    #[error("unauthorized")]
    Unauthorized(String),
}

fn from_user_get_by_session_and_roles_err(
    value: DbUserGetBySessionAndRolesErr,
) -> DbFileImageGetByHashErr {
    match DbUserGetBySessionAndRolesSimpleErr::from(value) {
        DbUserGetBySessionAndRolesSimpleErr::Unauthorized(err) => {
            DbFileImageGetByHashErr::Unauthorized(err)
        }
        DbUserGetBySessionAndRolesSimpleErr::Db(err) => DbFileImageGetByHashErr::Db(err),
    }
}

impl Db {
    pub async fn file_image_get_by_hash(
        &self,
        auth_session_token: SessionTokenKind,
        img_hash: i64,
    ) -> Result<DbFileImage, DbFileImageGetByHashErr> {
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
                &[RoleValue::PermissionImageDirectAccess],
            )
            .await
            .map_err(from_user_get_by_session_and_roles_err)?;

        let query = "SELECT * FROM files_images WHERE image_hash = $1";

        let result = sqlx::query_as(query)
            .bind(img_hash)
            .fetch_one(&mut *tx)
            .await;

        debug!("query {query}\nresults {result:?}");

        let img = match result {
            Ok(v) => v,
            Err(sqlx::Error::RowNotFound) => {
                return Err(DbFileImageGetByHashErr::NotFound);
            }
            Err(err) => {
                error!("unexpected db error {err}");
                return Err(DbFileImageGetByHashErr::Db(err));
            }
        };

        tx.commit()
            .await
            .inspect_err(|err| error!("follow_add {err}"))?;

        Ok(img)
    }
}

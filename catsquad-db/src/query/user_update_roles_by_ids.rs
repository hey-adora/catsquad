use crate::{Db, DbUserGetBySessionAndRolesErr, DbUserGetBySessionAndRolesSimpleErr, XTimestamp};
use catsquad_log::prelude::*;
use catsquad_shared::{
    ROLE_VALUE_PERMISSION_ROLE_ADD, ROLE_VALUE_PERMISSION_ROLE_ORD,
    ROLE_VALUE_PERMISSION_ROLE_REMOVE, ROLE_VALUE_PERMISSION_ROLE_UPDATE_VALUE, RoleValue,
    SessionTokenKind,
};

#[derive(Debug, thiserror::Error)]
pub enum DbUserUpdateRolesByIdsErr {
    #[error("duplicate role ids in {roles_ids:?}")]
    DuplicateIds { roles_ids: Vec<i64> },

    #[error("not all role ids found in {roles_ids:?}")]
    RoleNotFound { roles_ids: Vec<i64> },

    #[error("user \"{username}\" not found")]
    UserNotFound { username: String },

    #[error("unauthorized")]
    Unauthorized(String),

    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),
}

fn from_user_get_by_session_and_roles_err(
    value: DbUserGetBySessionAndRolesErr,
) -> DbUserUpdateRolesByIdsErr {
    match DbUserGetBySessionAndRolesSimpleErr::from(value) {
        DbUserGetBySessionAndRolesSimpleErr::Unauthorized(err) => {
            DbUserUpdateRolesByIdsErr::Unauthorized(err)
        }
        DbUserGetBySessionAndRolesSimpleErr::Db(err) => DbUserUpdateRolesByIdsErr::Db(err),
    }
}

impl Db {
    pub async fn user_update_roles_by_ids(
        &self,
        auth_session_token: SessionTokenKind,
        time: u64,
        user_username: impl Into<String>,
        role_ids: Vec<i64>,
    ) -> Result<(), DbUserUpdateRolesByIdsErr> {
        let user_username = user_username.into();
        // let role_name = role_name.into();

        let mut tx = self
            .db
            .begin()
            .await
            .inspect_err(|err| error!("user_update_role_add {err}"))?;

        // check auth
        let _user = self
            .auth_required_tx(
                &mut *tx,
                auth_session_token,
                &[
                    RoleValue::PermissionRoleAdd,
                    RoleValue::PermissionRoleRemove,
                    RoleValue::PermissionRoleOrd,
                    RoleValue::PermissionRoleUpdateValue,
                ],
            )
            .await
            .map_err(from_user_get_by_session_and_roles_err)?;

        // checks duplicate roles
        {
            // TODO check if it maintais order correctly in other quaries
            // sorting the original changes the order

            let mut ids = role_ids.clone();

            let len_before = ids.len();
            ids.sort();
            ids.dedup();
            let len_after = ids.len();

            if len_after != len_before {
                return Err(DbUserUpdateRolesByIdsErr::DuplicateIds {
                    roles_ids: role_ids,
                });
            }
        }

        // check if roles exist
        {
            let query = "SELECT count(1)
                               FROM roles
                               WHERE
                                   role_id = ANY($1)
                              ";

            let result = sqlx::query_as(query)
                .bind(&role_ids)
                .fetch_one(&mut *tx)
                .await;

            debug!("query {query}\nresults {result:?}");

            let (roles_count,): (i64,) = match result {
                Ok(v) => v,
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbUserUpdateRolesByIdsErr::Db(err));
                }
            };

            if roles_count as usize != role_ids.len() {
                return Err(DbUserUpdateRolesByIdsErr::RoleNotFound {
                    roles_ids: role_ids,
                });
            }
        }

        // update user
        {
            let query = "UPDATE users
                               SET
                                user_roles = $3,
                                user_modified_at = $1
                               WHERE
                                   user_username = $2
                               ";

            let result = sqlx::query(query)
                .bind(XTimestamp(time as i64))
                .bind(&user_username)
                .bind(&role_ids)
                .execute(&mut *tx)
                .await;

            debug!("query {query}\nresults {result:?}");

            let result = match result {
                Ok(v) => v,
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbUserUpdateRolesByIdsErr::Db(err));
                }
            };

            let affected = result.rows_affected();
            match affected {
                0 => {
                    return Err(DbUserUpdateRolesByIdsErr::UserNotFound {
                        username: user_username,
                    });
                }
                1 => (),
                _ => panic!("query is wrong, should only modify 1 user"),
            }
        }

        tx.commit()
            .await
            .inspect_err(|err| error!("user_update_role_add {err}"))?;

        Ok(())
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_user_update_roles_by_ids() {
    use crate::{user_add_for_testing, user_add_with_roles};
    use catsquad_shared::{RoleValue, SessionTokenKind};

    init_log();

    let db = Db::test_db(0, "test_user_update_roles_by_ids").await;

    // TODO assert if it maintains roles order correctly

    // let user1 = user_add_with_roles(
    //     &db,
    //     0,
    //     10,
    //     10,
    //     "hey",
    //     "pss",
    //     "hey@heyadora.com",
    //     vec![] as Vec<RoleValue>,
    // );
    let _user1 = user_add_for_testing(&db, 0, "hey", "pss", "hey@heyadora.com", 10, 10).await;
    let _user2 = user_add_for_testing(&db, 0, "hey2", "pss", "hey2@heyadora.com", 10, 10).await;

    let add_role = async |role_name: &str| {
        db.role_add(
            0,
            SessionTokenKind::Root,
            role_name,
            vec!["foo".to_string()],
        )
        .await
        .unwrap()
    };

    let get_user = async |username: &str| {
        db.user_get_by_username(SessionTokenKind::None, username)
            .await
            .unwrap()
    };

    let role_one = add_role("one").await;
    let role_two = add_role("two").await;
    let role_three = add_role("three").await;

    // assert success
    {
        db.user_update_roles_by_ids(
            SessionTokenKind::Root,
            0,
            "hey",
            vec![role_one.id, role_two.id, role_three.id],
        )
        .await
        .unwrap();

        let user = get_user("hey").await;
        assert_eq!(user.roles, [role_one.id, role_two.id, role_three.id]);

        db.user_update_roles_by_ids(
            SessionTokenKind::Root,
            0,
            "hey",
            vec![role_one.id, role_three.id],
        )
        .await
        .unwrap();

        let user = get_user("hey").await;
        assert_eq!(user.roles, [role_one.id, role_three.id]);

        db.user_update_roles_by_ids(SessionTokenKind::Root, 0, "hey", vec![])
            .await
            .unwrap();

        let user = get_user("hey").await;
        assert_eq!(user.roles, [] as [i64; 0]);
    }

    // assert error
    {
        let result = db
            .user_update_roles_by_ids(
                SessionTokenKind::Root,
                0,
                "hey",
                vec![role_one.id, role_one.id],
            )
            .await;

        assert!(matches!(
            result,
            Err(DbUserUpdateRolesByIdsErr::DuplicateIds { .. })
        ));

        let result = db
            .user_update_roles_by_ids(SessionTokenKind::Root, 0, "hey", vec![role_one.id, 999])
            .await;

        assert!(matches!(
            result,
            Err(DbUserUpdateRolesByIdsErr::RoleNotFound { .. })
        ));

        let result = db
            .user_update_roles_by_ids(SessionTokenKind::Root, 0, "hey99", vec![role_one.id])
            .await;

        assert!(matches!(
            result,
            Err(DbUserUpdateRolesByIdsErr::UserNotFound { .. })
        ));
    }

    // assert error auth
    {
        let role_update = async |token: SessionTokenKind| {
            db.user_update_roles_by_ids(token, 0, "hey", vec![role_one.id, role_three.id])
                .await
        };

        let result = role_update(SessionTokenKind::None).await;
        assert!(matches!(
            result,
            Err(DbUserUpdateRolesByIdsErr::Unauthorized(_))
        ));

        let result = role_update(SessionTokenKind::None).await;
        assert!(matches!(
            result,
            Err(DbUserUpdateRolesByIdsErr::Unauthorized(_))
        ));

        let session = db.session_add(0, "hey@heyadora.com").await.unwrap();

        let result = role_update(SessionTokenKind::User(session.token)).await;
        assert!(matches!(
            result,
            Err(DbUserUpdateRolesByIdsErr::Unauthorized(_))
        ));

        // add some role
        {
            db.user_update_roles_by_ids(SessionTokenKind::Root, 0, "hey", vec![role_one.id])
                .await
                .unwrap();

            db.role_update_value(
                SessionTokenKind::Root,
                0,
                role_one.id,
                vec![RoleValue::PermissionRoleAdd],
            )
            .await
            .unwrap();
        }

        let result = role_update(SessionTokenKind::User(session.token)).await;
        assert!(matches!(
            result,
            Err(DbUserUpdateRolesByIdsErr::Unauthorized(_))
        ));

        // add correct roles
        {
            db.role_update_value(
                SessionTokenKind::Root,
                0,
                role_one.id,
                vec![
                    RoleValue::PermissionRoleAdd,
                    RoleValue::PermissionRoleOrd,
                    RoleValue::PermissionRoleRemove,
                    RoleValue::PermissionRoleUpdateValue,
                ],
            )
            .await
            .unwrap();
        }

        let result = role_update(SessionTokenKind::User(session.token)).await;
        trace!("{result:?}");
        assert!(matches!(result, Ok(_)));
    }
}

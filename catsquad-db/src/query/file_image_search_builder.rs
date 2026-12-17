use std::net::IpAddr;

use crate::{Db, DbUserGetBySessionAndRolesErr, DbUserGetBySessionAndRolesSimpleErr, join_str};
use catsquad_log::prelude::*;
use catsquad_shared::{FileImageState, Order, RoleValue, SessionTokenKind};
use sqlx::AssertSqlSafe;

#[derive(Debug, thiserror::Error)]
pub enum DbFileImageSearchBuilderErr {
    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),

    #[error("unauthorized")]
    Unauthorized(String),

    #[error("internal error")]
    InternalError,
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct DbFileImageSearch {
    #[sqlx(rename = "ips")]
    pub ips: Vec<IpAddr>,

    #[sqlx(rename = "usernames")]
    pub usernames: Vec<String>,

    #[sqlx(rename = "image_hash")]
    pub hash: i64,

    #[sqlx(rename = "image_state")]
    #[sqlx(try_from = "String")]
    pub state: FileImageState,
}

fn from_user_get_by_session_and_roles_err(
    value: DbUserGetBySessionAndRolesErr,
) -> DbFileImageSearchBuilderErr {
    match DbUserGetBySessionAndRolesSimpleErr::from(value) {
        DbUserGetBySessionAndRolesSimpleErr::Unauthorized(err) => {
            DbFileImageSearchBuilderErr::Unauthorized(err)
        }
        DbUserGetBySessionAndRolesSimpleErr::Db(err) => DbFileImageSearchBuilderErr::Db(err),
    }
}

pub enum DbImageSearchBuilder {
    Images(Vec<DbFileImageSearch>),
    Pagination(u32),
}

impl DbImageSearchBuilder {
    pub fn get_images(self) -> Option<Vec<DbFileImageSearch>> {
        match self {
            Self::Images(v) => Some(v),
            Self::Pagination(_) => None,
        }
    }

    pub fn get_pagination_total_rows(self) -> Option<u32> {
        match self {
            Self::Images(_) => None,
            Self::Pagination(v) => Some(v),
        }
    }
}

impl Db {
    pub async fn file_image_search_builder(
        &self,
        auth_session_token: SessionTokenKind,
        pagination: bool,
        offset: usize,
        limit: usize,
        state: Option<FileImageState>,
        order: Order,
        search_query: impl Into<String>,
    ) -> Result<DbImageSearchBuilder, DbFileImageSearchBuilderErr> {
        // let mut tx = self.db.begin().await?;
        let pool = &self.db;

        let search_query = search_query
            .into()
            .split_ascii_whitespace()
            .map(|v| v.to_string())
            .collect::<Vec<String>>();
        let state = state.map(|v| v.as_str()).unwrap_or("");

        let mut tx = pool
            .begin()
            .await
            .inspect_err(|err| error!("post_like_add {err}"))?;

        // check auth
        let _user = self
            .auth_required_tx(
                &mut *tx,
                auth_session_token,
                &[RoleValue::PermissionImageSearch],
            )
            .await
            .map_err(from_user_get_by_session_and_roles_err)?;

        // build query
        let (q_where, q_selection, q_group, q_order, q_offset, q_limit) = {
            let q_selection = {
                // TODO 'DISTINCT' is slow, https://stackoverflow.com/questions/11807386/group-by-and-count-in-postgresql
                if pagination {
                    String::from(
                        "
                        count(DISTINCT image_hash)
                        ",
                    )
                } else {
                    String::from(
                        "
                        ARRAY_AGG(user_ip) AS ips,
                        ARRAY_AGG(user_username) AS usernames,
                        image_hash,
                        image_state
                        ",
                    )
                }
            };

            let q_where = {
                let q_where_state = if state.is_empty() {
                    String::new()
                } else {
                    format!("image_state = $3")
                };

                let q_search_position = if search_query.is_empty() {
                    "".to_string()
                } else {
                    let mut q = String::new();
                    let word_count = search_query.len();
                    let mut word_iter = (1..=word_count).into_iter();
                    if let Some(_) = word_iter.next() {
                        q +=
                            "\nPOSITION((($4)[1]) IN (user_ip || user_username || image_hash)) > 0";
                    }

                    for word_index in word_iter {
                        q += &format!(
                            "\nAND POSITION((($4)[{word_index}]) IN (user_ip || user_username || image_hash)) > 0"
                        );
                    }

                    q
                };

                // let q_search_regex = if search_query.is_empty() {
                //     "".to_string()
                // } else {
                //     let mut q = String::from("(image_state || ' ' || image_hash) SIMILAR TO ");

                //     let word_count = search_query.len();
                //     let mut word_iter = (1..=word_count).into_iter();

                //     if let Some(_) = word_iter.next() {
                //         q += "'(?=.*' || ($4)[1] || ')' ";
                //     }

                //     for word_index in word_iter {
                //         q += &format!("|| '(?=.*' || $4[{word_index}] || ')'");
                //     }

                //     q += ")";

                //     q
                // };

                let filters = [q_where_state, q_search_position];
                let q_where = join_str(filters, " AND ", |v| v);
                let q_where = if !q_where.is_empty() {
                    format!("WHERE {q_where}")
                } else {
                    String::new()
                };

                q_where
            };

            // let q_group = "GROUP BY image_hash, image_state";
            let q_group = if pagination {
                ""
            } else {
                "GROUP BY image_hash, image_state"
            };

            let q_order = if pagination {
                String::new()
            } else {
                let order = match order {
                    Order::OneTwoThree => "ASC",
                    Order::ThreeTwoOne => "DESC",
                };
                format!("ORDER BY image_created_at {order}")
            };

            // pagination must return max possible count, so limit doesnt apply
            let q_offset = if offset == 0 || pagination {
                String::new()
            } else {
                format!("OFFSET $1")
            };

            // pagination always returns only 1 row, offset doesnt apply
            let q_limit = if limit == 0 || pagination {
                String::new()
            } else {
                format!("LIMIT $2")
            };

            (q_where, q_selection, q_group, q_order, q_offset, q_limit)
        };

        let query_str = format!(
            "SELECT
                 {q_selection}
                 FROM files_images
                 JOIN posts ON image_hash = ANY(post_images_hashes)
                 JOIN users ON post_user_id = user_id
                 {q_where}
                 {q_group}
                 {q_order}
                 {q_offset}
                 {q_limit}
                 "
        );
        let query = AssertSqlSafe(query_str.clone());

        if pagination {
            let result = sqlx::query_as(query)
                .bind(offset as i64)
                .bind(limit as i64)
                .bind(state)
                .bind(search_query)
                .fetch_one(&mut *tx)
                .await;

            debug!("query {query_str}\nresult {result:#?}");

            let (page_count,): (i64,) = match result {
                Ok(v) => v,
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbFileImageSearchBuilderErr::Db(err));
                }
            };

            return Ok(DbImageSearchBuilder::Pagination(page_count as u32));
        }

        // get images
        let images = {
            let result = sqlx::query_as(query)
                .bind(offset as i64)
                .bind(limit as i64)
                .bind(state)
                .bind(search_query)
                .fetch_all(&mut *tx)
                .await;

            debug!("query {query_str}\nresult {result:#?}");

            let images: Vec<DbFileImageSearch> = match result {
                Ok(v) => v,
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbFileImageSearchBuilderErr::Db(err));
                }
            };

            images
        };

        tx.commit()
            .await
            .inspect_err(|err| error!("post_like_add {err}"))?;
        // tx.commit().await?;

        Ok(DbImageSearchBuilder::Images(images))
        // Ok(img_used_count)
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_file_image_search() {
    use crate::user_add_with_roles;
    use catsquad_shared::PostState;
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

    let (user, token) = user_add_with_roles(
        &db,
        0,
        10,
        10,
        "hey2",
        "pss",
        "hey2@heyadora.com",
        vec![] as Vec<RoleValue>,
    )
    .await;

    let post1 = {
        let post1 = db.post_add(0, "hey", "title", "foo", "bar").await.unwrap();

        let _img1 = db
            .post_update_image_add(0, "hey", post1.id, 1, 666, "jpg", 10, 10)
            .await
            .unwrap();

        let _img2 = db
            .post_update_image_add(1, "hey", post1.id, 1, 667, "jpg", 10, 10)
            .await
            .unwrap();

        let _img3 = db
            .post_update_image_add(2, "hey", post1.id, 1, 668, "jpg", 10, 10)
            .await
            .unwrap();

        db.post_update_state(0, "hey", post1.id, PostState::Active)
            .await
            .unwrap();

        post1
    };

    let post2 = {
        let post2 = db
            .post_add(0, "hey", "title2", "foo2", "bar2")
            .await
            .unwrap();

        let _img1 = db
            .post_update_image_add(0, "hey", post2.id, 1, 666, "jpg", 10, 10)
            .await
            .unwrap();

        db.post_update_state(0, "hey", post2.id, PostState::Active)
            .await
            .unwrap();

        post2
    };

    db.file_image_update_state(SessionTokenKind::Root, 0, 666, FileImageState::Active)
        .await
        .unwrap();

    // assert error
    {
        let result = db
            .file_image_search_builder(
                SessionTokenKind::None,
                false,
                0,
                10,
                None,
                Order::ThreeTwoOne,
                "",
            )
            .await;
        assert!(matches!(
            result,
            Err(DbFileImageSearchBuilderErr::Unauthorized(_))
        ));

        let result = db
            .file_image_search_builder(token, false, 0, 10, None, Order::ThreeTwoOne, "")
            .await;
        assert!(matches!(
            result,
            Err(DbFileImageSearchBuilderErr::Unauthorized(_))
        ));
    }

    // assert sucess images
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

        let images = db
            .file_image_search_builder(token, false, 0, 10, None, Order::ThreeTwoOne, "")
            .await
            .unwrap()
            .get_images()
            .unwrap();
        assert_eq!(images.len(), 3);

        let images = db
            .file_image_search_builder(
                SessionTokenKind::Root,
                false,
                0,
                10,
                None,
                Order::ThreeTwoOne,
                "",
            )
            .await
            .unwrap()
            .get_images()
            .unwrap();
        assert_eq!(images.len(), 3);
    }

    // assert order
    {
        let images = db
            .file_image_search_builder(
                SessionTokenKind::Root,
                false,
                0,
                10,
                None,
                Order::ThreeTwoOne,
                "",
            )
            .await
            .unwrap()
            .get_images()
            .unwrap();
        assert_eq!(images[0].hash, 668);
        assert_eq!(images[2].hash, 666);

        let images = db
            .file_image_search_builder(
                SessionTokenKind::Root,
                false,
                0,
                10,
                None,
                Order::OneTwoThree,
                "",
            )
            .await
            .unwrap()
            .get_images()
            .unwrap();

        assert_eq!(images[0].hash, 666);
        assert_eq!(images[2].hash, 668);
    }

    // assert sucess total rows
    {
        let total_rows = db
            .file_image_search_builder(
                SessionTokenKind::Root,
                true,
                0,
                10,
                None,
                Order::ThreeTwoOne,
                "",
            )
            .await
            .unwrap()
            .get_pagination_total_rows()
            .unwrap();

        assert_eq!(total_rows, 3);

        let total_rows = db
            .file_image_search_builder(
                SessionTokenKind::Root,
                true,
                0,
                10,
                Some(FileImageState::Active),
                Order::ThreeTwoOne,
                "",
            )
            .await
            .unwrap()
            .get_pagination_total_rows()
            .unwrap();
        assert_eq!(total_rows, 1);
    }

    // assert offset/limit
    {
        let images = db
            .file_image_search_builder(
                SessionTokenKind::Root,
                false,
                1,
                1,
                None,
                Order::ThreeTwoOne,
                "",
            )
            .await
            .unwrap()
            .get_images()
            .unwrap();

        assert_eq!(images.len(), 1);
        assert_eq!(images[0].hash, 667);
    }

    // assert search_quary
    {
        let images = db
            .file_image_search_builder(
                SessionTokenKind::Root,
                false,
                0,
                10,
                None,
                Order::ThreeTwoOne,
                "668",
            )
            .await
            .unwrap()
            .get_images()
            .unwrap();

        assert_eq!(images[0].hash, 668);
    }
}

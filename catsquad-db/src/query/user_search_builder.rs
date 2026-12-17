use std::net::IpAddr;

use crate::{
    Db, DbUserGetBySessionAndRolesErr, DbUserGetBySessionAndRolesSimpleErr, XTimestamp, join_str,
};
use catsquad_log::prelude::*;
use catsquad_shared::{
    FileImageState, Order, RoleValue, SessionTokenKind, TimeRange, UserSearchFields,
};
use sqlx::AssertSqlSafe;

#[derive(Debug, thiserror::Error)]
pub enum DbUserSearchBuilderErr {
    #[error("DB error {0}")]
    Db(#[from] sqlx::Error),

    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[error("internal server error")]
    InternalServerErr,
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct DbUserSearch {
    #[sqlx(rename = "user_username")]
    pub username: String,
    #[sqlx(rename = "user_state")]
    pub state: String,
    #[sqlx(rename = "user_roles")]
    pub roles: Vec<i64>,
    #[sqlx(rename = "user_email")]
    pub email: String,
    #[sqlx(rename = "user_support")]
    pub support: String,
    #[sqlx(rename = "user_aboutme")]
    pub aboutme: String,
    #[sqlx(rename = "user_pfp_image_hash")]
    pub pfp_image_hash: i64,
    #[sqlx(rename = "user_pfp_image_state")]
    #[sqlx(try_from = "String")]
    pub pfp_image_state: FileImageState,
    #[sqlx(rename = "user_likes_count")]
    #[sqlx(try_from = "i64")]
    pub likes_count: u32, // likes that user receives
    #[sqlx(rename = "user_followers_count")]
    #[sqlx(try_from = "i64")]
    pub followers_count: u32,
    #[sqlx(rename = "user_following_count")]
    #[sqlx(try_from = "i64")]
    pub following_count: u32,
    #[sqlx(rename = "user_ip")]
    pub ip: IpAddr,
    #[sqlx(rename = "user_agent")]
    pub agent: String,
    #[sqlx(rename = "user_created_at")]
    #[sqlx(try_from = "XTimestamp")]
    pub created_at: u64,
}

pub enum DbUserSearchBuilder {
    Users(Vec<DbUserSearch>),
    PageCount(u32),
}

fn from_user_get_by_session_and_roles_err(
    value: DbUserGetBySessionAndRolesErr,
) -> DbUserSearchBuilderErr {
    match DbUserGetBySessionAndRolesSimpleErr::from(value) {
        DbUserGetBySessionAndRolesSimpleErr::Unauthorized(err) => {
            DbUserSearchBuilderErr::Unauthorized(err)
        }
        DbUserGetBySessionAndRolesSimpleErr::Db(err) => DbUserSearchBuilderErr::Db(err),
    }
}

impl Db {
    pub async fn user_search_builder(
        &self,
        auth_session_token: SessionTokenKind,
        pagination: bool,
        time_range_value: u64,
        limit: usize,
        offset: usize,
        time_range: TimeRange,
        order: Order,
        fields: UserSearchFields,
        search_query: impl Into<String>,
    ) -> Result<DbUserSearchBuilder, DbUserSearchBuilderErr> {
        // TODO implement search fields option
        // so user could select which fields to search

        let pool = &self.db;
        let search_query = search_query.into();

        let mut tx = pool
            .begin()
            .await
            .inspect_err(|err| error!("user_search {err}"))?;

        // check auth
        let _user = self
            .auth_required_tx(
                &mut *tx,
                auth_session_token,
                &[RoleValue::PermissionUserSearch],
            )
            .await
            .map_err(from_user_get_by_session_and_roles_err)?;

        let q_order = match order {
            Order::OneTwoThree => "ASC",
            Order::ThreeTwoOne => "DESC",
        };

        let q_order = if pagination {
            "".to_string()
        } else {
            format!("ORDER BY user_created_at {q_order}")
        };

        let q_time_after = match time_range {
            TimeRange::None => "",
            TimeRange::Less => "user_created_at < $1",
            TimeRange::LessOrEqual => "user_created_at <= $1",
            TimeRange::More => "user_created_at > $1",
            TimeRange::MoreOrEqual => "user_created_at >= $1",
        }
        .to_string();

        let q_like = if search_query.is_empty() {
            "".to_string()
        } else {
            "(user_ip || ' ' || user_username || ' ' || user_email || ' ' || user_agent) LIKE $4"
                .to_string()
        };

        let filters = [q_time_after, q_like];
        let q_where = join_str(filters, " AND ", |v| v);
        let q_where = if !q_where.is_empty() {
            format!("WHERE {q_where}")
        } else {
            String::new()
        };

        // pagination must return max possible count, so limit doesnt apply
        let q_limit = if limit == 0 || pagination {
            ""
        } else {
            "LIMIT $2"
        };

        // pagination always returns only 1 row, offset doesnt apply
        let q_offset = if offset == 0 || pagination {
            ""
        } else {
            "OFFSET $3"
        };

        let q_selection = if pagination {
            "count(1)"
        } else {
            "
             user_username,
             user_state,
             user_roles,
             user_email,
             user_support,
             user_aboutme,
             user_pfp_image_hash,
             coalesce(image_state, $5) as user_pfp_image_state,
             user_likes_count,
             user_followers_count,
             user_following_count,
             user_ip,
             user_agent,
             user_created_at
            "
        };

        let query_str = format!(
            "
             SELECT
                 {q_selection}
             FROM users 
             LEFT JOIN files_images
                ON user_pfp_image_hash = image_hash
             {q_where}
             {q_order}
             {q_limit}
             {q_offset}
            "
        );

        let query = AssertSqlSafe(query_str.clone());

        if pagination {
            let result = sqlx::query_as(query)
                .bind(XTimestamp(time_range_value as i64))
                .bind(limit as i64)
                .bind(offset as i64)
                .bind(search_query)
                .bind(FileImageState::default().as_str())
                .fetch_one(&mut *tx)
                .await;

            debug!("query {query_str}\nresult {result:#?}");

            let (page_count,): (i64,) = match result {
                Ok(v) => v,
                Err(err) => {
                    error!("unexpected db error {err}");
                    return Err(DbUserSearchBuilderErr::Db(err));
                }
            };

            tx.commit()
                .await
                .inspect_err(|err| error!("user_search {err}"))?;

            return Ok(DbUserSearchBuilder::PageCount(page_count as u32));
        }

        let result = sqlx::query_as(query)
            .bind(XTimestamp(time_range_value as i64))
            .bind(limit as i64)
            .bind(offset as i64)
            .bind(search_query)
            .bind(FileImageState::default().as_str())
            .fetch_all(&mut *tx)
            .await;

        debug!("query {query_str}\nresult {result:#?}");

        let users: Vec<DbUserSearch> = match result {
            Ok(v) => v,
            Err(err) => {
                error!("unexpected db error {err}");
                return Err(DbUserSearchBuilderErr::Db(err));
            }
        };

        tx.commit()
            .await
            .inspect_err(|err| error!("user_search {err}"))?;

        Ok(DbUserSearchBuilder::Users(users))
    }
}

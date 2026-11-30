use catsquad_client::{Client, Response, Sender};
use catsquad_log::prelude::*;
use catsquad_shared::{RoleRes, RoleValue};
use leptos::prelude::*;
use std::fmt::Debug;

#[derive(Debug, Clone)]
pub struct RolesState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
    pub err_general: RwSignal<String>,
    pub roles: RwSignal<Vec<Role>>,

    pub check_all: RwSignal<bool>,
    pub checked_roles: RwSignal<Vec<i64>>,

    pub client: StoredValue<Client<TSender>, LocalStorage>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Role {
    pub id: i64,
    pub name: String,
    pub values: Vec<RoleValue>,
}

impl TryFrom<RoleRes> for Role {
    type Error = anyhow::Error;

    fn try_from(value: RoleRes) -> Result<Self, Self::Error> {
        let values = value
            .values
            .into_iter()
            .map(RoleValue::try_from)
            .collect::<Result<Vec<RoleValue>, _>>()?;

        Ok(Role {
            id: value.id,
            name: value.name,
            values,
        })
    }
}

impl<TSender> Copy for RolesState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
}

impl<TSender> RolesState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
    pub fn new(client: Client<TSender>) -> Self {
        Self {
            err_general: RwSignal::new(String::new()),
            roles: RwSignal::new(Vec::new()),
            check_all: RwSignal::new(false),
            checked_roles: RwSignal::new(Vec::new()),
            client: StoredValue::new_local(client),
        }
    }
    pub fn clear_checked(&self) {
        self.checked_roles.update(|v| v.clear());
    }

    pub fn add_checked(&self, role_id: i64) {
        self.checked_roles.update(|v| v.push(role_id));
    }

    // TODO maybe test this
    pub fn remove_checked(&self, role_id: i64) {
        self.checked_roles.update(|v| {
            let Some(pos) = v.iter().position(|v| *v == role_id) else {
                return;
            };
            v.swap_remove(pos);
        });
    }

    pub fn get_checked_roles(&self) -> Vec<i64> {
        if self.check_all.get() {
            self.roles
                .with(|v| v.iter().map(|v| v.id).collect::<Vec<i64>>())
        } else {
            self.checked_roles.get()
        }
    }

    pub fn get_checked_roles_untrcked(&self) -> Vec<i64> {
        if self.check_all.get_untracked() {
            self.roles
                .with_untracked(|v| v.iter().map(|v| v.id).collect::<Vec<i64>>())
        } else {
            self.checked_roles.get_untracked()
        }
    }

    pub async fn init(&self) {
        let client = self.client.get_value();

        self.err_general.update(|v| v.clear());

        let result = client.role_get_all().send().await.into_json().await;
        let roles = match result {
            Ok(v) => v,
            Err(err) => {
                error!("{}", err);
                self.err_general.set(err.to_string());
                return;
            }
        };

        let roles = roles
            .into_iter()
            .map(Role::try_from)
            .collect::<Result<Vec<Role>, _>>();

        let roles = match roles {
            Ok(v) => v,
            Err(err) => {
                error!("{err}");
                self.err_general.set(err.to_string());
                return;
            }
        };

        self.roles.set(roles);
    }

    pub async fn add_role(&self, name: impl Into<String>, role_values: Vec<RoleValue>) {
        let name = name.into();
        let client = self.client.get_value();

        self.err_general.update(|v| v.clear());

        let result = client
            .role_add(name, role_values)
            .send()
            .await
            .into_json()
            .await;

        let role = match result {
            Ok(v) => v,
            Err(err) => {
                error!("{}", err);
                self.err_general.set(err.to_string());
                return;
            }
        };

        let role = match Role::try_from(role) {
            Ok(v) => v,
            Err(err) => {
                error!("{}", err);
                self.err_general.set(err.to_string());
                return;
            }
        };

        self.roles.update(|v| v.insert(0, role));
    }

    pub async fn remove_roles_checked(&self) {
        let client = self.client.get_value();
        let selected_roles = self.get_checked_roles_untrcked();

        self.err_general.update(|v| v.clear());

        for role_id in selected_roles {
            let result = client.role_remove(role_id).send().await.into_json().await;

            match result {
                Ok(_) => (),
                Err(err) => {
                    error!("{}", err);
                    self.err_general.set(err.to_string());
                    return;
                }
            };

            self.roles.update(|v| {
                let Some(pos) = v.iter().position(|v| v.id == role_id) else {
                    return;
                };
                v.remove(pos);
            });

            self.checked_roles.update(|v| {
                let Some(pos) = v.iter().position(|v| *v == role_id) else {
                    return;
                };
                v.remove(pos);
            });
        }
    }

    pub async fn update_role(&self, role_id: i64, role_values: Vec<RoleValue>) {
        let client = self.client.get_value();

        self.err_general.update(|v| v.clear());

        let result = client
            .role_update_value(role_id, role_values.clone())
            .send()
            .await
            .into_json()
            .await;

        match result {
            Ok(_) => (),
            Err(err) => {
                error!("{}", err);
                self.err_general.set(err.to_string());
                return;
            }
        };

        self.roles.update(|v| {
            let Some(role) = v.iter_mut().find(|v| v.id == role_id) else {
                return;
            };
            role.values = role_values;
        });
    }

    pub async fn add_role_value(&self, role_id: i64, role_value: RoleValue) {
        let Some(mut role) = self
            .roles
            .with_untracked(|v| v.iter().find(|v| v.id == role_id).cloned())
        else {
            self.err_general.set(format!("role {role_id} not found"));
            return;
        };

        role.values.push(role_value);

        self.update_role(role.id, role.values).await;
    }

    pub async fn remove_role_value(&self, role_id: i64, role_value: RoleValue) {
        let Some(mut role) = self
            .roles
            .with_untracked(|v| v.iter().find(|v| v.id == role_id).cloned())
        else {
            self.err_general.set(format!("role {role_id} not found"));
            return;
        };

        let Some(role_val_pos) = role.values.iter().position(|v| *v == role_value) else {
            self.err_general
                .set(format!("role {role_id} doesnt have value {role_value}"));
            return;
        };

        role.values.swap_remove(role_val_pos);

        self.update_role(role.id, role.values).await;
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_roles_state() {
    use catsquad_api::{TestServer, auth::create_auth_cookie_str};
    use catsquad_shared::uuid_to_str;
    use http::header;

    init_log();

    let _owner = crate::init_owner();
    let server = TestServer::new(0, "test_roles_state").await;

    let create_user = async |i: usize| {
        server.state.set_time(i as u64);
        let (user, session) = server
            .user_add_full(
                format!("prime{i}"),
                format!("prime{i}@heyadora.com"),
                "235j4t49ngerigrog#IOTNOnfo",
            )
            .await;

        (user, session)
    };

    let (_user0, token0) = create_user(0).await;
    server.admin("prime0").await;
    server
        .inject_header(header::COOKIE, create_auth_cookie_str(uuid_to_str(token0)))
        .await;

    let roles_state = RolesState::new(server.client.clone());
    roles_state.init().await;

    // success add
    {
        assert_eq!(roles_state.roles.get_untracked().len(), 1);
        assert_eq!(roles_state.roles.get_untracked()[0].name, "admin");
        assert!(roles_state.err_general.get_untracked().is_empty());

        roles_state.add_role("mod", vec![]).await;

        assert_eq!(roles_state.roles.get_untracked().len(), 2);
        assert_eq!(roles_state.roles.get_untracked()[0].name, "mod");
        assert_eq!(roles_state.roles.get_untracked()[1].name, "admin");
        assert!(roles_state.err_general.get_untracked().is_empty());

        roles_state
            .add_role("mod2", vec![RoleValue::PermissionRoleAdd])
            .await;

        assert_eq!(roles_state.roles.get_untracked().len(), 3);
        assert_eq!(roles_state.roles.get_untracked()[0].name, "mod2");
        assert_eq!(roles_state.roles.get_untracked()[0].values.len(), 1);
        assert_eq!(
            roles_state.roles.get_untracked()[0].values[0],
            RoleValue::PermissionRoleAdd
        );
        assert_eq!(roles_state.roles.get_untracked()[1].name, "mod");
        assert_eq!(roles_state.roles.get_untracked()[2].name, "admin");
        assert!(roles_state.err_general.get_untracked().is_empty());
    }

    // success update
    {
        let role_mod_id = roles_state.roles.get_untracked()[1].id;

        roles_state
            .update_role(role_mod_id, vec![RoleValue::PermissionUserSearch])
            .await;

        assert_eq!(roles_state.roles.get_untracked().len(), 3);

        assert_eq!(roles_state.roles.get_untracked()[0].name, "mod2");
        assert_eq!(roles_state.roles.get_untracked()[0].values.len(), 1);
        assert_eq!(
            roles_state.roles.get_untracked()[0].values[0],
            RoleValue::PermissionRoleAdd
        );

        assert_eq!(roles_state.roles.get_untracked()[1].name, "mod");
        assert_eq!(roles_state.roles.get_untracked()[1].values.len(), 1);
        assert_eq!(
            roles_state.roles.get_untracked()[1].values[0],
            RoleValue::PermissionUserSearch
        );

        assert_eq!(roles_state.roles.get_untracked()[2].name, "admin");

        assert!(roles_state.err_general.get_untracked().is_empty());
    }

    // success remove
    {
        let role_mod_id = roles_state.roles.get_untracked()[1].id;
        roles_state.add_checked(role_mod_id);

        let selected_roles = roles_state.checked_roles.get_untracked();
        assert_eq!(selected_roles.len(), 1);

        roles_state.remove_roles_checked().await;

        let selected_roles = roles_state.checked_roles.get_untracked();
        assert_eq!(selected_roles.len(), 0); // TODO check of other tables remove deleted items correctly

        assert_eq!(roles_state.roles.get_untracked().len(), 2);
        assert_eq!(roles_state.roles.get_untracked()[0].name, "mod2");
        assert_eq!(roles_state.roles.get_untracked()[1].name, "admin");
    }

    // assert check_all
    {
        roles_state.clear_checked();
        let roles = roles_state.get_checked_roles_untrcked();
        assert_eq!(roles.len(), 0);

        roles_state.check_all.set(true);
        let roles = roles_state.get_checked_roles_untrcked();
        assert_eq!(roles.len(), 2);

        roles_state.check_all.set(false);
        let roles = roles_state.get_checked_roles_untrcked();
        assert_eq!(roles.len(), 0);
    }

    // assert success add_role_value
    {
        let role_mod2_id = roles_state.roles.get_untracked()[0].id;

        roles_state
            .add_role_value(role_mod2_id, RoleValue::PermissionRoleRemove)
            .await;

        assert_eq!(roles_state.roles.get_untracked()[0].name, "mod2");
        assert_eq!(
            roles_state.roles.get_untracked()[0].values,
            vec![
                RoleValue::PermissionRoleAdd,
                RoleValue::PermissionRoleRemove
            ]
        );

        assert_eq!(roles_state.roles.get_untracked()[1].name, "admin");
    }

    // assert success remove_role_value
    {
        let role_mod2_id = roles_state.roles.get_untracked()[0].id;

        roles_state
            .remove_role_value(role_mod2_id, RoleValue::PermissionRoleRemove)
            .await;

        assert_eq!(roles_state.roles.get_untracked()[0].name, "mod2");
        assert_eq!(
            roles_state.roles.get_untracked()[0].values,
            vec![RoleValue::PermissionRoleAdd,]
        );
        assert_eq!(roles_state.roles.get_untracked()[1].name, "admin");
    }
}

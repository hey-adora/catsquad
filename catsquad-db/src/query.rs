// TODO CHECK IF UPDATE EMAIL AND USERNAME CASCADE
// TODO ADD AUTH ERROR ON COMMENTS WHEN POST IS DRAFT/HIDDEN
pub mod comment_add; // targets self
pub mod comment_get_all; // targets none
pub mod comment_get_by_id; // targets none
pub mod comment_remove;
pub mod comment_search; // auth_v2
pub mod comment_update_text;
pub mod confirm_token_add; // maybe rename to confirm_token
pub mod confirm_token_get_all;
pub mod confirm_token_update_confirm_tx;
pub mod email_change_add;
pub mod email_change_get_all;
pub mod email_change_get_by_id;
pub mod email_change_update_cancel;
pub mod email_change_update_current_confirm;
pub mod email_change_update_finish;
pub mod email_change_update_new_add;
pub mod email_change_update_new_confirm;
pub mod email_sent_add;
pub mod email_sent_get_all;
pub mod file_image_add;
pub mod file_image_add_tx;
pub mod file_image_get_all;
pub mod file_image_get_by_hash;
pub mod file_image_get_by_state;
pub mod file_image_remove;
pub mod file_image_remove_tx;
pub mod file_image_search_builder;
pub mod file_image_search_images;
pub mod file_image_search_pagination;
pub mod file_image_update_state;
pub mod follow_add;
pub mod follow_get_all;
pub mod follow_remove;
pub mod invite_add;
pub mod invite_get_all;
pub mod invite_get_by_id;
pub mod migration_add;
pub mod migration_get_latest;
pub mod post_add;
pub mod post_get_all;
pub mod post_get_by_id;
pub mod post_image_get_by_hash;
pub mod post_like_add;
pub mod post_like_exists_by_post;
pub mod post_like_get_all;
pub mod post_like_remove;
pub mod post_remove;
pub mod post_search; // auth_v2
pub mod post_update_builder_text;
pub mod post_update_description;
pub mod post_update_file_add;
pub mod post_update_file_remove;
pub mod post_update_order;
pub mod post_update_state;
pub mod post_update_tags;
pub mod post_update_title;
pub mod role_add; // auth_v2
pub mod role_get_all;
pub mod role_get_by_role_tx;
pub mod role_remove; // auth_v2
pub mod role_update_value;
pub mod session_add;
pub mod session_get_all;
pub mod session_get_by_id;
pub mod session_remove;
pub mod user_add;
pub mod user_get_all;
pub mod user_get_builder;
pub mod user_get_by_email;
pub mod user_get_by_session;
pub mod user_get_by_session_and_roles;
pub mod user_get_by_username;
pub mod user_get_password;
pub mod user_remove_by_token;
pub mod user_remove_by_usernames;
pub mod user_remove_tx;
pub mod user_search_builder;
pub mod user_search_pagination;
pub mod user_search_users;
pub mod user_update_aboutme;
pub mod user_update_password_by_email;
pub mod user_update_password_by_token;
pub mod user_update_password_by_username;
pub mod user_update_pfp;
pub mod user_update_role_add;
pub mod user_update_role_remove;
pub mod user_update_roles_by_ids;
pub mod user_update_state; // auth_v2
pub mod user_update_storage;
pub mod user_update_support;
pub mod user_update_username; // TODO cascade update, update foreign keys

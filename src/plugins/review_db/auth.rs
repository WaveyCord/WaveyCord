//! Who is signed in to ReviewDB, for each account of Discord's that was.
use super::entities::CurrentUser;
use crate::storage;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io};

const PLUGIN: &str = "review-db";
/// Kept apart from the settings, as it holds what signs in.
const FILE: &str = "auth.json";

/// What ReviewDB gave one account: what tells it who asks, and who that is to it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Auth {
    pub token: Option<String>,
    pub user: Option<CurrentUser>,
}

/// Every account's, by its id.
pub(super) type Accounts = BTreeMap<String, Auth>;

/// Puts what is new of `new` into the account's, and leaves the rest as it is.
pub(super) fn merged(accounts: &mut Accounts, account: u64, new: Auth) {
    let auth = accounts.entry(account.to_string()).or_default();
    if new.token.is_some() {
        auth.token = new.token;
    }
    if new.user.is_some() {
        auth.user = new.user;
    }
}

fn accounts() -> Accounts {
    let kept = storage::read(PLUGIN, FILE).ok();
    kept.and_then(|kept| serde_json::from_str(&kept).ok())
        .unwrap_or_default()
}

/// What is kept for `account`.
pub(super) fn of(account: u64) -> Auth {
    accounts().remove(&account.to_string()).unwrap_or_default()
}

/// Keeps what is new of `new` for `account`.
pub(super) fn update(account: u64, new: Auth) -> io::Result<()> {
    let mut accounts = accounts();
    merged(&mut accounts, account, new);
    let text = serde_json::to_string_pretty(&accounts).map_err(io::Error::other)?;
    storage::save(PLUGIN, FILE, &text)
}

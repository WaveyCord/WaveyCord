//! What ReviewDB tells of users and reviews, as its JSON has it.
use serde::{Deserialize, Serialize};

/// The `type` of a user who may delete any review.
pub(super) const ADMIN: i64 = 1;
/// The `type` of a review that ReviewDB wrote itself.
pub(super) const SYSTEM: i64 = 3;
/// The `type` of a notification that tells of a ban.
pub(super) const BAN: i64 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Badge {
    pub name: String,
    pub description: String,
    pub icon: String,
    #[serde(rename = "redirectURL")]
    pub redirect_url: Option<String>,
    #[serde(rename = "type")]
    pub kind: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct BanInfo {
    pub id: String,
    #[serde(rename = "discordID")]
    pub discord_id: String,
    #[serde(rename = "reviewID")]
    pub review_id: u64,
    pub review_content: String,
    pub ban_end_date: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Notification {
    pub id: u64,
    pub title: String,
    pub content: String,
    #[serde(rename = "type")]
    pub kind: i64,
}

/// A user as the list of those one has blocked has them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct User {
    #[serde(rename = "ID")]
    pub id: i64,
    #[serde(rename = "discordID")]
    pub discord_id: String,
    pub username: String,
    #[serde(rename = "type")]
    pub kind: i64,
    pub profile_photo: String,
    pub badges: Vec<Badge>,
}

/// The user who is signed in to ReviewDB.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct CurrentUser {
    #[serde(rename = "ID")]
    pub id: i64,
    #[serde(rename = "discordID")]
    pub discord_id: String,
    pub username: String,
    #[serde(rename = "type")]
    pub kind: i64,
    pub profile_photo: String,
    pub badges: Vec<Badge>,
    pub warning_count: i64,
    pub client_mod: String,
    pub ban_info: Option<BanInfo>,
    pub notification: Option<Notification>,
    #[serde(rename = "lastReviewID")]
    pub last_review_id: u64,
    pub blocked_users: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Author {
    pub id: i64,
    #[serde(rename = "discordID")]
    pub discord_id: String,
    pub username: String,
    pub profile_photo: String,
    pub badges: Vec<Badge>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Review {
    pub comment: String,
    pub id: u64,
    pub score: Option<i64>,
    pub star: i64,
    pub sender: Author,
    /// In seconds.
    pub timestamp: i64,
    #[serde(rename = "type")]
    pub kind: Option<i64>,
    /// How the signed-in user voted on it, if they did.
    pub user_vote: Option<bool>,
}

/// One page of the reviews of a user or server.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Reviews {
    pub message: String,
    pub reviews: Vec<Review>,
    pub updated: bool,
    pub has_next_page: bool,
    pub review_count: u64,
    pub has_opted_out: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Vote {
    #[serde(rename = "reviewID")]
    pub review_id: u64,
    pub is_upvote: bool,
}

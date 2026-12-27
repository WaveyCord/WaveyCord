//! What is asked of ReviewDB, and how its answers are read.
use super::{
    entities::{Author, Review, Reviews, SYSTEM, Vote},
    wording,
};
use crate::web;
use serde_json::{Value, json};

pub(super) const API: &str = "https://manti.vendicated.dev/api/reviewdb";
/// How many reviews a page has.
pub(super) const PER_PAGE: u64 = 50;
/// The flag that leaves out the review that warns to be respectful.
const NO_WARNING: u64 = 0b10;
/// The account that the reviews ReviewDB writes itself are shown to be of.
const OWN_ID: &str = "1134864775000629298";
const OWN_PHOTO: &str = "https://cdn.discordapp.com/avatars/1134864775000629298/3f87ad315b32ee464d84f1270c8d1b37.png?size=256&format=webp&quality=lossless";

/// One request.
#[derive(Debug, PartialEq)]
pub(super) struct Call {
    pub method: &'static str,
    /// Below [`API`], with what is asked after a question mark.
    pub path: String,
    pub body: Option<Value>,
    /// Whether it tells who asks.
    pub signed: bool,
}

impl Call {
    fn signed(method: &'static str, path: String, body: Option<Value>) -> Self {
        Self {
            method,
            path,
            body,
            signed: true,
        }
    }
}

/// A page of the reviews of the user or server `id`, from the review of number `offset`
/// on. Anyone may ask for it.
pub(super) fn reviews(id: &str, offset: u64, limit: Option<u64>, warning: bool) -> Call {
    let flags = if warning { 0 } else { NO_WARNING };
    let asked = [
        ("flags", Some(flags)),
        ("offset", Some(offset)),
        ("limit", limit),
    ];
    // Nothing is asked for that is none.
    let asked = asked.iter().filter_map(|&(name, value)| {
        Some(format!("{name}={}", value.filter(|&value| value != 0)?))
    });
    Call {
        method: "GET",
        path: format!(
            "/users/{id}/reviews?{}",
            asked.collect::<Vec<_>>().join("&")
        ),
        body: None,
        signed: false,
    }
}

/// How the one who asks voted on the reviews of `id`.
pub(super) fn votes(id: &str) -> Call {
    Call::signed("GET", format!("/users/{id}/reviews/votes"), None)
}

/// Writes a review of `user`, or changes the one there is.
pub(super) fn add(user: &str, comment: &str) -> Call {
    let review = json!({ "userid": user, "comment": comment });
    Call::signed("PUT", format!("/users/{user}/reviews"), Some(review))
}

/// ReviewDB takes the review's number where its address otherwise has a user's.
pub(super) fn delete(review: u64) -> Call {
    let body = json!({ "reviewid": review });
    Call::signed("DELETE", format!("/users/{review}/reviews"), Some(body))
}

pub(super) fn report(review: u64) -> Call {
    Call::signed(
        "PUT",
        "/reports".into(),
        Some(json!({ "reviewid": review })),
    )
}

pub(super) fn vote(review: u64, up: bool) -> Call {
    let body = json!({ "isUpvote": up });
    Call::signed("POST", format!("/reviews/{review}/vote"), Some(body))
}

pub(super) fn unvote(review: u64) -> Call {
    Call::signed("DELETE", format!("/reviews/{review}/vote"), None)
}

/// Keeps `user` from reviewing the one who asks, or lets them again.
pub(super) fn block(user: &str, blocked: bool) -> Call {
    let action = if blocked { "block" } else { "unblock" };
    let body = json!({ "action": action, "discordId": user });
    Call::signed("PATCH", "/blocks".into(), Some(body))
}

pub(super) fn blocks() -> Call {
    Call::signed("GET", "/blocks".into(), None)
}

/// The one who asks, as ReviewDB knows them.
pub(super) fn me() -> Call {
    Call::signed("POST", "/users".into(), None)
}

pub(super) fn read(notification: u64) -> Call {
    Call::signed("PATCH", format!("/notifications?id={notification}"), None)
}

/// What ReviewDB answers `call` with, or what to tell the user instead.
pub(super) fn ask(call: &Call, token: Option<&str>) -> Result<Value, String> {
    let mut headers = vec![("accept", "application/json")];
    if call.signed {
        headers.push(("authorization", token.unwrap_or_default()));
    }
    let url = format!("{API}{}", call.path);
    let answer = web::send(call.method, &url, &headers, call.body.as_ref());
    told(answer.map(|answer| (answer.status, answer.body)))
}

/// Reads an answer by its status and body. One that is not JSON holds nothing.
pub(super) fn told(answer: Result<(u16, String), String>) -> Result<Value, String> {
    let Ok((status, body)) = answer else {
        return Err(wording::NO_CONNECTION.into());
    };
    let data = serde_json::from_str::<Value>(&body).unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        return Ok(data);
    }
    let message = data.get("message").and_then(Value::as_str);
    Err(message.map_or_else(
        || format!("ReviewDB: Request failed with status {status}"),
        str::to_owned,
    ))
}

/// The page that ReviewDB answered with, or one that tells in a review of its own why
/// there is none.
pub(super) fn page(status: u16, body: &str) -> Reviews {
    let read = (200..300)
        .contains(&status)
        .then(|| serde_json::from_str::<Reviews>(body).ok());
    read.flatten().unwrap_or_else(|| {
        refused(if status == 429 {
            wording::TOO_FAST
        } else {
            wording::NO_REVIEWS
        })
    })
}

fn refused(message: &str) -> Reviews {
    let sender = Author {
        username: "ReviewDB".into(),
        profile_photo: OWN_PHOTO.into(),
        discord_id: OWN_ID.into(),
        ..Author::default()
    };
    let review = Review {
        comment: message.into(),
        kind: Some(SYSTEM),
        sender,
        ..Review::default()
    };
    Reviews {
        message: message.into(),
        reviews: vec![review],
        ..Reviews::default()
    }
}

/// Notes on each review how the signed-in user voted on it.
pub(super) fn with_votes(page: &mut Reviews, votes: &[Vote]) {
    for review in &mut page.reviews {
        let vote = votes.iter().rfind(|vote| vote.review_id == review.id);
        review.user_vote = vote.map(|vote| vote.is_upvote);
    }
}

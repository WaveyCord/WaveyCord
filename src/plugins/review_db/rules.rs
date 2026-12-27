//! What may be done with a review, and what is shown of a page of them.
use super::{
    entities::{ADMIN, CurrentUser, Review, Reviews, SYSTEM},
    service::PER_PAGE,
    wording,
};

/// How long a review may be before it is cut, in the units JavaScript counts text by.
const LONGEST: usize = 200;
/// How many pictures the card in a profile has at most.
const PICTURES: usize = 4;

/// Whether `me` may delete `review`, which is on the profile of `profile`.
pub(super) fn can_delete(
    profile: &str,
    review: &Review,
    me: &str,
    user: Option<&CurrentUser>,
) -> bool {
    me == profile || review.sender.discord_id == me || user.is_some_and(|user| user.kind == ADMIN)
}

/// Whether `me` may keep the one who wrote `review` from writing more on their profile.
pub(super) fn can_block(profile: &str, review: &Review, me: &str) -> bool {
    profile == me && review.sender.discord_id != me
}

pub(super) fn can_report(review: &Review, me: &str) -> bool {
    review.sender.discord_id != me
}

/// Where the page of this number starts, the first being 1.
pub(super) fn offset(page: u64) -> u64 {
    page.saturating_sub(1) * PER_PAGE
}

/// The reviews of a page in the order they are shown: those of ReviewDB itself first.
/// Those by people whom `blocked` tells of are left out.
pub(super) fn ordered(reviews: Vec<Review>, blocked: impl Fn(&str) -> bool) -> Vec<Review> {
    let kept = reviews
        .into_iter()
        .filter(|review| !blocked(&review.sender.discord_id));
    let (system, others): (Vec<_>, Vec<_>) = kept.partition(|review| review.kind == Some(SYSTEM));
    system.into_iter().chain(others).collect()
}

/// Whether the list has `review`: one's own is above the field to write in instead.
pub(super) fn listed(review: &Review, me: &str, hide_own: bool) -> bool {
    review.sender.discord_id != me || !hide_own
}

/// What a review shows before "Read more" is pressed, if it is too long to show whole.
pub(super) fn shortened(comment: &str) -> Option<String> {
    let units = comment.encode_utf16().collect::<Vec<_>>();
    (units.len() > LONGEST).then(|| format!("{}...", String::from_utf16_lossy(&units[..LONGEST])))
}

/// What comes of a press on a vote button.
#[derive(Debug, PartialEq)]
pub(super) struct Voted {
    /// How the user has voted then.
    pub vote: Option<bool>,
    /// By how much the score changes.
    pub change: i64,
}

/// A press on the button for `up` or down, having voted `before`. The same again takes
/// the vote back.
pub(super) fn voted(before: Option<bool>, up: bool) -> Voted {
    if before == Some(up) {
        return Voted {
            vote: None,
            change: if up { -1 } else { 1 },
        };
    }
    let step = if before.is_none() { 1 } else { 2 };
    Voted {
        vote: Some(up),
        change: if up { step } else { -step },
    }
}

/// What the card in a profile shows.
#[derive(Debug, PartialEq)]
pub(super) enum Card<'a> {
    /// Who wrote the first reviews, and over the last picture how many more there are.
    Pictures(Vec<&'a Review>, Option<String>),
    Text(&'static str),
}

/// The card for a page of reviews, or for none while it is asked for.
pub(super) fn card(page: Option<&Reviews>) -> Card<'_> {
    let Some(page) = page.filter(|page| page.review_count != 0) else {
        let opted_out = page.is_some_and(|page| page.has_opted_out);
        return Card::Text(if opted_out {
            wording::OPTED_OUT
        } else {
            wording::NONE_YET
        });
    };
    let written = page.reviews.iter().filter(|review| review.id != 0);
    let pictures = written.take(PICTURES).collect::<Vec<_>>();
    let more = pictures.len() == PICTURES && page.review_count > PICTURES as u64;
    let count = more.then(|| format!("+{}", page.review_count - (PICTURES as u64 - 1)));
    Card::Pictures(pictures, count)
}

/// What to remember as the newest review once there are new ones to tell of, having
/// remembered `last`.
pub(super) fn news(last: Option<u64>, newest: u64) -> Option<u64> {
    last.filter(|&last| last != 0 && last < newest)
        .map(|_| newest)
}

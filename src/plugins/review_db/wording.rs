//! What the plugin says.

pub(super) const NO_CONNECTION: &str = "Network error: Failed to connect to ReviewDB.";
pub(super) const TOO_FAST: &str =
    "You are sending requests too fast. Wait a few seconds and try again.";
pub(super) const NO_REVIEWS: &str =
    "An Error occured while fetching reviews. Please try again later.";
pub(super) const NEW_REVIEWS: &str = "You have new reviews on your profile!";
pub(super) const AUTHORIZE_TO_REVIEW: &str = "Please authorize to add a review.";
pub(super) const AUTHORIZE_TO_VOTE: &str = "Please authorize to vote on reviews.";
pub(super) const NOT_LOGGED_IN: &str = "You must be logged in to perform this action!";
pub(super) const OWN_REVIEW: &str = "You cannot vote on your own review.";
pub(super) const OPTED_OUT: &str = "User opted out";
pub(super) const NONE_YET: &str = "No reviews yet";

/// What the window with the reviews of `name` is called, with how many there are.
pub(super) fn title(name: &str, count: u64) -> String {
    let counted = match count {
        0 => String::new(),
        count => format!(" ({count} Reviews)"),
    };
    format!("{name}'s Reviews{counted}")
}

/// What the field for a review of `name` says while it is empty.
pub(super) fn placeholder(name: &str, signed_in: bool, reviewed: bool) -> String {
    match (signed_in, reviewed) {
        (false, _) => "You need to authorize to review users!".into(),
        (true, true) => format!("Update review for @{name}"),
        (true, false) => format!("Review @{name}"),
    }
}

/// What is said where a user, or else a server, has no reviews.
pub(super) fn nobody(user: bool) -> String {
    let what = if user { "user" } else { "server" };
    format!("Looks like nobody reviewed this {what} yet. You could be the first!")
}

/// What is said once someone was blocked, or let again.
pub(super) fn blocked(blocked: bool) -> String {
    let action = if blocked { "block" } else { "unblock" };
    format!("Successfully {action}ed user")
}

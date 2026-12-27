use super::{
    auth::{Accounts, Auth, merged},
    entities::{ADMIN, CurrentUser, Review, Reviews, SYSTEM, Vote},
    rules::{self, Card, Voted},
    service::{self, Call},
    settings::Settings,
    wording,
};
use serde_json::{Value, json};

fn review(id: u64, author: &str) -> Review {
    let mut review = Review {
        id,
        ..Review::default()
    };
    review.sender.discord_id = author.into();
    review
}

fn page(count: u64, reviews: Vec<Review>) -> Reviews {
    Reviews {
        review_count: count,
        reviews,
        ..Reviews::default()
    }
}

#[test]
fn asks_for_a_page_only_what_is_not_none() {
    let path = |offset, limit, warning| service::reviews("7", offset, limit, warning).path;
    assert_eq!(path(0, None, true), "/users/7/reviews?");
    assert_eq!(path(0, Some(4), true), "/users/7/reviews?limit=4");
    assert_eq!(
        path(50, Some(50), false),
        "/users/7/reviews?flags=2&offset=50&limit=50"
    );
    // Anyone may read reviews, so it does not tell who asks.
    assert!(!service::reviews("7", 0, None, true).signed);
    assert_eq!((rules::offset(1), rules::offset(3)), (0, 100));
}

#[test]
fn asks_as_the_service_expects() {
    let call = |method, path: &str, body: Option<Value>| Call {
        method,
        path: path.into(),
        body,
        signed: true,
    };
    let review = json!({ "userid": "7", "comment": "kind" });
    assert_eq!(
        service::add("7", "kind"),
        call("PUT", "/users/7/reviews", Some(review))
    );
    let deleted = json!({ "reviewid": 12 });
    assert_eq!(
        service::delete(12),
        call("DELETE", "/users/12/reviews", Some(deleted))
    );
    let reported = json!({ "reviewid": 12 });
    assert_eq!(service::report(12), call("PUT", "/reports", Some(reported)));
    let up = json!({ "isUpvote": true });
    assert_eq!(
        service::vote(12, true),
        call("POST", "/reviews/12/vote", Some(up))
    );
    assert_eq!(
        service::unvote(12),
        call("DELETE", "/reviews/12/vote", None)
    );
    let block = json!({ "action": "block", "discordId": "7" });
    assert_eq!(
        service::block("7", true),
        call("PATCH", "/blocks", Some(block))
    );
    let unblock = json!({ "action": "unblock", "discordId": "7" });
    assert_eq!(
        service::block("7", false),
        call("PATCH", "/blocks", Some(unblock))
    );
    assert_eq!(service::blocks(), call("GET", "/blocks", None));
    assert_eq!(
        service::votes("7"),
        call("GET", "/users/7/reviews/votes", None)
    );
    assert_eq!(service::me(), call("POST", "/users", None));
    assert_eq!(service::read(3), call("PATCH", "/notifications?id=3", None));
}

#[test]
fn an_answer_is_what_it_holds_or_what_to_tell() {
    let told = |status, body: &str| service::told(Ok((status, body.to_owned())));
    assert_eq!(
        told(200, r#"{"message":"Added"}"#),
        Ok(json!({ "message": "Added" }))
    );
    assert_eq!(told(204, ""), Ok(Value::Null));
    assert_eq!(
        told(403, r#"{"message":"You are banned"}"#),
        Err("You are banned".into())
    );
    assert_eq!(
        told(500, "<html>"),
        Err("ReviewDB: Request failed with status 500".into())
    );
    assert_eq!(
        service::told(Err("no route".into())),
        Err(wording::NO_CONNECTION.into())
    );
}

#[test]
fn reads_a_page_as_the_service_writes_it() {
    let body = json!({
        "message": "", "updated": false, "hasNextPage": true, "reviewCount": 51,
        "hasOptedOut": false,
        "reviews": [{
            "id": 9, "comment": "kind", "star": 0, "score": 3, "timestamp": 1_700_000_000, "type": 0,
            "sender": {
                "id": 2, "discordID": "22", "username": "ann", "profilePhoto": "https://a/b.png",
                "badges": [{ "name": "Dev", "description": "d", "icon": "i", "redirectURL": "https://x", "type": 1 }]
            }
        }]
    });
    let read = service::page(200, &body.to_string());
    assert!(read.has_next_page && read.review_count == 51);
    let first = &read.reviews[0];
    assert_eq!((first.id, first.score, first.kind), (9, Some(3), Some(0)));
    assert_eq!(first.sender.discord_id, "22");
    assert_eq!(
        first.sender.badges[0].redirect_url.as_deref(),
        Some("https://x")
    );
}

#[test]
fn a_page_that_was_refused_says_so_in_a_review() {
    for (status, said) in [(429, wording::TOO_FAST), (500, wording::NO_REVIEWS)] {
        let read = service::page(status, "");
        assert_eq!(read.message, said);
        let only = &read.reviews[0];
        assert_eq!(
            (only.id, only.kind, only.comment.as_str()),
            (0, Some(SYSTEM), said)
        );
        assert_eq!(only.sender.username, "ReviewDB");
    }
    // One that cannot be read is none either.
    assert_eq!(service::page(200, "{").message, wording::NO_REVIEWS);
}

#[test]
fn notes_how_the_user_voted() {
    let mut read = page(2, vec![review(1, "a"), review(2, "b")]);
    let votes = [
        Vote {
            review_id: 2,
            is_upvote: false,
        },
        Vote {
            review_id: 2,
            is_upvote: true,
        },
    ];
    service::with_votes(&mut read, &votes);
    assert_eq!(read.reviews[0].user_vote, None);
    assert_eq!(read.reviews[1].user_vote, Some(true));
}

#[test]
fn reads_the_signed_in_user() {
    let body = json!({
        "ID": 5, "discordID": "55", "username": "me", "type": 1, "profilePhoto": "p",
        "badges": [], "warningCount": 2, "clientMod": "vencord", "banInfo": null,
        "notification": { "id": 4, "title": "Banned", "content": "why", "type": 1 },
        "lastReviewID": 77, "blockedUsers": ["9"]
    });
    let user = serde_json::from_value::<CurrentUser>(body).unwrap();
    assert_eq!(
        (user.kind, user.last_review_id, user.warning_count),
        (ADMIN, 77, 2)
    );
    assert_eq!(user.notification.unwrap().title, "Banned");
    assert_eq!(user.blocked_users, Some(vec!["9".to_owned()]));
}

#[test]
fn who_may_do_what_with_a_review() {
    let theirs = review(1, "writer");
    let admin = CurrentUser {
        kind: ADMIN,
        ..CurrentUser::default()
    };
    // On one's own profile, one's own review, and any as an admin.
    assert!(rules::can_delete("me", &theirs, "me", None));
    assert!(rules::can_delete("other", &theirs, "writer", None));
    assert!(rules::can_delete("other", &theirs, "me", Some(&admin)));
    assert!(!rules::can_delete(
        "other",
        &theirs,
        "me",
        Some(&CurrentUser::default())
    ));
    assert!(rules::can_block("me", &theirs, "me"));
    assert!(
        !rules::can_block("other", &theirs, "me")
            && !rules::can_block("me", &review(2, "me"), "me")
    );
    assert!(rules::can_report(&theirs, "me") && !rules::can_report(&theirs, "writer"));
}

#[test]
fn shows_the_service_s_own_reviews_first_and_none_of_the_blocked() {
    let mut warning = review(0, "service");
    warning.kind = Some(SYSTEM);
    let reviews = vec![
        review(1, "a"),
        warning,
        review(2, "blocked"),
        review(3, "b"),
    ];
    let ids = |reviews: Vec<Review>| reviews.iter().map(|review| review.id).collect::<Vec<_>>();
    assert_eq!(
        ids(rules::ordered(reviews.clone(), |_| false)),
        [0, 1, 2, 3]
    );
    assert_eq!(
        ids(rules::ordered(reviews, |id| id == "blocked")),
        [0, 1, 3]
    );
    assert!(rules::listed(&review(1, "me"), "me", false));
    assert!(!rules::listed(&review(1, "me"), "me", true));
    assert!(rules::listed(&review(1, "a"), "me", true));
}

#[test]
fn cuts_a_long_review_as_its_units_are_counted() {
    assert_eq!(rules::shortened(&"a".repeat(200)), None);
    assert_eq!(
        rules::shortened(&"a".repeat(201)),
        Some(format!("{}...", "a".repeat(200)))
    );
    // An emoji counts as two.
    let emojis = "😀".repeat(101);
    assert_eq!(
        rules::shortened(&emojis),
        Some(format!("{}...", "😀".repeat(100)))
    );
}

#[test]
fn a_vote_changes_the_score_by_what_it_replaces() {
    let voted = |before, up| rules::voted(before, up);
    let after = |vote, change| Voted { vote, change };
    assert_eq!(voted(None, true), after(Some(true), 1));
    assert_eq!(voted(None, false), after(Some(false), -1));
    assert_eq!(voted(Some(false), true), after(Some(true), 2));
    assert_eq!(voted(Some(true), false), after(Some(false), -2));
    assert_eq!(voted(Some(true), true), after(None, -1));
    assert_eq!(voted(Some(false), false), after(None, 1));
}

#[test]
fn the_card_shows_four_pictures_and_how_many_more() {
    assert_eq!(rules::card(None), Card::Text(wording::NONE_YET));
    assert_eq!(
        rules::card(Some(&page(0, Vec::new()))),
        Card::Text(wording::NONE_YET)
    );
    let mut gone = page(0, Vec::new());
    gone.has_opted_out = true;
    assert_eq!(rules::card(Some(&gone)), Card::Text(wording::OPTED_OUT));

    let authors = ["a", "b", "c", "d", "e"];
    let reviews = |count: usize| {
        authors
            .iter()
            .take(count)
            .zip(1..)
            .map(|(author, id)| review(id, author))
    };
    let shown = |card: Card<'_>| match card {
        Card::Pictures(pictures, count) => (pictures.len(), count),
        Card::Text(text) => panic!("{text}"),
    };
    // The warning of the service has no picture.
    let mut some = vec![review(0, "service")];
    some.extend(reviews(2));
    assert_eq!(shown(rules::card(Some(&page(2, some)))), (2, None));
    assert_eq!(
        shown(rules::card(Some(&page(4, reviews(4).collect())))),
        (4, None)
    );
    let many = page(9, reviews(5).collect());
    assert_eq!(shown(rules::card(Some(&many))), (4, Some("+6".into())));
}

#[test]
fn tells_of_new_reviews_once_one_was_remembered() {
    assert_eq!(rules::news(None, 9), None);
    assert_eq!(rules::news(Some(0), 9), None);
    assert_eq!(rules::news(Some(9), 9), None);
    assert_eq!(rules::news(Some(4), 9), Some(9));
}

#[test]
fn says_what_the_original_says() {
    assert_eq!(wording::title("ann", 0), "ann's Reviews");
    assert_eq!(wording::title("ann", 12), "ann's Reviews (12 Reviews)");
    assert_eq!(
        wording::placeholder("ann", false, true),
        "You need to authorize to review users!"
    );
    assert_eq!(
        wording::placeholder("ann", true, true),
        "Update review for @ann"
    );
    assert_eq!(wording::placeholder("ann", true, false), "Review @ann");
    assert!(
        wording::nobody(true).contains("this user yet")
            && wording::nobody(false).contains("this server yet")
    );
    assert_eq!(wording::blocked(true), "Successfully blocked user");
    assert_eq!(wording::blocked(false), "Successfully unblocked user");
}

#[test]
fn keeps_each_account_s_own_and_only_what_is_new() {
    let mut accounts = Accounts::new();
    let token = |token: &str| Auth {
        token: Some(token.into()),
        user: None,
    };
    merged(&mut accounts, 1, token("one"));
    merged(&mut accounts, 2, token("two"));
    let user = CurrentUser {
        discord_id: "1".into(),
        ..CurrentUser::default()
    };
    merged(
        &mut accounts,
        1,
        Auth {
            token: None,
            user: Some(user.clone()),
        },
    );
    assert_eq!(
        accounts["1"],
        Auth {
            token: Some("one".into()),
            user: Some(user)
        }
    );
    assert_eq!(accounts["2"], token("two"));
    // What is kept can be read again.
    let kept = serde_json::to_string(&accounts).unwrap();
    assert_eq!(serde_json::from_str::<Accounts>(&kept).unwrap(), accounts);
}

#[test]
fn the_settings_start_as_the_original_s() {
    let settings = Settings::default();
    assert!(settings.notify_reviews && settings.show_warning && settings.hide_blocked_users);
    assert!(!settings.enabled && !settings.hide_timestamps && settings.last_review_id.is_none());
    // A file from before a setting was added still reads.
    let old = serde_json::from_str::<Settings>(r#"{"show_warning":false}"#).unwrap();
    assert!(!old.show_warning && old.notify_reviews);
}

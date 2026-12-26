//! Goal: the account and game-list bodies keep their documented JSON shape and refuse anything else, a password never reaches `Debug` output, every error code has one spelling shared by serde and `as_str`, and the TypeScript bindings carry all of it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use crate::common::generated;
use mtg_core::ids::PlayerId;
use mtg_engine::state::GameResult;
use mtg_protocol::rest::{
    AccountDeletion, AccountList, AccountOptions, AccountRow, AuthErrorCode, CreatedAccount,
    Credentials, MyGame, MyGameSeat, MyGameStatus, MyGames, PASSWORD_MAX_CHARS, PASSWORD_MIN_CHARS,
    PasswordChange, PasswordReset, USERNAME_MAX_CHARS, USERNAME_MIN_CHARS, UserView,
};
use rstest::rstest;
use serde_json::{Value, json};

/// Index of each code; adding a variant breaks this match until `ALL` and the tables grow.
fn index(code: AuthErrorCode) -> usize {
    match code {
        AuthErrorCode::InvalidRequest => 0,
        AuthErrorCode::InvalidUsername => 1,
        AuthErrorCode::InvalidPassword => 2,
        AuthErrorCode::UsernameTaken => 3,
        AuthErrorCode::RegistrationClosed => 4,
        AuthErrorCode::Forbidden => 5,
        AuthErrorCode::UnknownAccount => 6,
        AuthErrorCode::AdminAccount => 7,
        AuthErrorCode::InvalidCredentials => 8,
        AuthErrorCode::TooManyAttempts => 9,
        AuthErrorCode::Unauthenticated => 10,
        AuthErrorCode::ForbiddenOrigin => 11,
        AuthErrorCode::PayloadTooLarge => 12,
        AuthErrorCode::UnsupportedMediaType => 13,
        AuthErrorCode::AccountsUnavailable => 14,
        AuthErrorCode::Unavailable => 15,
        AuthErrorCode::Internal => 16,
    }
}

#[test]
fn credentials_have_the_documented_wire_shape() {
    let credentials = Credentials {
        username: "Ann_1".into(),
        password: "a long passphrase".into(),
    };
    let value = serde_json::to_value(&credentials).unwrap();
    assert_eq!(
        value,
        json!({"username": "Ann_1", "password": "a long passphrase"})
    );
    assert_eq!(
        serde_json::from_value::<Credentials>(value).unwrap(),
        credentials
    );

    let user = UserView {
        id: "0b3c8a52-3f1e-4a5c-9d0e-6f1a2b3c4d5e".into(),
        username: "Ann_1".into(),
        is_admin: false,
    };
    assert_eq!(
        serde_json::to_value(&user).unwrap(),
        json!({"id": "0b3c8a52-3f1e-4a5c-9d0e-6f1a2b3c4d5e", "username": "Ann_1", "is_admin": false})
    );
}

#[test]
fn the_admin_bodies_have_the_documented_wire_shape() {
    let id = "0b3c8a52-3f1e-4a5c-9d0e-6f1a2b3c4d5e";
    let created = CreatedAccount {
        id: id.into(),
        username: "Bob_2".into(),
    };
    assert_eq!(
        serde_json::to_value(&created).unwrap(),
        json!({"id": id, "username": "Bob_2"})
    );
    let list = AccountList {
        users: vec![AccountRow {
            id: id.into(),
            username: "Ann_1".into(),
            created_at: "2026-10-31T09:30:00Z".into(),
            is_admin: true,
        }],
    };
    let value = serde_json::to_value(&list).unwrap();
    assert_eq!(
        value,
        json!({"users": [{"id": id, "username": "Ann_1", "created_at": "2026-10-31T09:30:00Z", "is_admin": true}]})
    );
    assert_eq!(serde_json::from_value::<AccountList>(value).unwrap(), list);
    assert_eq!(
        serde_json::to_value(AccountOptions {
            registration_open: false
        })
        .unwrap(),
        json!({"registration_open": false})
    );
}

#[rstest]
#[case::missing_password(json!({"username": "ann"}))]
#[case::missing_username(json!({"password": "a long passphrase"}))]
#[case::extra_field(json!({"username": "ann", "password": "a long passphrase", "admin": true}))]
#[case::number_for_password(json!({"username": "ann", "password": 1_234_567_890}))]
#[case::null_username(json!({"username": null, "password": "a long passphrase"}))]
#[case::short_array(json!(["ann"]))]
#[case::long_array(json!(["ann", "a long passphrase", "extra"]))]
#[case::string(json!("ann"))]
#[case::null(json!(null))]
fn credentials_that_are_not_exactly_a_username_and_a_password_are_refused(#[case] body: Value) {
    assert!(serde_json::from_value::<Credentials>(body).is_err());
}

#[rstest]
#[case("hunter2-but-longer")]
#[case("pässwörd with ünicode 日本語")]
#[case("\"quoted\" and \\ escaped")]
fn debug_output_never_shows_the_password(#[case] password: &str) {
    let credentials = Credentials {
        username: "ann".into(),
        password: password.into(),
    };
    for shown in [
        format!("{credentials:?}"),
        format!("{credentials:#?}"),
        format!("{:?}", Some(&credentials)),
        format!("{:?}", vec![credentials.clone()]),
    ] {
        assert!(!shown.contains(password), "{shown}");
        assert!(
            shown.contains("ann") && shown.contains("<redacted>"),
            "{shown}"
        );
    }
}

#[test]
fn settings_bodies_have_the_documented_wire_shape() {
    let change = PasswordChange {
        current_password: "the old passphrase".into(),
        new_password: "the new passphrase".into(),
    };
    let value = serde_json::to_value(&change).unwrap();
    assert_eq!(
        value,
        json!({"current_password": "the old passphrase", "new_password": "the new passphrase"})
    );
    assert_eq!(
        serde_json::from_value::<PasswordChange>(value).unwrap(),
        change
    );

    let deletion = AccountDeletion {
        password: "the old passphrase".into(),
    };
    let value = serde_json::to_value(&deletion).unwrap();
    assert_eq!(value, json!({"password": "the old passphrase"}));
    assert_eq!(
        serde_json::from_value::<AccountDeletion>(value).unwrap(),
        deletion
    );

    let reset = PasswordReset {
        password: "the new passphrase".into(),
    };
    let value = serde_json::to_value(&reset).unwrap();
    assert_eq!(value, json!({"password": "the new passphrase"}));
    assert_eq!(
        serde_json::from_value::<PasswordReset>(value).unwrap(),
        reset
    );
}

#[rstest]
#[case::missing_new(json!({"current_password": "a long passphrase"}))]
#[case::missing_current(json!({"new_password": "a long passphrase"}))]
#[case::extra_field(json!({"current_password": "a", "new_password": "b", "username": "ann"}))]
#[case::login_body(json!({"username": "ann", "password": "a long passphrase"}))]
#[case::number(json!({"current_password": 1, "new_password": 2}))]
#[case::null(json!(null))]
fn password_changes_that_are_not_exactly_two_passwords_are_refused(#[case] body: Value) {
    assert!(serde_json::from_value::<PasswordChange>(body).is_err());
}

#[rstest]
#[case::missing(json!({}))]
#[case::extra_field(json!({"password": "a long passphrase", "keep_decks": true}))]
#[case::wrong_name(json!({"current_password": "a long passphrase"}))]
#[case::number(json!({"password": 1_234_567_890}))]
#[case::string(json!("a long passphrase"))]
fn deletions_that_are_not_exactly_a_password_are_refused(#[case] body: Value) {
    assert!(serde_json::from_value::<AccountDeletion>(body.clone()).is_err());
    assert!(serde_json::from_value::<PasswordReset>(body).is_err());
}

#[test]
fn debug_output_of_the_settings_bodies_never_shows_a_password() {
    let change = PasswordChange {
        current_password: "old-secret-phrase".into(),
        new_password: "new-secret-phrase".into(),
    };
    let reset = PasswordReset {
        password: "reset-secret-phrase".into(),
    };
    let deletion = AccountDeletion {
        password: "confirm-secret-phrase".into(),
    };
    for shown in [
        format!("{reset:?}"),
        format!("{change:?}"),
        format!("{change:#?}"),
        format!("{deletion:?}"),
        format!("{:?}", Some(&deletion)),
    ] {
        assert!(!shown.contains("secret-phrase"), "{shown}");
        assert!(shown.contains("<redacted>"), "{shown}");
    }
}

#[test]
fn error_codes_have_one_spelling_for_serde_and_as_str() {
    let mut seen = BTreeSet::new();
    for (position, code) in AuthErrorCode::ALL.into_iter().enumerate() {
        assert_eq!(index(code), position, "ALL is in declaration order");
        let text = code.as_str();
        assert_eq!(serde_json::to_value(code).unwrap(), json!(text));
        assert_eq!(
            serde_json::from_value::<AuthErrorCode>(json!(text)).unwrap(),
            code
        );
        assert!(
            text.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
            "{text} is snake_case"
        );
        assert!(seen.insert(text), "{text} appears twice");
    }
    assert_eq!(seen.len(), AuthErrorCode::ALL.len());
}

#[rstest]
#[case("InvalidCredentials")]
#[case("invalid-credentials")]
#[case("INVALID_CREDENTIALS")]
#[case("")]
#[case("nope")]
fn other_spellings_of_a_code_are_refused(#[case] text: &str) {
    assert!(serde_json::from_value::<AuthErrorCode>(json!(text)).is_err());
}

#[test]
fn the_limits_are_ordered_and_match_the_documented_numbers() {
    assert_eq!((USERNAME_MIN_CHARS, USERNAME_MAX_CHARS), (3, 32));
    assert_eq!((PASSWORD_MIN_CHARS, PASSWORD_MAX_CHARS), (10, 128));
    const { assert!(USERNAME_MIN_CHARS <= USERNAME_MAX_CHARS) };
    const { assert!(PASSWORD_MIN_CHARS <= PASSWORD_MAX_CHARS) };
}

fn listing() -> MyGames {
    MyGames {
        games: vec![
            MyGame {
                game: "5f2b9c1e-0000-4000-8000-000000000001".into(),
                seat: PlayerId(0),
                name: "Ann".into(),
                status: MyGameStatus::Finished,
                created_at: "2026-10-18T12:00:00Z".into(),
                others: vec![
                    MyGameSeat {
                        seat: PlayerId(1),
                        name: "Bo".into(),
                        user: None,
                        team: Some(1),
                    },
                    MyGameSeat {
                        seat: PlayerId(2),
                        name: "Cy".into(),
                        user: Some("cyrus".into()),
                        team: Some(0),
                    },
                ],
                result: Some(GameResult::Team(0)),
                reason: None,
                team: Some(0),
                deck: Some("Goblins".into()),
                replay: true,
                from: None,
            },
            MyGame {
                game: "5f2b9c1e-0000-4000-8000-000000000002".into(),
                seat: PlayerId(1),
                name: "Ann".into(),
                status: MyGameStatus::Running,
                created_at: "2026-10-18T11:00:00Z".into(),
                others: Vec::new(),
                result: None,
                reason: None,
                team: None,
                deck: None,
                replay: false,
                from: None,
            },
            MyGame {
                game: "5f2b9c1e-0000-4000-8000-000000000003".into(),
                seat: PlayerId(0),
                name: "Ann".into(),
                status: MyGameStatus::Failed,
                created_at: "2026-10-18T10:00:00Z".into(),
                others: Vec::new(),
                result: None,
                reason: Some(
                    "The deck of Bo has changed since this game was made, so it cannot continue."
                        .into(),
                ),
                team: None,
                deck: None,
                replay: false,
                from: None,
            },
        ],
    }
}

#[test]
fn the_game_list_has_the_documented_wire_shape() {
    let value = serde_json::to_value(listing()).unwrap();
    assert_eq!(
        value,
        json!({"games": [
            {
                "game": "5f2b9c1e-0000-4000-8000-000000000001",
                "seat": 0,
                "name": "Ann",
                "status": "finished",
                "created_at": "2026-10-18T12:00:00Z",
                "others": [
                    {"seat": 1, "name": "Bo", "user": null, "team": 1},
                    {"seat": 2, "name": "Cy", "user": "cyrus", "team": 0},
                ],
                "result": {"Team": 0},
                "reason": null,
                "team": 0,
                "deck": "Goblins",
                "replay": true,
            },
            {
                "game": "5f2b9c1e-0000-4000-8000-000000000002",
                "seat": 1,
                "name": "Ann",
                "status": "running",
                "created_at": "2026-10-18T11:00:00Z",
                "others": [],
                "result": null,
                "reason": null,
            },
            {
                "game": "5f2b9c1e-0000-4000-8000-000000000003",
                "seat": 0,
                "name": "Ann",
                "status": "failed",
                "created_at": "2026-10-18T10:00:00Z",
                "others": [],
                "result": null,
                "reason": "The deck of Bo has changed since this game was made, so it cannot continue.",
            },
        ]})
    );
    assert_eq!(serde_json::from_value::<MyGames>(value).unwrap(), listing());
}

#[rstest]
#[case(MyGameStatus::Lobby, "lobby")]
#[case(MyGameStatus::Running, "running")]
#[case(MyGameStatus::Finished, "finished")]
#[case(MyGameStatus::Failed, "failed")]
fn game_statuses_are_snake_case(#[case] status: MyGameStatus, #[case] text: &str) {
    assert_eq!(serde_json::to_value(status).unwrap(), json!(text));
    assert_eq!(
        serde_json::from_value::<MyGameStatus>(json!(text)).unwrap(),
        status
    );
}

#[rstest]
#[case("Lobby")]
#[case("expired")]
#[case("")]
fn statuses_of_games_that_are_not_listed_do_not_exist(#[case] text: &str) {
    assert!(serde_json::from_value::<MyGameStatus>(json!(text)).is_err());
}

#[test]
fn the_bindings_carry_the_account_types() {
    let files = generated();
    for needed in [
        "Credentials.ts",
        "UserView.ts",
        "AuthErrorCode.ts",
        "PasswordChange.ts",
        "AccountDeletion.ts",
        "CreatedAccount.ts",
        "AccountRow.ts",
        "AccountList.ts",
        "AccountOptions.ts",
    ] {
        assert!(files.contains_key(needed), "missing {needed}");
        assert!(files["index.ts"].contains(needed.trim_end_matches(".ts")));
    }
    assert!(files["PasswordChange.ts"].contains("current_password: string"));
    assert!(files["PasswordChange.ts"].contains("new_password: string"));
    assert!(files["AccountDeletion.ts"].contains("password: string"));
    assert!(files["Credentials.ts"].contains("username: string"));
    assert!(files["Credentials.ts"].contains("password: string"));
    assert!(files["UserView.ts"].contains("id: string"));
    assert!(files["UserView.ts"].contains("is_admin: boolean"));
    assert!(files["AccountRow.ts"].contains("is_admin: boolean"));
    assert!(files["AccountOptions.ts"].contains("registration_open: boolean"));
    // The union lists exactly the codes the server can send.
    for code in AuthErrorCode::ALL {
        assert!(
            files["AuthErrorCode.ts"].contains(&format!("\"{}\"", code.as_str())),
            "{} missing from AuthErrorCode.ts",
            code.as_str()
        );
    }
}

#[test]
fn the_bindings_carry_the_game_list() {
    let files = generated();
    for needed in [
        "MyGames.ts",
        "MyGame.ts",
        "MyGameSeat.ts",
        "MyGameStatus.ts",
    ] {
        assert!(files.contains_key(needed), "missing {needed}");
        assert!(files["index.ts"].contains(needed.trim_end_matches(".ts")));
    }
    assert!(
        files["MyGameStatus.ts"].contains("\"lobby\" | \"running\" | \"finished\" | \"failed\"")
    );
    assert!(files["MyGame.ts"].contains("others: Array<MyGameSeat>"));
    assert!(files["MyGame.ts"].contains("result: GameResult | null"));
    assert!(files["MyGame.ts"].contains("reason: string | null"));
    assert!(files["MyGameSeat.ts"].contains("user: string | null"));
    assert!(files["MyGames.ts"].contains("games: Array<MyGame>"));
}

//! Goal: the favourite-precon list keeps its documented wire shape (one `codes` list, empty by default, a JSON round trip), the deck pictures of the lists are an oracle id and a name, a favourite GIF is a GIF of the chat with a small address that may be absent, and the TypeScript bindings carry them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common::generated;
use mtg_protocol::chat::ChatGif;
use mtg_protocol::rest::{
    DeckPicture, FavouriteGif, FavouriteGifs, FavouritePrecons, MAX_DECK_PICTURES,
};
use serde_json::json;

#[test]
fn a_list_survives_a_json_round_trip_with_one_key() {
    let list = FavouritePrecons {
        codes: vec![
            "c19-merciless-rage".to_owned(),
            "c18-draconic-domination".to_owned(),
        ],
    };
    let json = serde_json::to_value(&list).unwrap();
    assert_eq!(
        json,
        json!({"codes": ["c19-merciless-rage", "c18-draconic-domination"]})
    );
    assert_eq!(
        serde_json::from_value::<FavouritePrecons>(json).unwrap(),
        list
    );
    assert_eq!(FavouritePrecons::default().codes, Vec::<String>::new());
}

#[test]
fn a_picture_is_an_oracle_id_and_a_name() {
    let picture = DeckPicture {
        oracle_id: "4457ed35-7c10-48c8-9776-456485fdf070".to_owned(),
        name: "Sol Ring".to_owned(),
        printing_id: None,
    };
    let json = serde_json::to_value(&picture).unwrap();
    assert_eq!(json.as_object().unwrap().len(), 2);
    assert_eq!(
        serde_json::from_value::<DeckPicture>(json).unwrap(),
        picture
    );
    assert_eq!(MAX_DECK_PICTURES, 2);
}

#[test]
fn a_favourite_gif_is_a_gif_of_the_chat_and_its_small_address_may_be_absent() {
    let gif = ChatGif {
        id: "happy-cat".to_owned(),
        url: "https://static.klipy.com/cat.webp".to_owned(),
        width: 300,
        height: 200,
        title: "Happy cat".to_owned(),
    };
    for small in [None, Some("https://static.klipy.com/xs.webp".to_owned())] {
        let list = FavouriteGifs {
            gifs: vec![FavouriteGif {
                gif: gif.clone(),
                small: small.clone(),
            }],
        };
        let json = serde_json::to_value(&list).unwrap();
        assert_eq!(json["gifs"][0]["gif"], serde_json::to_value(&gif).unwrap());
        assert_eq!(json["gifs"][0].get("small").is_some(), small.is_some());
        assert_eq!(serde_json::from_value::<FavouriteGifs>(json).unwrap(), list);
    }
}

#[test]
fn the_bindings_carry_the_favourite_and_picture_types() {
    let files = generated();
    for needed in [
        "FavouritePrecons.ts",
        "FavouriteGif.ts",
        "FavouriteGifs.ts",
        "DeckPicture.ts",
    ] {
        assert!(files.contains_key(needed), "missing {needed}");
        assert!(files["index.ts"].contains(needed.trim_end_matches(".ts")));
    }
    assert!(files["FavouritePrecons.ts"].contains("codes: Array<string>"));
    assert!(files["FavouriteGif.ts"].contains("small?: string"));
    assert!(files["DeckPicture.ts"].contains("oracle_id: string"));
    assert!(files["DeckListItem.ts"].contains("pictures: Array<DeckPicture>"));
}
